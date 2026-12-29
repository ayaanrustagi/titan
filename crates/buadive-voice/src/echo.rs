//! Microphone input with the sound this Mac is playing removed, using Apple's voice processing.
use crate::capture::Recorded;
use crate::resampler::Resampler16k;
use anyhow::{Context, Result};
use coreaudio::audio_unit::audio_format::LinearPcmFlags;
use coreaudio::audio_unit::macos_helpers::{
    get_audio_device_ids, get_audio_device_supports_scope, get_default_device_id, get_device_name,
};
use coreaudio::audio_unit::render_callback::{self, data};
use coreaudio::audio_unit::{AudioUnit, Element, IOType, SampleFormat, Scope, StreamFormat};
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::sync::mpsc;
use std::time::Instant;

pub(crate) const RATE: u32 = 48_000;

const STREAM_FORMAT: u32 = 8;
const CURRENT_DEVICE: u32 = 2000;
const ENABLE_IO: u32 = 2003;
const AUTOMATIC_GAIN: u32 = 2101;
const OTHER_AUDIO_DUCKING: u32 = 2108;

#[repr(C)]
struct Ducking {
    advanced: u8,
    level: u32,
}

/// The Core Audio devices a microphone session is set up for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Devices {
    microphone: Option<u32>,
    output: Option<u32>,
    /// No microphone was chosen, or the chosen one is not connected.
    follows_default: bool,
}

impl Devices {
    /// `found` is the microphone that was picked for the `preferred` one.
    pub(crate) fn current(preferred: Option<&str>, found: &str) -> Self {
        let follows_default = preferred.map(str::trim) != Some(found);
        Self {
            microphone: if follows_default { get_default_device_id(true) } else { microphone_named(found) },
            output: get_default_device_id(false),
            follows_default,
        }
    }

    /// False once sound plays somewhere else, such as in headphones, or macOS moves to another
    /// microphone and none was chosen here.
    pub(crate) fn unchanged(&self) -> bool {
        self.still(get_default_device_id(true), get_default_device_id(false))
    }

    fn still(&self, default_microphone: Option<u32>, output: Option<u32>) -> bool {
        self.output == output && (!self.follows_default || self.microphone == default_microphone)
    }

    fn same(&self, other: &Self) -> bool {
        self.microphone == other.microphone && self.output == other.output
    }
}

/// A headset is often two devices with one name, and only one of them has a microphone.
fn microphone_named(name: &str) -> Option<u32> {
    get_audio_device_ids().ok()?.into_iter().find(|&id| {
        get_audio_device_supports_scope(id, Scope::Input).unwrap_or(false)
            && get_device_name(id).is_ok_and(|n| n == name)
    })
}

/// The quiet microphone, kept between sessions, and the devices it does not work with.
#[derive(Default)]
pub(crate) struct QuietMicSlot {
    mic: Option<QuietMic>,
    /// It is not tried again on these until one of them changes, because it would fail the same way.
    failed_on: Option<Devices>,
}

impl QuietMicSlot {
    /// Sets the microphone up ahead of time, unless it already is.
    pub(crate) fn prepare(&mut self, devices: Devices) {
        if self.failed(&devices) || self.mic.as_ref().is_some_and(|m| m.devices.same(&devices)) {
            return;
        }
        self.failed_on = None;
        self.mic = None;
        self.mic = QuietMic::new(devices)
            .inspect_err(|e| tracing::warn!("The Mac's own sound can't be left out of the microphone: {e:#}"))
            .ok();
    }

    /// The microphone is on until the returned value is dropped. None means the plain one is needed.
    pub(crate) fn listen(&mut self, devices: Devices) -> Option<Listening<'_>> {
        if !self.start(devices) {
            return None;
        }
        self.mic.as_mut().map(Listening)
    }

    fn start(&mut self, devices: Devices) -> bool {
        // One that was kept for a while may only need to be set up again.
        for _ in 0..2 {
            self.prepare(devices);
            let Some(mic) = &mut self.mic else { return false };
            match mic.start() {
                Ok(()) => return true,
                Err(e) => tracing::warn!("The microphone without the Mac's own sound did not start: {e:#}"),
            }
            self.reset();
        }
        self.give_up(devices);
        false
    }

    /// Leaves these devices to the plain microphone. Before the user allows the microphone, a
    /// failure says nothing about them.
    pub(crate) fn give_up(&mut self, devices: Devices) {
        self.reset();
        if microphone_allowed() {
            self.failed_on = Some(devices);
        }
    }

    pub(crate) fn reset(&mut self) {
        self.mic = None;
    }

    fn failed(&self, devices: &Devices) -> bool {
        self.failed_on.is_some_and(|d| d.same(devices))
    }
}

/// A microphone that is set up but off until `start`. Setting it up takes about 0.6 s and starting
/// it 0.1 s, so it is kept between sessions to catch the first word.
struct QuietMic {
    unit: AudioUnit,
    audio: mpsc::Receiver<Recorded>,
    devices: Devices,
}

