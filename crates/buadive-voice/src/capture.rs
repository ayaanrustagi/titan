use crate::corrector::ContextSpeechCorrector;
use crate::ffi::TranscribeEngine;
use crate::resampler::Resampler16k;
use crate::ring::AudioRingBuffer;
use crate::silero::VadEngine;
use crate::speaker::{SpeakerProfile, SpeakerVerifier};
use crate::speech_out::SpeechFeedbackGuard;
use crate::steerer::{classify_speech_signal, IncrementalWordSteerer, SteerDecision};
use anyhow::{anyhow, Result};
use buadive_core::{SteerEvent, SteerSignal, SteeringHub, VoiceConfig};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::{Mutex, RwLock};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// How many times in a row speech may fail to decode before the user is told (about 0.3 s).
const DECODE_ERRORS_SHOWN: usize = 10;

#[cfg(target_os = "macos")]
const MICROPHONE_REFUSED: &str = "Microphone access is off for Titan. Turn it on in System Settings > Privacy & Security > Microphone.";

#[derive(Debug, Clone, Default)]
pub struct VoiceUiState {
    pub ready: bool,
    pub listening: bool,
    /// True when the local STT model was automatically unloaded after inactivity to free RAM.
    /// Pressing the mic shortcut reloads it seamlessly on demand.
    pub unloaded_idle: bool,
    /// True during the brief ~500ms window while an unloaded STT model is reloading into RAM.
    pub reloading: bool,
    pub mic_name: String,
    pub backend_label: String,
    pub partial_transcript: String,
    pub last_heard: String,
    pub rms_level: f32,
    pub waveform: [f32; 16],
    pub last_error: Option<String>,
}

/// 16 kHz sound and when it was recorded, which can be seconds before the worker gets to it.
pub(crate) type Recorded = (Instant, Vec<f32>);

/// The voice detector takes this many samples at a time, 32 ms.
const FRAME_LEN: usize = 512;

/// Cuts the sound into frames that still know when they were recorded.
struct Frames {
    samples: Vec<f32>,
    /// When the first and the last of `samples` were recorded.
    first: Instant,
    last: Instant,
}

impl Frames {
    fn new() -> Self {
        Self { samples: Vec::with_capacity(4096), first: Instant::now(), last: Instant::now() }
    }

    fn push(&mut self, (at, samples): Recorded) {
        if self.samples.is_empty() {
            self.first = at;
        }
        self.last = at;
        self.samples.extend(samples);
    }

    /// Take all of them before the next `push`. Then only the first frame can hold older samples.
    fn next(&mut self) -> Option<Recorded> {
        (self.samples.len() >= FRAME_LEN)
            .then(|| (std::mem::replace(&mut self.first, self.last), self.samples.drain(..FRAME_LEN).collect()))
    }
}

/// Nobody has read a question sooner than this after it appeared, so what they did or began to say
/// before that was meant for something else.
pub const READING_TIME: Duration = Duration::from_millis(500);

/// The latest words spoken while a question is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpokenAnswer {
    /// Without what was said before the question was on the screen.
    pub text: String,
    /// The speaker has stopped, so no later word can change the meaning.
    pub finished: bool,
    /// The sentence began before anybody could have read the question.
    pub early: bool,
}

/// How the app understands what is said while its question is open.
#[derive(Clone, Copy)]
pub struct AnswerRules {
    /// This answers the question.
    pub is_answer: fn(&SpokenAnswer) -> bool,
    /// This whole sentence can only be a reply, so it is no command, even if it answered nothing.
    pub is_reply: fn(&str) -> bool,
}

/// Decides which sentences belong to an open question instead of the agent. The times are when the sound
/// was recorded, because the worker can be seconds behind.
#[derive(Default)]
struct Question {
    rules: Option<AnswerRules>,
    open: bool,
    /// When the person could see it.
    shown: Option<Instant>,
    /// When the last one was gone.
    closed: Option<Instant>,
    /// When the sentence being spoken began, even if the recognizer has no words for it yet.
    began: Option<Instant>,
    /// Its words so far, and how many of them came before the question.
    words: usize,
    words_before: usize,
    /// It answered a question.
    answered: bool,
    answer: SpokenAnswer,
    /// Commands for the agent that wait until the question is gone, with the stop count when they began.
    held: Vec<(u64, SteerEvent)>,
}

impl Question {
    fn open(&mut self, rules: AnswerRules) {
        (self.rules, self.open, self.shown) = (Some(rules), true, None);
        self.words_before = self.words;
        self.answer = SpokenAnswer::default();
    }

    /// Returns the commands that waited for this.
    fn close(&mut self, at: Instant) -> Vec<(u64, SteerEvent)> {
        (self.open, self.shown, self.closed) = (false, None, Some(at));
        self.answer = SpokenAnswer::default();
        std::mem::take(&mut self.held)
    }

    fn sentence_began(&mut self, at: Instant) {
        // It may only be the rest of one that was cut for its length.
        self.began.get_or_insert(at);
    }

    /// Whether the sentence being spoken overlaps a question.
    fn overlaps(&self) -> bool {
        self.open || self.closed.zip(self.began).is_some_and(|(closed, began)| began < closed)
    }

    /// Whether the sentence being spoken began before anybody could have read the question.
    fn is_early(&self) -> bool {
        self.began.zip(self.shown).is_none_or(|(began, shown)| began < shown + READING_TIME)
    }

    /// Takes the words so far. The last of them was recorded at `spoken`. Returns whether the agent must
    /// not hear them yet, because they may be a reply.
    fn hear(&mut self, text: &str, finished: bool, spoken: Instant) -> bool {
        self.words = text.split_whitespace().count();
        // The recognizer needs up to a second for a word, so some that it finds now are older than the question.
        let is_older = |(began, shown): (Instant, Instant)| began < shown && spoken < shown + READING_TIME;
        if self.began.zip(self.shown).is_none_or(is_older) {
            self.words_before = self.words;
        }
        let reply = text.split_whitespace().skip(self.words_before).collect::<Vec<_>>().join(" ");
        if self.open && !reply.is_empty() {
            self.answer = SpokenAnswer { text: reply, finished, early: self.is_early() };
            self.answered |= self.rules.is_some_and(|rules| (rules.is_answer)(&self.answer));
        }
        self.overlaps()
    }

    /// Takes the final text. Returns whether it was a reply, which must never become a task. `stopped` is
    /// false when the speaker goes on and the sentence was only cut for its length.
    fn sentence_ended(&mut self, text: &str, spoken: Instant, stopped: bool) -> bool {
        let overlaps = self.hear(text, true, spoken);
        let reply = overlaps && (self.answered || self.rules.is_some_and(|rules| (rules.is_reply)(text)));
        (self.words, self.words_before) = (0, 0);
        if stopped {
            self.forget_sentence();
        }
        reply
    }

    /// The next words are a new sentence.
    fn forget_sentence(&mut self) {
        (self.began, self.words, self.words_before, self.answered) = (None, 0, 0, false);
    }

    /// Returns the command if the agent can have it now. Otherwise it waits until the question is gone.
    fn hold(&mut self, epoch: u64, command: SteerEvent) -> Option<SteerEvent> {
        if !self.open {
            return Some(command);
        }
        self.held.push((epoch, command));
        None
    }
}

enum VoiceCmd {
    Reload(VoiceConfig),
    StartListening,
    StopListening,
    SetDevice(Option<String>),
    Shutdown,
}