impl QuietMic {
    fn new(devices: Devices) -> Result<Self> {
        let microphone = devices.microphone.context("microphone not found")?;
        let (tx, audio) = mpsc::sync_channel(1024);
        let mut resampler = Resampler16k::new(RATE, 1);
        let unit = open(microphone, move |samples| {
            let samples = resampler.push_interleaved(samples);
            if !samples.is_empty() {
                let _ = tx.try_send((Instant::now(), samples));
            }
        })?;
        Ok(Self { unit, audio, devices })
    }

    fn start(&mut self) -> Result<()> {
        while self.audio.try_recv().is_ok() {}
        Ok(self.unit.start()?)
    }
}

pub(crate) struct Listening<'a>(&'a mut QuietMic);

impl Listening<'_> {
    pub(crate) fn audio(&self) -> &mpsc::Receiver<Recorded> {
        &self.0.audio
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        let _ = self.0.unit.stop();
    }
}

fn open(microphone: u32, mut on_audio: impl FnMut(&[f32]) + Send + 'static) -> Result<AudioUnit> {
    let mut unit = AudioUnit::new(IOType::VoiceProcessingIO).context("voice processing is unavailable")?;
    unit.uninitialize()?;
    unit.set_property(ENABLE_IO, Scope::Input, Element::Input, Some(&1u32))?;
    unit.set_property(CURRENT_DEVICE, Scope::Global, Element::Input, Some(&microphone))?;
    // Automatic gain turns faint leftovers of a video into words.
    unit.set_property(AUTOMATIC_GAIN, Scope::Global, Element::Output, Some(&0u32))?;
    // Keep other apps as loud as macOS allows. Before macOS 14 this can't be changed.
    let _ = unit.set_property(OTHER_AUDIO_DUCKING, Scope::Global, Element::Output, Some(&Ducking { advanced: 0, level: 10 }));

    let mono = StreamFormat {
        sample_rate: RATE as f64,
        sample_format: SampleFormat::F32,
        flags: LinearPcmFlags::IS_FLOAT | LinearPcmFlags::IS_PACKED | LinearPcmFlags::IS_NON_INTERLEAVED,
        channels: 1,
    };
    let mono = mono.to_asbd();
    unit.set_property(STREAM_FORMAT, Scope::Output, Element::Input, Some(&mono))?;
    unit.set_property(STREAM_FORMAT, Scope::Input, Element::Output, Some(&mono))?;
    unit.set_render_callback(|mut args: render_callback::Args<data::NonInterleaved<f32>>| {
        args.data.channels_mut().for_each(|channel| channel.fill(0.));
        Ok(())
    })?;
    unit.set_input_callback(move |args: render_callback::Args<data::NonInterleaved<f32>>| {
        if let Some(samples) = args.data.channels().next() {
            on_audio(samples);
        }
        Ok(())
    })?;
    unit.initialize()?;
    Ok(unit)
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: *const AnyObject;
}

fn microphone_status() -> isize {
    // The voice thread has no pool of its own and asks once a second.
    autoreleasepool(|_| unsafe {
        msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio]
    })
}

/// Setting up a microphone without this makes macOS ask for it.
pub fn microphone_allowed() -> bool {
    const AUTHORIZED: isize = 3;
    microphone_status() == AUTHORIZED
}

/// True when macOS gives this app silence and will not ask the user again.
pub fn microphone_refused() -> bool {
    const RESTRICTED: isize = 1;
    const DENIED: isize = 2;
    matches!(microphone_status(), RESTRICTED | DENIED)
}

/// Opens the macOS menu with Voice Isolation, which only the user can choose.
pub fn show_microphone_modes() {
    const MICROPHONE_MODES: isize = 2;
    unsafe {
        let _: () = msg_send![class!(AVCaptureDevice), showSystemUserInterface: MICROPHONE_MODES];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices(microphone: u32, output: u32, follows_default: bool) -> Devices {
        Devices { microphone: Some(microphone), output: Some(output), follows_default }
    }

    #[test]
    fn a_new_default_microphone_matters_only_when_none_was_chosen() {
        assert!(devices(1, 9, true).still(Some(1), Some(9)));
        assert!(!devices(1, 9, true).still(Some(2), Some(9)));
        assert!(!devices(1, 9, true).still(None, Some(9)));
        assert!(devices(1, 9, false).still(Some(2), Some(9)));
    }

    #[test]
    fn a_new_output_always_matters() {
        for follows_default in [true, false] {
            assert!(!devices(1, 9, follows_default).still(Some(1), Some(8)));
        }
    }

    #[test]
    fn a_failed_quiet_microphone_is_skipped_until_a_device_changes() {
        let slot = QuietMicSlot { mic: None, failed_on: Some(devices(1, 9, true)) };
        assert!(slot.failed(&devices(1, 9, true)));
        // Choosing the same microphone by name does not make it work.
        assert!(slot.failed(&devices(1, 9, false)));
        assert!(!slot.failed(&devices(2, 9, true)));
        assert!(!slot.failed(&devices(1, 8, true)));
        assert!(!QuietMicSlot::default().failed(&devices(1, 9, true)));
    }
}