/// Enumerates all input microphones (deduplicated, with the system default listed first).
pub fn list_input_devices() -> Vec<String> {
    let default_name = cpal::default_host()
        .default_input_device()
        .and_then(|d| d.name().ok());
    let mut names = Vec::new();
    for name in default_name.into_iter().chain(input_names()) {
        if !name.trim().is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[cfg(not(target_os = "macos"))]
fn input_names() -> Vec<String> {
    let devices = cpal::default_host().input_devices();
    devices.into_iter().flatten().filter_map(|d| d.name().ok()).collect()
}

/// `cpal` opens every microphone to find out whether it is one. That makes macOS ask for access, and
/// the program stands still until someone answers. Reading how many channels a device has does neither.
#[cfg(target_os = "macos")]
fn input_names() -> Vec<String> {
    use coreaudio::audio_unit::macos_helpers::{
        get_audio_device_ids, get_audio_device_supports_scope, get_device_name,
    };
    get_audio_device_ids()
        .unwrap_or_default()
        .into_iter()
        .filter(|id| get_audio_device_supports_scope(*id, coreaudio::audio_unit::Scope::Input).unwrap_or(false))
        .filter_map(|id| get_device_name(id).ok())
        .collect()
}

fn select_input_device(preferred: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(target) = preferred.map(str::trim).filter(|s| !s.is_empty()) {
        // The name comes first, so that only this microphone is opened to see whether it records.
        let found = host.devices().ok().and_then(|mut devices| {
            devices.find(|d| {
                d.name().ok().as_deref() == Some(target)
                    && d.supported_input_configs().is_ok_and(|mut configs| configs.next().is_some())
            })
        });
        if let Some(device) = found {
            return Ok(device);
        }
        tracing::warn!(
            "Preferred microphone {:?} not found; falling back to system default",
            target
        );
    }
    host.default_input_device()
        .ok_or_else(|| anyhow!("no default microphone found"))
}

/// Manages true always-listening local WASAPI microphone capture, anti-aliased 16 kHz resampling,
/// Moonshine Medium / local streaming STT (`transcribe.dll`), pre-speech buffered VAD,
/// and live ~3-word mid-flight steering into `SteeringHub`.
#[derive(Clone)]
pub struct VoiceEngine {
    tx: mpsc::Sender<VoiceCmd>,
    ui_state: Arc<RwLock<VoiceUiState>>,
    listening_flag: Arc<AtomicBool>,
    question: Arc<Mutex<Question>>,
    corrector: ContextSpeechCorrector,
    speech_guard: SpeechFeedbackGuard,
    hub: SteeringHub,
}

impl VoiceEngine {
    pub fn start(cfg: VoiceConfig, hub: SteeringHub) -> Self {
        let (tx, rx) = mpsc::channel::<VoiceCmd>();
        let ui_state = Arc::new(RwLock::new(VoiceUiState {
            backend_label: "Initializing local STT...".into(),
            ..Default::default()
        }));
        let listening_flag = Arc::new(AtomicBool::new(false));
        let question = Arc::new(Mutex::new(Question::default()));
        let corrector = ContextSpeechCorrector::new();
        let speech_guard = SpeechFeedbackGuard::new(cfg.feedback_mode);

        let ui_bg = Arc::clone(&ui_state);
        let flag_bg = Arc::clone(&listening_flag);
        let question_bg = Arc::clone(&question);
        let corr_bg = corrector.clone();
        let guard_bg = speech_guard.clone();
        let hub_bg = hub.clone();
        std::thread::Builder::new()
            .name("buadive-voice-worker".into())
            .spawn(move || {
                run_voice_worker(
                    cfg,
                    hub_bg,
                    rx,
                    ui_bg,
                    flag_bg,
                    question_bg,
                    corr_bg,
                    guard_bg,
                );
            })
            .ok();

        Self {
            tx,
            ui_state,
            listening_flag,
            question,
            corrector,
            speech_guard,
            hub,
        }
    }

    /// An engine that is ready but has no microphone and no worker, for tests in other crates.
    #[doc(hidden)]
    pub fn without_microphone(hub: SteeringHub) -> Self {
        Self {
            tx: mpsc::channel().0,
            ui_state: Arc::new(RwLock::new(VoiceUiState { ready: true, ..Default::default() })),
            listening_flag: Arc::default(),
            question: Arc::default(),
            corrector: ContextSpeechCorrector::new(),
            speech_guard: SpeechFeedbackGuard::new(VoiceConfig::default().feedback_mode),
            hub,
        }
    }

    /// Routes live STT transcripts into the human confirmation popup without sending
    /// `"yes"` / `"no"` as a new agent task into `SteeringHub`.
    pub fn confirm_opened(&self, rules: AnswerRules) {
        self.question.lock().open(rules);
    }

    /// The popup is on the screen. Only sentences that begin from now on can be a reply to it.
    pub fn confirm_shown(&self) {
        self.question.lock().shown = Some(Instant::now());
    }

    /// The popup is gone, so the agent gets the commands that were spoken meanwhile, unless a stop
    /// came after them.
    pub fn confirm_closed(&self) {
        let held = self.question.lock().close(Instant::now());
        for (epoch, command) in held {
            if epoch == self.hub.cancel_epoch() {
                self.hub.send(command);
            }
        }
    }

    pub fn confirm_answer(&self) -> SpokenAnswer {
        self.question.lock().answer.clone()
    }

    pub fn corrector(&self) -> &ContextSpeechCorrector {
        &self.corrector
    }

    pub fn speech_guard(&self) -> &SpeechFeedbackGuard {
        &self.speech_guard
    }

    pub fn reload(&self, config: VoiceConfig) {
        let _ = self.tx.send(VoiceCmd::Reload(config));
    }

    pub fn start_listening(&self) {
        self.listening_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.send(VoiceCmd::StartListening);
    }

    pub fn stop_listening(&self) {
        self.listening_flag.store(false, Ordering::SeqCst);
        let _ = self.tx.send(VoiceCmd::StopListening);
    }

    /// Preserve the current listening state when selecting an input device.
    pub fn set_input_device(&self, device_name: Option<String>) {
        let _ = self.tx.send(VoiceCmd::SetDevice(device_name));
    }

    pub fn toggle_listening(&self) -> bool {
        if self.is_listening() {
            self.stop_listening();
            false
        } else {
            self.start_listening();
            true
        }
    }

    pub fn is_listening(&self) -> bool {
        self.listening_flag.load(Ordering::SeqCst)
    }

    pub fn ui_state(&self) -> VoiceUiState {
        self.ui_state.read().clone()
    }

    pub fn shutdown(&self) {
        self.listening_flag.store(false, Ordering::SeqCst);
        let _ = self.tx.send(VoiceCmd::Shutdown);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_voice_worker(
    cfg: VoiceConfig,
    hub: SteeringHub,
    cmd_rx: mpsc::Receiver<VoiceCmd>,
    ui: Arc<RwLock<VoiceUiState>>,
    listening_flag: Arc<AtomicBool>,
    question: Arc<Mutex<Question>>,
    corrector: ContextSpeechCorrector,
    speech_guard: SpeechFeedbackGuard,
) {
    let mut cfg = cfg;
    loop {
        let Some(next) = run_with_config(
            &cfg,
            &hub,
            &cmd_rx,
            &ui,
            &listening_flag,
            &question,
            &corrector,
            &speech_guard,
        ) else {
            break;
        };
        cfg = next;
    }
}

#[allow(clippy::too_many_arguments)]
fn run_with_config(
    cfg: &VoiceConfig,
    hub: &SteeringHub,
    cmd_rx: &mpsc::Receiver<VoiceCmd>,
    ui: &Arc<RwLock<VoiceUiState>>,
    listening_flag: &Arc<AtomicBool>,
    question: &Mutex<Question>,
    corrector: &ContextSpeechCorrector,
    speech_guard: &SpeechFeedbackGuard,
) -> Option<VoiceConfig> {
    speech_guard.set_mode(cfg.feedback_mode);
    let profile = SpeakerProfile::load(&SpeakerProfile::default_path());
    let speaker_verifier = SpeakerVerifier::new(
        cfg.speaker_filter_enabled,
        cfg.speaker_threshold,
        profile,
    );
    let mut engine: Option<TranscribeEngine> = None;
    let mut active_backend_label = String::new();
    let mut unloaded_for_idle = false;
    if cfg.enabled {
        match TranscribeEngine::load_for_voice(cfg) {
            Ok(eng) => {
                let label = format!("{} (transcribe.cpp {})", eng.model_label(), eng.version());
                tracing::info!("Local STT ready: {}", label);
                active_backend_label = label.clone();
                let mut st = ui.write();
                st.ready = true;
                st.unloaded_idle = false;
                st.reloading = false;
                st.backend_label = label;
                st.last_error = None;
                engine = Some(eng);
            }
            Err(e) => {
                tracing::warn!("Local STT unavailable (text steering still active): {e:#}");
                let mut st = ui.write();
                st.ready = false;
                st.unloaded_idle = false;
                st.reloading = false;
                st.backend_label = "Text mode (local speech model unavailable)".into();
                st.last_error = Some(format!("{e:#}"));
            }
        }
    } else {
        let mut st = ui.write();
        st.unloaded_idle = false;
        st.reloading = false;
        st.backend_label = "Voice disabled in settings".into();
    }

    let mut steerer = IncrementalWordSteerer::new(cfg.steer_word_stride);
    let mut vad: Option<VadEngine> = Some(VadEngine::load_or_fallback(
        Path::new(&cfg.vad_model_path),
        cfg.vad_silence_ms.clamp(380, 1100),
        32,
    ));

    let mut selected_device: Option<String> = cfg.input_device.clone();
    let mut idle_since = Instant::now();

    #[cfg(target_os = "macos")]
    let mut quiet_mic = crate::echo::QuietMicSlot::default();
    #[cfg(target_os = "macos")]
    if engine.is_some() && crate::echo::microphone_allowed() {
        let preferred = selected_device.as_deref();
        if let Ok(name) = select_input_device(preferred).and_then(|d| Ok(d.name()?)) {
            quiet_mic.prepare(crate::echo::Devices::current(preferred, &name));
        }
    }

    // Auto-start true always-listening mode as soon as local STT is ready!
    if engine.is_some() && cfg.always_listening {
        listening_flag.store(true, Ordering::SeqCst);
    }

    loop {
        if listening_flag.load(Ordering::SeqCst) {
            // If the STT model was unloaded during idle standby, reload it seamlessly on demand!
            if engine.is_none() && unloaded_for_idle && cfg.enabled {
                {
                    let mut st = ui.write();
                    st.reloading = true;
                    st.backend_label = "Loading speech model…".into();
                    st.last_error = None;
                }
                match TranscribeEngine::load_for_voice(cfg) {
                    Ok(eng) => {
                        let label = format!("{} (transcribe.cpp {})", eng.model_label(), eng.version());
                        tracing::info!("Reloaded local STT on shortcut wake: {}", label);
                        active_backend_label = label.clone();
                        engine = Some(eng);
                        vad = Some(VadEngine::load_or_fallback(
                            Path::new(&cfg.vad_model_path),
                            cfg.vad_silence_ms.clamp(380, 1100),
                            32,
                        ));
                        unloaded_for_idle = false;
                        let mut st = ui.write();
                        st.ready = true;
                        st.unloaded_idle = false;
                        st.reloading = false;
                        st.backend_label = label;
                    }
                    Err(e) => {
                        tracing::error!("Failed to reload STT model on wake: {e:#}");
                        listening_flag.store(false, Ordering::SeqCst);
                        let mut st = ui.write();
                        st.ready = false;
                        st.reloading = false;
                        st.unloaded_idle = false;
                        st.last_error = Some(format!("Speech reload failed: {e:#}"));
                        continue;
                    }
                }
            }

            let Some(ref mut stt) = engine else {
                listening_flag.store(false, Ordering::SeqCst);
                continue;
            };
            let vad_ref = vad.get_or_insert_with(|| {
                VadEngine::load_or_fallback(
                    Path::new(&cfg.vad_model_path),
                    cfg.vad_silence_ms.clamp(380, 1100),
                    32,
                )
            });

            steerer.reset();
            vad_ref.reset();
            {
                let mut st = ui.write();
                st.listening = true;
                st.partial_transcript.clear();
                st.last_error = None;
            }

            let res = run_continuous_listening(
                stt,
                &mut steerer,
                vad_ref,
                &hub,
                &ui,
                &listening_flag,
                question,
                &cmd_rx,
                &mut selected_device,
                cfg.contextual_correction,
                corrector,
                &speaker_verifier,
                speech_guard,
                #[cfg(target_os = "macos")]
                &mut quiet_mic,
            );

            stt.reset();
            idle_since = Instant::now();
            match res {
                Ok(ListenExit::Reload(cfg)) => return Some(cfg),
                Ok(ListenExit::Shutdown) => {
                    let mut st = ui.write();
                    st.listening = false;
                    st.rms_level = 0.0;
                    st.waveform = [0.0; 16];
                    break;
                }
                Ok(ListenExit::SwitchDevice) => {
                    // Immediately re-enter the loop with the newly selected microphone!
                    continue;
                }
                Ok(ListenExit::Muted) => {
                    let mut st = ui.write();
                    st.listening = false;
                    st.rms_level = 0.0;
                    st.waveform = [0.0; 16];
                }
                Err(e) => {
                    #[cfg(target_os = "macos")]
                    quiet_mic.reset();
                    tracing::error!("Always-listening mic stream error: {e:#}");
                    {
                        let mut st = ui.write();
                        st.listening = false;
                        st.rms_level = 0.0;
                        st.waveform = [0.0; 16];
                        st.last_error = Some(format!("Mic error: {e:#}"));
                    }
                    // If user did not mute, retry cleanly after a short backoff (e.g. USB mic reconnect)
                    if listening_flag.load(Ordering::SeqCst) {
                        match wait_to_retry(cmd_rx, listening_flag, &mut selected_device, Duration::from_secs(2)) {
                            ListenExit::Reload(cfg) => return Some(cfg),
                            ListenExit::Shutdown => break,
                            ListenExit::Muted | ListenExit::SwitchDevice => {}
                        }
                    }
                }
            }
            continue;
        }

        // Idle / muted: block on commands with 0% CPU usage; if `idle_unload_secs > 0` and
        // the STT model is still loaded in RAM, wake once when the timeout expires to free it!
        let cmd_res = if cfg.idle_unload_secs > 0 && engine.is_some() {
            let limit = Duration::from_secs(cfg.idle_unload_secs);
            let remaining = limit.saturating_sub(idle_since.elapsed());
            if remaining.is_zero() {
                Err(mpsc::RecvTimeoutError::Timeout)
            } else {
                cmd_rx.recv_timeout(remaining)
            }
        } else {
            cmd_rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
        };

        match cmd_res {
            Ok(VoiceCmd::Reload(cfg)) => return Some(cfg),
            Ok(VoiceCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if engine.take().is_some() {
                    vad = None;
                    unloaded_for_idle = true;
                    tracing::info!(
                        "Unloaded local STT model after {}s of inactivity to save RAM (will reload on shortcut)",
                        cfg.idle_unload_secs
                    );
                    let mut st = ui.write();
                    st.ready = true;
                    st.unloaded_idle = true;
                    st.reloading = false;
                    st.backend_label = if active_backend_label.is_empty() {
                        "Standby (model unloaded to save RAM)".into()
                    } else {
                        format!("{} · Standby (unloaded)", active_backend_label)
                    };
                }
            }
            Ok(VoiceCmd::StartListening) => {
                if engine.is_some() || (unloaded_for_idle && cfg.enabled) {
                    listening_flag.store(true, Ordering::SeqCst);
                } else {
                    listening_flag.store(false, Ordering::SeqCst);
                }
            }
            Ok(VoiceCmd::SetDevice(dev)) => {
                selected_device = dev;
            }
            Ok(VoiceCmd::StopListening) => {
                idle_since = Instant::now();
                listening_flag.store(false, Ordering::SeqCst);
                let mut st = ui.write();
                st.listening = false;
                st.rms_level = 0.0;
                st.waveform = [0.0; 16];
            }
        }
    }
    None
}

/// Waits before the microphone is opened again, unless a command comes first.
fn wait_to_retry(
    cmd_rx: &mpsc::Receiver<VoiceCmd>,
    listening_flag: &AtomicBool,
    selected_device: &mut Option<String>,
    wait: Duration,
) -> ListenExit {
    match cmd_rx.recv_timeout(wait) {
        Ok(VoiceCmd::Reload(cfg)) => ListenExit::Reload(cfg),
        Ok(VoiceCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => ListenExit::Shutdown,
        Ok(VoiceCmd::StopListening) => {
            listening_flag.store(false, Ordering::SeqCst);
            ListenExit::Muted
        }
        Ok(VoiceCmd::SetDevice(dev)) => {
            *selected_device = dev;
            ListenExit::SwitchDevice
        }
        Ok(VoiceCmd::StartListening) | Err(mpsc::RecvTimeoutError::Timeout) => ListenExit::SwitchDevice,
    }
}

/// Stops listening and says why when macOS gives the app silence instead of sound.
#[cfg(target_os = "macos")]
fn stop_if_refused(ui: &RwLock<VoiceUiState>, listening_flag: &AtomicBool) -> bool {
    let refused = crate::echo::microphone_refused();
    if refused {
        ui.write().last_error = Some(MICROPHONE_REFUSED.into());
        listening_flag.store(false, Ordering::SeqCst);
    }
    refused
}

enum ListenExit {
    Reload(VoiceConfig),
    Muted,
    SwitchDevice,
    Shutdown,
}

/// Always use Windows WASAPI's native `default_input_config()` (e.g. 44.1 kHz or 48 kHz)
/// and resample cleanly with `Resampler16k`. Never override rate/channels on WASAPI shared mode!
fn open_default_input_config(
    device: &cpal::Device,
) -> Result<(cpal::StreamConfig, cpal::SampleFormat)> {
    let def = device.default_input_config()?;
    let fmt = def.sample_format();
    Ok((def.into(), fmt))
}

fn build_resampled_input_stream(
    device: &cpal::Device,
    stream_cfg: &cpal::StreamConfig,
    sample_fmt: cpal::SampleFormat,
    pcm_tx: mpsc::SyncSender<Recorded>,
) -> Result<cpal::Stream> {
    let src_rate = stream_cfg.sample_rate.0;
    let channels = stream_cfg.channels as usize;
    let err_fn = |err| tracing::warn!("cpal audio input error: {err}");

    let stream = match sample_fmt {
        cpal::SampleFormat::F32 => {
            let mut resampler = Resampler16k::new(src_rate, channels);
            device.build_input_stream(
                stream_cfg,
                move |data: &[f32], _| {
                    let mono16 = resampler.push_interleaved(data);
                    if !mono16.is_empty() {
                        let _ = pcm_tx.try_send((Instant::now(), mono16));
                    }
                },
                err_fn,
                None,
            )?
        }
        cpal::SampleFormat::I16 => {
            let mut resampler = Resampler16k::new(src_rate, channels);
            device.build_input_stream(
                stream_cfg,
                move |data: &[i16], _| {
                    let f32s: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                    let mono16 = resampler.push_interleaved(&f32s);
                    if !mono16.is_empty() {
                        let _ = pcm_tx.try_send((Instant::now(), mono16));
                    }
                },
                err_fn,
                None,
            )?
        }
        cpal::SampleFormat::U16 => {
            let mut resampler = Resampler16k::new(src_rate, channels);
            device.build_input_stream(
                stream_cfg,
                move |data: &[u16], _| {
                    let f32s: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 - 32768.0) / 32768.0)
                        .collect();
                    let mono16 = resampler.push_interleaved(&f32s);
                    if !mono16.is_empty() {
                        let _ = pcm_tx.try_send((Instant::now(), mono16));
                    }
                },
                err_fn,
                None,
            )?
        }
        other => return Err(anyhow!("unsupported mic sample format {:?}", other)),
    };
    Ok(stream)
}

/// Starts the microphone as it is, with whatever it hears.
fn start_plain_mic(device: &cpal::Device, dev_name: &str) -> Result<(cpal::Stream, mpsc::Receiver<Recorded>)> {
    let (stream_cfg, sample_fmt) = open_default_input_config(device)?;
    let src_rate = stream_cfg.sample_rate.0;
    let channels = stream_cfg.channels as usize;

    tracing::info!(
        "Always-listening mic started: {} ({}Hz, {}ch, {:?})",
        dev_name,
        src_rate,
        channels,
        sample_fmt
    );
    // Audio arrives in chunks of about 10 ms and is dropped once this is full. Qwen3 can take seconds
    // to decode a long window on a slow CPU, so keep about 10 s.
    let (pcm_tx, pcm_rx) = mpsc::sync_channel::<Recorded>(1024);
    let stream = build_resampled_input_stream(device, &stream_cfg, sample_fmt, pcm_tx)?;
    stream.play()?;
    Ok((stream, pcm_rx))
}

/// Runs ONE continuous always-listening mic session across unlimited utterances until muted, device-switched, or shutdown.
#[allow(clippy::too_many_arguments)]
fn run_continuous_listening(
    stt: &mut TranscribeEngine,
    steerer: &mut IncrementalWordSteerer,
    vad: &mut VadEngine,
    hub: &SteeringHub,
    ui: &Arc<RwLock<VoiceUiState>>,
    listening_flag: &Arc<AtomicBool>,
    question: &Mutex<Question>,
    cmd_rx: &mpsc::Receiver<VoiceCmd>,
    selected_device: &mut Option<String>,
    contextual_correction: bool,
    corrector: &ContextSpeechCorrector,
    speaker_verifier: &SpeakerVerifier,
    speech_guard: &SpeechFeedbackGuard,
    #[cfg(target_os = "macos")] quiet_mic: &mut crate::echo::QuietMicSlot,
) -> Result<ListenExit> {
    #[cfg(target_os = "macos")]
    if stop_if_refused(ui, listening_flag) {
        return Ok(ListenExit::Muted);
    }
    let device = select_input_device(selected_device.as_deref())?;
    let dev_name = device.name().unwrap_or_else(|_| "Default Mic".into());
    #[cfg(target_os = "macos")]
    let devices = crate::echo::Devices::current(selected_device.as_deref(), &dev_name);
    #[cfg(target_os = "macos")]
    let quiet = quiet_mic.listen(devices);
    #[cfg(target_os = "macos")]
    let plain = if quiet.is_none() { Some(start_plain_mic(&device, &dev_name)?) } else { None };
    #[cfg(not(target_os = "macos"))]
    let plain = Some(start_plain_mic(&device, &dev_name)?);
    let pcm_rx = plain.as_ref().map(|(_, rx)| rx);
    #[cfg(target_os = "macos")]
    let pcm_rx = quiet.as_ref().map(|mic| mic.audio()).or(pcm_rx);
    let pcm_rx = pcm_rx.ok_or_else(|| anyhow!("no microphone started"))?;
    ui.write().mic_name = dev_name;

    let mut frames = Frames::new();
    question.lock().forget_sentence();
    // Ephemeral timestamped ring buffer (~1.5s) replays only unconsumed frames across barge-in boundaries
    let mut ring = AudioRingBuffer::new(48);
    let mut utterance_pcm: Vec<f32> = Vec::with_capacity(16_000);
    let session_clock = Instant::now();
    let session = crate::steerer::next_session();
    let mut utterance = session;
    let mut utterance_onset_ms: Option<u64> = None;
    let mut last_voiced_ms: Option<u64> = None;
    // When the last voiced sound was recorded.
    let mut spoken = Instant::now();
    let mut session_samples_16k: u64 = 0;
    let mut speech_epoch = hub.cancel_epoch();
    let mut stream_active = false;
    let mut last_partial = String::new();
    let mut speech_frames = 0usize;
    let mut quiet_frames = 0usize;
    let mut exit_reason = ListenExit::Muted;
    let silence_limit = vad.silence_limit_frames();
    let fuzzy_names = stt.allows_fuzzy_names();
    let mut missed = 0;
    let mut decode_errors = 0usize;
    #[cfg(target_os = "macos")]
    let mut devices_checked = Instant::now();

    while listening_flag.load(Ordering::SeqCst) {
        let mut switch_now = false;
        while let Ok(c) = cmd_rx.try_recv() {
            match c {
                VoiceCmd::Reload(cfg) => return Ok(ListenExit::Reload(cfg)),
                VoiceCmd::Shutdown => {
                    exit_reason = ListenExit::Shutdown;
                    listening_flag.store(false, Ordering::SeqCst);
                }
                VoiceCmd::StopListening => {
                    exit_reason = ListenExit::Muted;
                    listening_flag.store(false, Ordering::SeqCst);
                }
                VoiceCmd::SetDevice(dev) => {
                    *selected_device = dev;
                    exit_reason = ListenExit::SwitchDevice;
                    switch_now = true;
                }
                VoiceCmd::StartListening => {}
            }
        }
        if switch_now || !listening_flag.load(Ordering::SeqCst) {
            break;
        }

        #[cfg(target_os = "macos")]
        if !stream_active && devices_checked.elapsed() >= Duration::from_secs(1) {
            devices_checked = Instant::now();
            // The user may answer the macOS prompt only now.
            if stop_if_refused(ui, listening_flag) {
                break;
            }
            if !devices.unchanged() {
                exit_reason = ListenExit::SwitchDevice;
                break;
            }
        }

        let chunk = match pcm_rx.recv_timeout(Duration::from_millis(35)) {
            Ok(c) => {
                missed = 0;
                c
            }
            // Sound arrives even in a silent room, so a long gap means the microphone is gone.
            Err(mpsc::RecvTimeoutError::Timeout) if cfg!(target_os = "macos") && missed >= 100 => {
                // It never sent any, so setting it up again would not help.
                #[cfg(target_os = "macos")]
                if quiet.is_some() && session_samples_16k == 0 {
                    tracing::warn!("The microphone without the Mac's own sound sends nothing");
                    drop(quiet);
                    quiet_mic.give_up(devices);
                    return Ok(ListenExit::SwitchDevice);
                }
                return Err(anyhow!("the microphone stopped sending sound"));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                missed += 1;
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        frames.push(chunk);
        while let Some((recorded, frame)) = frames.next() {
            session_samples_16k = session_samples_16k.saturating_add(512);
            let (voiced, rms, _prob, ended) = vad.process(&frame);
            let now_ms = session_clock.elapsed().as_millis() as u64;
            if voiced {
                last_voiced_ms = Some(now_ms);
                spoken = recorded;
            }
            let frame_seq = ring.push(now_ms, rms, voiced, frame.clone());

            {
                let mut st = ui.write();
                st.rms_level = rms;
                st.waveform.rotate_left(1);
                st.waveform[15] = (rms * 32.0).clamp(0.06, 1.0);
            }

            if !stream_active {
                if voiced {
                    stt.begin_stream()?;
                    stream_active = true;
                    question.lock().sentence_began(recorded);
                    utterance = crate::steerer::next_session();
                    utterance_onset_ms = Some(now_ms);
                    last_voiced_ms = Some(now_ms);
                    utterance_pcm.clear();
                    speech_epoch = hub.cancel_epoch();
                    steerer.reset();
                    last_partial.clear();
                    speech_frames = 0;
                    quiet_frames = 0;
                    decode_errors = 0;

                    // Replay ONLY unconsumed ring frames (up to 14 frames / ~448ms) so opening
                    // interruption syllables ("no, Ahmed") are never clipped or double-fed!
                    let lead = ring.take_unconsumed_pcm(14);
                    if !lead.is_empty() {
                        if utterance_pcm.len() < 48_000 {
                            utterance_pcm.extend_from_slice(&lead);
                        }
                        let _ = stt.feed_voiced(&lead, true);
                        // Current frame was included in `lead`, skip feeding it twice!
                        speech_frames += 1;
                        quiet_frames = 0;
                        continue;
                    }
                } else {
                    continue;
                }
            }

            speech_frames += 1;
            if voiced {
                quiet_frames = 0;
            } else {
                quiet_frames += 1;
            }
            ring.mark_consumed(frame_seq);
            if voiced && utterance_pcm.len() < 48_000 {
                utterance_pcm.extend_from_slice(&frame);
            }

            // Feed clean un-distorted 16kHz PCM directly to local STT (Moonshine's CMVN frontend
            // and Nemotron's log-mel frontend handle low-RMS mics cleanly without pumping AGC).
            let decoded = stt.feed_voiced(&frame, voiced);
            if let Err(e) = &decoded {
                decode_errors += 1;
                if decode_errors == 1 {
                    tracing::warn!("Speech decoding failed: {e:#}");
                }
                if decode_errors == DECODE_ERRORS_SHOWN {
                    ui.write().last_error = Some(format!("Speech recognition error: {e:#}"));
                }
            }
            if let Ok(text) = decoded {
                decode_errors = 0;
                // D4.1 §2: Preserve trailing decoder boundary information BEFORE trimming!
                let had_trailing_ws = text.ends_with(char::is_whitespace);
                let trimmed = text.trim();
                if !trimmed.is_empty() && trimmed != last_partial {
                    last_partial = trimmed.to_string();
                    {
                        let mut st = ui.write();
                        st.partial_transcript = last_partial.clone();
                        // Words are arriving, so an earlier decoding error is over.
                        st.last_error = None;
                    }

                    let for_question = question.lock().hear(&last_partial, false, spoken);
                    if is_cancel_command(&last_partial) {
                        tracing::info!("Voice cancel keyword detected: {:?}", last_partial);
                        hub.request_cancel();
                    } else if for_question {
                        // This may still turn out to be a spoken Yes/No for the confirmation card. If
                        // not, the agent gets the whole sentence when it ends.
                    } else if speech_guard.is_likely_self_echo(&last_partial, false) {
                        // Ignore our own spoken playback echo
                    } else if speech_epoch != hub.cancel_epoch() {
                        // Discard the rest of an utterance interrupted by Stop.
                    } else {
                        // These are the user's words, so the answer being read out gives way.
                        speech_guard.stop();
                        let corrected_out = if contextual_correction {
                            corrector.correct_with(&last_partial, fuzzy_names)
                        } else {
                            crate::corrector::CorrectionOutcome {
                                raw_transcript: last_partial.clone(),
                                corrected: last_partial.clone(),
                                applied_replacements: Vec::new(),
                            }
                        };
                        let steerer_input = if had_trailing_ws
                            && !corrected_out.corrected.ends_with(char::is_whitespace)
                        {
                            format!("{} ", corrected_out.corrected)
                        } else {
                            corrected_out.corrected.clone()
                        };
                        loop {
                            let (decision, signal) =
                                steerer.on_partial_adaptive(&steerer_input, false);
                            match decision {
                                SteerDecision::Stop { .. } => {
                                    hub.request_cancel();
                                    break;
                                }
                                SteerDecision::Hold { raw } => {
                                    hub.set_paused(true);
                                    let mut ev = SteerEvent::voice_partial(raw.clone(), raw, 1)
                                        .in_session(session)
                                        .in_utterance(utterance)
                                        .with_revision(steerer.revision())
                                        .with_intent_generation(hub.intent_generation())
                                        .with_audio_sample_offset(session_samples_16k)
                                        .with_signal(SteerSignal::Hold)
                                        .with_raw_transcript(corrected_out.raw_transcript.clone());
                                    if let Some(onset) = utterance_onset_ms {
                                        ev = ev.with_speech_onset_ms(onset);
                                    }
                                    if let Some(lv) = last_voiced_ms {
                                        ev = ev.with_last_voiced_ms(lv);
                                    }
                                    hub.send(ev);
                                    break;
                                }
                                SteerDecision::PrepareSession { raw } => {
                                    let mut ev = SteerEvent::prepare_session(raw)
                                        .in_session(session)
                                        .in_utterance(utterance)
                                        .with_audio_sample_offset(session_samples_16k);
                                    if let Some(onset) = utterance_onset_ms {
                                        ev = ev.with_speech_onset_ms(onset);
                                    }
                                    hub.send(ev);
                                    break;
                                }
                                SteerDecision::EmitPartial {
                                    full,
                                    delta,
                                    word_count,
                                    ..
                                } => {
                                    tracing::info!(
                                        "Voice steer ({} words, {:?}, rev={}): full={:?} delta={:?}",
                                        word_count,
                                        signal,
                                        steerer.revision(),
                                        full,
                                        delta
                                    );
                                    let mut ev = SteerEvent::voice_partial(full, delta, word_count)
                                        .in_session(session)
                                        .in_utterance(utterance)
                                        .with_revision(steerer.revision())
                                        .with_intent_generation(hub.intent_generation())
                                        .with_prefix_tail(
                                            steerer.stable_prefix(),
                                            steerer.provisional_tail(),
                                        )
                                        .with_audio_sample_offset(session_samples_16k)
                                        .with_signal(signal)
                                        .with_raw_transcript(corrected_out.raw_transcript.clone());
                                    if let Some(onset) = utterance_onset_ms {
                                        ev = ev.with_speech_onset_ms(onset);
                                    }
                                    if let Some(lv) = last_voiced_ms {
                                        ev = ev.with_last_voiced_ms(lv);
                                    }
                                    hub.send(ev);
                                }
                                SteerDecision::None | SteerDecision::Finalize { .. } => break,
                            }
                        }
                    }
                }
            }

            // Wall-clock gaps between recognizer updates are not pauses. On a
            // loaded CPU, several voiced frames can share the same transcript.
            let vad_done = ended || quiet_frames >= silence_limit;
            let max_len = speech_frames >= 900;
            if vad_done || max_len {
                let final_text = stt.finalize().unwrap_or_else(|e| {
                    tracing::warn!("Final speech decoding failed: {e:#}");
                    last_partial.clone()
                });
                let chosen_raw = if final_text.trim().is_empty() {
                    last_partial.trim().to_string()
                } else {
                    final_text.trim().to_string()
                };

                if question.lock().sentence_ended(&chosen_raw, spoken, vad_done) {
                    if is_cancel_command(&chosen_raw) {
                        hub.request_cancel();
                    }
                    let mut st = ui.write();
                    st.partial_transcript.clear();
                    if !chosen_raw.is_empty() {
                        st.last_heard = chosen_raw;
                    }
                } else if !chosen_raw.is_empty() && !is_filler_noise(&chosen_raw) {
                    let is_stop = is_cancel_command(&chosen_raw);
                    let spk = speaker_verifier.verify(&utterance_pcm, is_stop);
                    let echo = speech_guard.is_likely_self_echo(&chosen_raw, is_stop);
                    let corr = if contextual_correction {
                        corrector.correct_with(&chosen_raw, fuzzy_names)
                    } else {
                        crate::corrector::CorrectionOutcome {
                            raw_transcript: chosen_raw.clone(),
                            corrected: chosen_raw.clone(),
                            applied_replacements: Vec::new(),
                        }
                    };
                    let chosen = corr.corrected;
                    tracing::info!(
                        "Voice utterance finalized: {:?} (speaker={:?}, echo={})",
                        chosen,
                        spk,
                        echo
                    );
                    {
                        let mut st = ui.write();
                        st.last_heard = chosen.clone();
                        st.partial_transcript.clear();
                    }
                    if is_stop {
                        hub.request_cancel();
                    } else if echo || !spk.should_accept_for_capture() {
                        tracing::debug!("Ignored utterance (echo={} speaker={:?})", echo, spk);
                    } else if let Some(commands) = buadive_core::app_command::parse(&chosen_raw)
                        .filter(|_| !steerer.has_started())
                    {
                        // Before the check for a cancel, because "Stop" may be heard before "listening".
                        tracing::info!("App commands: {commands:?}");
                        hub.send_app_commands(&commands);
                    } else if speech_epoch != hub.cancel_epoch() {
                        // Stop must also suppress a late confirmation after cancellation.
                    } else if let Some(fin) = steerer.finalize_utterance(&chosen) {
                        // D4.1 §3: Revision was allocated BEFORE reset. Even if final text
                        // equals the last emitted partial (`!fin.text_changed`), emit one
                        // explicit UtteranceEnd event so pending states wake immediately without
                        // scheduling duplicate work.
                        let mut ev = if fin.text_changed {
                            let sig = classify_speech_signal(&fin.full);
                            SteerEvent::voice_final(fin.full, fin.word_count)
                                .with_revision(fin.revision)
                                .with_signal(sig)
                        } else {
                            SteerEvent::utterance_end(fin.full, fin.word_count, fin.revision)
                        };
                        ev = ev
                            .in_session(session)
                            .in_utterance(utterance)
                            .with_intent_generation(hub.intent_generation())
                            .with_audio_sample_offset(session_samples_16k)
                            .with_raw_transcript(corr.raw_transcript);
                        if let Some(onset) = utterance_onset_ms {
                            ev = ev.with_speech_onset_ms(onset);
                        }
                        if let Some(lv) = last_voiced_ms {
                            ev = ev.with_last_voiced_ms(lv);
                        }
                        let ready = question.lock().hold(speech_epoch, ev);
                        if let Some(ev) = ready {
                            hub.send(ev);
                        }
                    }
                } else {
                    ui.write().partial_transcript.clear();
                }

                // Reset ONLY this utterance and STAY ALWAYS LISTENING!
                stt.reset();
                steerer.reset();
                vad.reset_utterance();
                utterance_pcm.clear();
                utterance_onset_ms = None;
                last_voiced_ms = None;
                last_partial.clear();
                stream_active = false;
                speech_frames = 0;
                quiet_frames = 0;
            }
        }
    }

    Ok(exit_reason)
}

fn is_cancel_command(text: &str) -> bool {
    let clean: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .trim()
        .to_ascii_lowercase();
    let clean = buadive_core::russian::command(&clean)
        .or_else(|| buadive_core::arabic::command(&clean))
        .or_else(|| buadive_core::indonesian::command(text).map(Into::into))
        .unwrap_or(clean);
    let mut command = clean.as_str();
    while let Some(rest) = ["okay ", "ok ", "hey ", "no ", "wait ", "please ", "just "].iter().find_map(|p| command.strip_prefix(p)) {
        command = rest.trim_start();
    }
    let command = command.strip_suffix(" please").unwrap_or(command);
    matches!(command, "stop" | "cancel" | "abort" | "stop now" | "cancel that" | "stop it" | "stop that" | "stop this"
        | "stop stop" | "stop stop stop" | "stop drawing" | "stop typing" | "stop clicking" | "cancel it" | "cancel this")
}

#[test]
fn natural_stop_phrases_cancel_but_other_uses_of_stop_do_not() {
    for text in ["Stop.", "Okay, stop.", "No, wait, stop it!", "Stop please", "stop drawing"] {
        assert!(is_cancel_command(text), "{text}");
    }
    for text in ["Stop the music", "Don't stop", "Open the bus stop page", "Okay"] {
        assert!(!is_cancel_command(text), "{text}");
    }
}

#[test]
fn indonesian_stop_words_cancel_but_requests_that_contain_them_do_not() {
    for text in ["Berhenti.", "Berhenti, berhenti!", "Oke, stop dulu.", "Tolong hentikan", "Batal."] {
        assert!(is_cancel_command(text), "{text}");
    }
    for text in ["Jangan berhenti", "Jangan tutup jendela", "Batalkan", "Batalkan pesanan ini", "Berhenti berlangganan", "Tunggu"] {
        assert!(!is_cancel_command(text), "{text}");
    }
}

#[cfg(test)]
fn same_transcript(a: &str, b: &str) -> bool {
    let normalized = |s: &str| s.trim().trim_end_matches(['.', '?', '!', ',']).to_lowercase();
    normalized(a) == normalized(b)
}

#[test]
fn confirmation_and_stray_speech_do_not_redirect_a_command() {
    assert!(same_transcript("Like this video.", "like this video"));
    assert!(!same_transcript("play this video", "pause this video"));
    assert!(is_filler_noise("I."));
    assert!(is_filler_noise("Uh, can you"));
    assert!(is_filler_noise("And you know"));
    assert!(!is_filler_noise("Pause."));
    assert!(!is_filler_noise("Open Google Docs"));
    assert!(is_filler_noise("Ну, эм"));
    assert!(!is_filler_noise("Да."));
    assert!(is_cancel_command("Стоп.") && is_cancel_command("Отмена."));
    // The start of "отмени последнее действие" must not cancel the run.
    assert!(!is_cancel_command("Отмени.") && !is_cancel_command("Отмени последнее действие"));
}

fn is_filler_noise(text: &str) -> bool {
    !crate::steerer::has_actionable_text(text)
}

/// Live diagnostic probe for `buadive test-mic`: opens the chosen input, records `duration_ms`,
/// resamples to 16 kHz, and reports device info, sample count, ambient/peak RMS, and Silero neural VAD probabilities.
/// On a Mac it then does the same with the microphone the app prefers, which leaves out the Mac's own sound.
pub fn probe_microphone(duration_ms: u64) -> Result<String> {
    let cfg = buadive_core::AppConfig::load().voice;
    #[cfg(target_os = "macos")]
    anyhow::ensure!(!crate::echo::microphone_refused(), MICROPHONE_REFUSED);
    let device = select_input_device(cfg.input_device.as_deref())?;
    let dev_name = device.name().unwrap_or_else(|_| "Default Mic".into());
    let (stream_cfg, sample_fmt) = open_default_input_config(&device)?;
    let (pcm_tx, pcm_rx) = mpsc::sync_channel::<Recorded>(256);
    let stream = build_resampled_input_stream(&device, &stream_cfg, sample_fmt, pcm_tx)?;
    stream.play()?;
    let target = Duration::from_millis(duration_ms.max(300));
    let levels = describe_levels(&pcm_rx, &cfg, target);
    drop(stream);

    let report = format!(
        "Device: {} | Native: {}Hz {}ch {:?} | {}",
        dev_name, stream_cfg.sample_rate.0, stream_cfg.channels, sample_fmt, levels
    );
    #[cfg(target_os = "macos")]
    let report = {
        let mut slot = crate::echo::QuietMicSlot::default();
        let quiet = slot.listen(crate::echo::Devices::current(cfg.input_device.as_deref(), &dev_name));
        let levels = match &quiet {
            Some(mic) => format!("{}Hz 1ch | {}", crate::echo::RATE, describe_levels(mic.audio(), &cfg, target)),
            None => "unavailable, so the app uses the microphone above (the log says why)".into(),
        };
        format!("{report}\nWithout the Mac's own sound: {levels}")
    };
    Ok(report)
}

/// Listens for `duration` and describes the sound that arrived.
fn describe_levels(pcm_rx: &mpsc::Receiver<Recorded>, cfg: &VoiceConfig, duration: Duration) -> String {
    let mut vad = VadEngine::load_or_fallback(Path::new(&cfg.vad_model_path), 512, 32);
    let mut acc = Vec::new();
    let mut total_samples = 0usize;
    let mut peak_rms = 0.0f32;
    let mut min_rms = f32::MAX;
    let mut peak_prob = 0.0f32;
    let mut voiced_frames = 0usize;
    let mut total_frames = 0usize;
    let started = Instant::now();

    while started.elapsed() < duration {
        if let Ok((_, chunk)) = pcm_rx.recv_timeout(Duration::from_millis(40)) {
            total_samples += chunk.len();
            acc.extend_from_slice(&chunk);
            while acc.len() >= 512 {
                let frame: Vec<f32> = acc.drain(..512).collect();
                let (voiced, rms, prob, _) = vad.process(&frame);
                peak_rms = peak_rms.max(rms);
                min_rms = min_rms.min(rms);
                peak_prob = peak_prob.max(prob);
                if voiced {
                    voiced_frames += 1;
                }
                total_frames += 1;
            }
        }
    }

    format!(
        "VAD: {} | 16kHz samples: {} ({} frames) | min_rms={:.5} peak_rms={:.5} | peak_speech_prob={:.3} | voiced_frames={}/{}",
        vad.label(),
        total_samples,
        total_frames,
        if min_rms == f32::MAX { 0.0 } else { min_rms },
        peak_rms,
        peak_prob,
        voiced_frames,
        total_frames
    )
}

#[test]
fn a_failing_microphone_still_obeys_commands_between_tries() {
    let (tx, rx) = mpsc::channel();
    let listening = AtomicBool::new(true);
    let mut device = Some("Broken USB".to_string());
    let long = Duration::from_secs(60);
    let started = Instant::now();

    tx.send(VoiceCmd::SetDevice(Some("Built-in".into()))).unwrap();
    assert!(matches!(wait_to_retry(&rx, &listening, &mut device, long), ListenExit::SwitchDevice));
    assert_eq!(device.as_deref(), Some("Built-in"));
    assert!(listening.load(Ordering::SeqCst));

    tx.send(VoiceCmd::Reload(VoiceConfig { steer_word_stride: 7, ..Default::default() })).unwrap();
    let ListenExit::Reload(cfg) = wait_to_retry(&rx, &listening, &mut device, long) else { panic!("the reload was lost") };
    assert_eq!(cfg.steer_word_stride, 7);

    tx.send(VoiceCmd::StopListening).unwrap();
    assert!(matches!(wait_to_retry(&rx, &listening, &mut device, long), ListenExit::Muted));
    assert!(!listening.load(Ordering::SeqCst));

    tx.send(VoiceCmd::Shutdown).unwrap();
    assert!(matches!(wait_to_retry(&rx, &listening, &mut device, long), ListenExit::Shutdown));
    assert!(started.elapsed() < long);

    // With no command it just tries again after the wait.
    assert!(matches!(wait_to_retry(&rx, &listening, &mut device, Duration::from_millis(1)), ListenExit::SwitchDevice));
}

#[cfg(target_os = "macos")]
#[test]
fn listing_microphones_does_not_open_any() {
    // Opening one takes tens of milliseconds, or as long as the question about access stays unanswered.
    let started = Instant::now();
    let names = list_input_devices();
    assert!(started.elapsed() < Duration::from_secs(1), "took {:?}", started.elapsed());
    let mut unique = names.clone();
    unique.dedup();
    assert_eq!(names, unique);
}

#[cfg(test)]
const RULES: AnswerRules = AnswerRules {
    is_answer: |said| {
        let text = said.text.to_lowercase();
        text.contains("no") || text.contains("can't") || text.starts_with("yes") && said.finished && !said.early
    },
    is_reply: |text| text == "Okay." || text == "Yeah, send it",
};

/// A question that has been on the screen since `shown`.
#[cfg(test)]
fn asking(shown: Instant) -> Question {
    let mut q = Question::default();
    q.open(RULES);
    q.shown = Some(shown);
    q
}

#[test]
fn an_answer_is_finished_only_when_the_speaker_stops() {
    let shown = Instant::now();
    let later = shown + Duration::from_secs(2);
    let mut q = asking(shown);
    q.sentence_began(later);
    assert!(q.hear("Yes", false, later));
    assert_eq!(q.answer, SpokenAnswer { text: "Yes".into(), finished: false, early: false });
    assert!(q.sentence_ended("Yes, send it.", later, true));
    assert_eq!(q.answer, SpokenAnswer { text: "Yes, send it.".into(), finished: true, early: false });
}

#[test]
fn a_sentence_that_answered_never_reaches_the_agent() {
    let shown = Instant::now();
    let later = shown + Duration::from_secs(2);
    let mut q = asking(shown);
    q.sentence_began(later);
    assert!(q.hear("No", false, later));
    q.close(later + Duration::from_millis(100));
    assert!(q.hear("No, send it", false, later), "the question is gone, the sentence is not over");
    assert!(q.sentence_ended("No, send it later.", later, true));
    assert_eq!(q.answer, SpokenAnswer::default(), "nobody is asking any more");

    let next = later + Duration::from_secs(1);
    q.sentence_began(next);
    assert!(!q.hear("Open Safari", false, next) && !q.sentence_ended("Open Safari", next, true), "the next sentence is a command");
}

#[test]
fn answer_words_are_no_task_even_when_they_answered_nothing() {
    let began = Instant::now();
    // The question came and went before the recognizer had a word.
    let mut q = Question::default();
    q.sentence_began(began);
    q.open(RULES);
    q.close(began + Duration::from_secs(1));
    assert!(q.sentence_ended("Yeah, send it", began, true));

    // It was spoken while the question was open, but the worker got to it only now.
    q.open(RULES);
    q.close(began + Duration::from_secs(9));
    q.sentence_began(began + Duration::from_secs(8));
    assert!(q.sentence_ended("Okay.", began + Duration::from_secs(8), true));
    q.sentence_began(began + Duration::from_secs(10));
    assert!(!q.sentence_ended("Okay.", began + Duration::from_secs(10), true), "nobody asked");
}

#[test]
fn a_command_spoken_while_a_question_opens_still_reaches_the_agent() {
    let began = Instant::now();
    let at = |seconds: u64| began + Duration::from_secs(seconds);
    let mut q = Question::default();
    q.sentence_began(began);
    assert!(!q.hear("Then open my", false, at(1)));
    q.open(RULES);
    q.shown = Some(at(1));
    assert!(q.hear("Then open my calendar and", false, at(3)), "it may still end in an answer");
    q.close(at(3));
    assert!(q.hear("Then open my calendar and add", false, at(4)));
    assert!(!q.sentence_ended("Then open my calendar and add lunch with Ann tomorrow", at(5), true));
}

#[test]
fn commands_wait_until_the_question_is_gone_and_a_stop_discards_them() {
    let hub = SteeringHub::new();
    let voice = VoiceEngine::without_microphone(hub.clone());
    let mut agent = hub.subscribe();
    let command = || SteerEvent::voice_final("Open my calendar", 3);
    assert!(voice.question.lock().hold(hub.cancel_epoch(), command()).is_some(), "nothing is asked");

    voice.confirm_opened(RULES);
    assert!(voice.question.lock().hold(hub.cancel_epoch(), command()).is_none());
    assert!(agent.try_recv().is_err());
    voice.confirm_closed();
    assert_eq!(agent.try_recv().unwrap().text, "Open my calendar");
    voice.confirm_closed();
    assert!(agent.try_recv().is_err(), "it is sent once");

    voice.confirm_opened(RULES);
    voice.question.lock().hold(hub.cancel_epoch(), command());
    hub.request_cancel();
    voice.confirm_closed();
    assert_eq!(agent.try_recv().unwrap().signal, SteerSignal::Stop);
    assert!(agent.try_recv().is_err());
}

#[test]
fn sound_from_before_the_question_was_visible_is_early_however_late_it_is_handled() {
    let shown = Instant::now() + Duration::from_secs(10);
    let ms = Duration::from_millis;
    for (began, early) in [
        (shown - ms(800), true),
        (shown - ms(1), true),
        (shown + ms(100), true),
        (shown + READING_TIME, false),
    ] {
        let mut q = asking(shown);
        q.sentence_began(began);
        q.sentence_ended("Yes.", began + ms(900), true);
        assert_eq!(!q.answer.finished || q.answer.early, early, "{:?}", began.checked_duration_since(shown));
        // The next sentence counts again.
        q.sentence_began(shown + ms(3_000));
        q.sentence_ended("Yes.", shown + ms(3_200), true);
        assert!(!q.answer.early);
    }

    // The card is still opening.
    let mut q = Question::default();
    q.open(RULES);
    q.sentence_began(shown);
    q.hear("Yes", false, shown);
    assert_eq!(q.answer, SpokenAnswer::default());
    q.shown = Some(shown + ms(50));
    q.sentence_ended("Yes.", shown + ms(900), true);
    assert_eq!(q.answer, SpokenAnswer::default(), "it was heard before the card was there");
}

#[test]
fn the_rest_of_a_sentence_that_was_cut_for_its_length_is_as_old_as_its_start() {
    let began = Instant::now();
    let shown = began + Duration::from_secs(20);
    let mut q = asking(shown);
    q.sentence_began(began);
    q.sentence_ended("A very long story", began + Duration::from_secs(29), false);
    q.sentence_began(began + Duration::from_secs(29));
    q.sentence_ended("Yes.", began + Duration::from_secs(30), true);
    assert!(q.answer.early);
}

#[test]
fn only_words_said_after_the_question_opened_can_refuse_it() {
    let began = Instant::now();
    let at = |ms: u64| began + Duration::from_millis(ms);
    let started = || {
        let mut q = Question::default();
        q.sentence_began(began);
        q.hear("I can't", false, at(900));
        q.open(RULES);
        q.shown = Some(at(1_000));
        q
    };
    // The speaker had stopped, or the recognizer was not done with the older words yet.
    for spoken in [at(990), at(1_400)] {
        let mut q = started();
        assert!(!q.sentence_ended("I can't come tonight, I can't.", spoken, true));
        assert_eq!(q.answer, SpokenAnswer::default());
    }
    let mut q = started();
    q.hear("I can't come", false, at(1_300));
    assert!(!q.sentence_ended("I can't come tonight", at(2_500), true), "it is a command");
    assert_eq!(q.answer, SpokenAnswer { text: "tonight".into(), finished: true, early: true });

    let mut q = started();
    q.hear("I can't come", false, at(1_300));
    q.hear("I can't come. No", false, at(2_500));
    assert_eq!(q.answer, SpokenAnswer { text: "No".into(), finished: false, early: true });
    assert!(q.sentence_ended("I can't come. No!", at(2_600), true), "it is a refusal");

    // A sentence of its own is never older than the question.
    let mut q = asking(at(1_000));
    q.sentence_began(at(1_100));
    q.hear("No", false, at(1_300));
    assert_eq!(q.answer.text, "No");
}

#[test]
fn a_frame_is_as_old_as_its_first_sample() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut frames = Frames::new();
    frames.push((at(0), vec![0.0; 500]));
    assert!(frames.next().is_none());
    frames.push((at(100), vec![1.0; 1_100]));
    let ages: Vec<_> = std::iter::from_fn(|| frames.next()).map(|(recorded, frame)| (recorded, frame.len())).collect();
    assert_eq!(ages, [(at(0), 512), (at(100), 512), (at(100), 512)]);
    // 64 samples are left over.
    frames.push((at(200), vec![2.0; 448 + 512]));
    assert_eq!(frames.next().map(|(recorded, frame)| (recorded, frame[63], frame[64])), Some((at(100), 1.0, 2.0)));
    assert_eq!(frames.next().map(|(recorded, _)| recorded), Some(at(200)));
    frames.push((at(300), vec![3.0; 512]));
    assert_eq!(frames.next().map(|(recorded, _)| recorded), Some(at(300)), "nothing older was left");
}
