//! The Mac window. SwiftUI draws it, from the state this file describes, and sends back what the
//! user does there. The settings and tasks themselves stay in `CompanionState`.
use super::native_state::{screen, visible_runs};
use super::*;
use buadive_core::{Uuid, VoiceFeedbackMode};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, CStr, CString};

/// The C functions in macos/WindowBridge.swift. All of them run on the main thread.
mod ffi {
    use std::ffi::c_char;
    unsafe extern "C" {
        pub fn bua_window_start(on_action: extern "C" fn(*const c_char));
        pub fn bua_window_update(json: *const c_char) -> bool;
        pub fn bua_window_open();
        pub fn bua_window_hide();
        pub fn bua_window_visible() -> bool;
        pub fn bua_window_rest();
        pub fn bua_window_level(level: f32);
        pub fn bua_window_picture(
            json: *const c_char, page: *const c_char, dark: bool, path: *const c_char,
        ) -> bool;
    }
}


static HANDLE: Mutex<Option<AppHandle<CompanionState>>> = Mutex::new(None);

thread_local! {
    /// What the window shows now, so that only changes cross to SwiftUI.
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
    /// Whether the state has changed since the window was last told.
    pub(super) static CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// The on/off settings. Names match `Switch` in macos/WindowState.swift.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Switch {
    FloatingNotch,
    HideNotch,
    AnswersOnScreen,
    CloseToMenuBar,
    StartAtLogin,
    LiveTyping,
    AgentCursor,
    FollowScreen,
    StreamActions,
    PointerIndependent,
    NumberedBadges,
    AskFirst,
    NetworkHealth,
    ContextCorrection,
    ListenOnStartup,
    SpeakAnswers,
    Vietnamese,
}

impl Switch {
    pub(super) const ALL: [Self; 17] = [
        Self::FloatingNotch, Self::HideNotch, Self::AnswersOnScreen, Self::CloseToMenuBar, Self::StartAtLogin,
        Self::LiveTyping, Self::AgentCursor, Self::FollowScreen, Self::StreamActions,
        Self::PointerIndependent, Self::NumberedBadges, Self::AskFirst, Self::NetworkHealth,
        Self::ContextCorrection, Self::ListenOnStartup, Self::SpeakAnswers, Self::Vietnamese,
    ];

    pub(super) fn is_on(self, s: &CompanionState) -> bool {
        let cfg = &s.cfg_snapshot;
        match self {
            Self::FloatingNotch => cfg.floating_notch,
            Self::HideNotch => cfg.hide_notch,
            Self::AnswersOnScreen => cfg.answers_on_screen,
            Self::CloseToMenuBar => cfg.close_to_tray,
            Self::StartAtLogin => crate::startup::is_launch_at_startup_enabled(),
            Self::LiveTyping => s.live_word_steer,
            Self::AgentCursor => cfg.animate_cursor,
            Self::FollowScreen => cfg.dom_event_steering,
            Self::StreamActions => cfg.streaming_execution,
            Self::PointerIndependent => cfg.pointer_independent_mode,
            Self::NumberedBadges => cfg.set_of_mark_enabled,
            Self::AskFirst => !skips_approval(cfg),
            Self::NetworkHealth => cfg.network_health_monitoring,
            Self::ContextCorrection => cfg.voice.contextual_correction,
            Self::ListenOnStartup => cfg.voice.always_listening,
            Self::SpeakAnswers => cfg.voice.feedback_mode != VoiceFeedbackMode::Silent,
            Self::Vietnamese => cfg.voice.cohere_vietnamese,
        }
    }

    /// Changes the setting in memory. `flip` saves it and tells the parts of the app that use it.
    fn set(self, s: &mut CompanionState, on: bool) {
        let cfg = &mut s.cfg_snapshot;
        match self {
            Self::FloatingNotch => cfg.floating_notch = on,
            Self::HideNotch => cfg.hide_notch = on,
            Self::AnswersOnScreen => cfg.answers_on_screen = on,
            Self::CloseToMenuBar => cfg.close_to_tray = on,
            Self::StartAtLogin => cfg.launch_at_startup = on,
            Self::LiveTyping => s.live_word_steer = on,
            Self::AgentCursor => cfg.animate_cursor = on,
            Self::FollowScreen => cfg.dom_event_steering = on,
            Self::StreamActions => cfg.streaming_execution = on,
            Self::PointerIndependent => cfg.pointer_independent_mode = on,
            Self::NumberedBadges => cfg.set_of_mark_enabled = on,
            Self::AskFirst => cfg.confirm_dialog_enabled = on,
            Self::NetworkHealth => cfg.network_health_monitoring = on,
            Self::ContextCorrection => cfg.voice.contextual_correction = on,
            Self::ListenOnStartup => cfg.voice.always_listening = on,
            Self::SpeakAnswers => {
                cfg.voice.feedback_mode = if on { VoiceFeedbackMode::Conversational } else { VoiceFeedbackMode::Silent };
                if let Some(deps) = &s.deps { deps.voice.speech_guard().set_mode(cfg.voice.feedback_mode); }
            }
            Self::Vietnamese => cfg.voice.cohere_vietnamese = on,
        }
    }
}

/// What the user did. Field names match `Action` in macos/WindowState.swift.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
enum Action {
    Draft { text: String },
    Submit { text: String },
    Voice,
    Stop,
    SelectRun { id: String },
    NewTask,
    Details { on: bool },
    CopyRun { id: String, json: bool },
    CopyEvent { id: String },
    ClearMemory,
    ClearLens,
    Model { id: String },
    Effort { id: String },
    RefreshModels,
    Account { id: Option<Uuid> },
    AddAccount { name: String },
    RemoveAccount,
    SignIn,
    SignOut,
    /// Looks for Claude Code and its sign-in now, not at the next minute.
    LookForClaude,
    SpeechModel { index: usize },
    InstallVoice,
    Microphone { name: Option<String> },
    RefreshMicrophones,
    MicrophoneModes,
    IdleUnload { seconds: u64 },
    Switch { name: Switch, on: bool },
    NotchStyle { detailed: bool },
    CheckNetwork,
    Record { on: bool },
    Shortcut { key: String, cmd: bool, ctrl: bool, alt: bool, shift: bool },
    Permission { page: String },
    Setup { page: usize },
    FinishSetup,
    /// Changes nothing. The window asks for the current state with it.
    Refresh,
    Open,
    Close,
}

extern "C" fn on_action(json: *const c_char) {
    // SAFETY: Swift passes a string that lives until this returns.
    let json = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    match serde_json::from_str::<Action>(&json) {
        Ok(action) => {
            if let Some(handle) = HANDLE.lock().as_ref() {
                handle.change(move |s, _| apply(s, action));
            }
        }
        Err(e) => tracing::error!("The window sent something unknown: {e}"),
    }
}

/// Creates the window without showing it. Call once, on the main thread.
pub(super) fn start(handle: AppHandle<CompanionState>) {
    *HANDLE.lock() = Some(handle);
    // SAFETY: on the main thread, and the picture is part of the program.
    unsafe { ffi::bua_window_start(on_action) };
}

pub(super) fn open(s: &CompanionState) {
    show(s);
    // SAFETY: on the main thread.
    unsafe { ffi::bua_window_open() };
}

pub(super) fn hide() {
    if exists() {
        // SAFETY: on the main thread, where all of the app's state changes happen.
        unsafe { ffi::bua_window_hide() };
    }
}

/// Without a window the app has no Dock icon. The first window brings it.
pub(super) fn stay_in_menu_bar() {
    // SAFETY: on the main thread.
    unsafe { ffi::bua_window_rest() };
}

pub(super) fn is_visible() -> bool {
    // SAFETY: on the main thread, where all of the app's state changes happen.
    exists() && unsafe { ffi::bua_window_visible() }
}

/// False in the tests and the command line tools, which have no window and no main thread to ask.
fn exists() -> bool {
    HANDLE.lock().is_some()
}

/// Runs several times for every event the app gets, also when nothing changed. A window that cannot
/// be seen hears of the changes when it is back.
pub(super) fn publish(s: &mut CompanionState) {
    if !CHANGED.get() { return; }
    number_toast(s);
    if is_visible() {
        CHANGED.set(false);
        show(s);
    }
}

/// Takes the message out once it is on its way, so that it does not come back later. The number
/// makes the same words show again when they are said again.
fn number_toast(s: &mut CompanionState) {
    // A switch that moves says enough by itself.
    if let Some(text) = s.toast.take().filter(|text| text != "Saved settings") {
        let number = s.said.as_ref().map_or(1, |(number, _)| number + 1);
        s.said = Some((number, text));
    }
}

fn show(s: &CompanionState) {
    // SAFETY: on the main thread.
    unsafe { ffi::bua_window_level(if s.voice_ui.listening { s.voice_ui.rms_level } else { 0. }) };
    let next = screen(s).to_string();
    SHOWN.with_borrow_mut(|shown| {
        if *shown == next {
            return;
        }
        let Ok(json) = CString::new(next.as_str()) else { return };
        // SAFETY: on the main thread, and `json` outlives the call.
        if !unsafe { ffi::bua_window_update(json.as_ptr()) } {
            tracing::error!("The window could not read its state");
        }
        *shown = next;
    });
}

fn apply(s: &mut CompanionState, action: Action) {
    match action {
        Action::Draft { text } => {
            s.goal_edit = TextEdit::new(&text);
            s.handle_goal_changed();
        }
        Action::Submit { text } => {
            s.goal_edit = TextEdit::new(&text);
            s.submit_goal();
        }
        Action::Voice => s.toggle_voice(),
        Action::Stop => s.stop_active(),
        Action::SelectRun { id } => {
            s.composing = false;
            s.selected_run_id = Some(id);
        }
        Action::NewTask => {
            // What is said during a task goes to that task, so its page stays.
            s.composing = !s.live_status.running;
            s.reset_session();
            if s.live_status.running {
                s.toast = Some("The next task starts fresh. Notes and memory stay.".into());
            }
        }
        Action::Details { on } => s.details = on,
        Action::CopyRun { id, json } => copy_run(s, &id, json),
        Action::CopyEvent { id } => copy_event(s, &id),
        Action::ClearMemory => s.clear_memory(),
        Action::ClearLens => s.clear_lens(),
        Action::Model { id } => s.choose_model(id.trim()),
        Action::Effort { id } => {
            if let Some(effort) = ReasoningEffort::from_str_loose(&id) {
                s.cfg_snapshot.reasoning_effort = effort;
                s.commit_config(true);
                s.prewarm_selected_provider();
            }
        }
        Action::RefreshModels => s.trigger_provider_discovery(true),
        Action::Account { id } => s.choose_account(ProviderKind::Claude, id),
        Action::AddAccount { .. } | Action::RemoveAccount if s.live_status.running => {
            s.toast = Some("Stop the task before you change its account.".into());
        }
        Action::AddAccount { name } => {
            s.adding_account = Some(ProviderKind::Claude);
            s.account_name = TextEdit::new(&name);
            s.create_account();
        }
        // The window has already asked, so both of these go straight past their own question.
        Action::RemoveAccount => {
            s.remove_confirm = true;
            s.remove_account();
        }
        Action::SignOut => {
            s.signout_confirm = Some(ProviderKind::Claude);
            s.connect_provider(ProviderKind::Claude, true, true);
        }
        Action::SignIn => {
            let installed = s.providers.iter().any(|p| p.kind == ProviderKind::Claude && p.installed);
            s.connect_provider(ProviderKind::Claude, installed, false);
        }
        Action::LookForClaude => if is_visible() { s.recheck_sign_in() },
        Action::SpeechModel { index } => {
            if let Some(model) = SpeechModel::ALL.get(index) {
                s.choose_speech_model(*model);
            }
        }
        Action::InstallVoice => s.install_voice(),
        Action::Microphone { name } => s.select_microphone(name),
        Action::RefreshMicrophones => s.input_devices = list_input_devices(),
        Action::MicrophoneModes => buadive_voice::show_microphone_modes(),
        Action::IdleUnload { seconds } => {
            s.cfg_snapshot.voice.idle_unload_secs = seconds;
            s.commit_config(true);
            reload_voice(s);
        }
        Action::Switch { name, on } => flip(s, name, on),
        Action::NotchStyle { detailed } => {
            s.cfg_snapshot.notch_mode = if detailed { NotchMode::Detailed } else { NotchMode::Compact };
            s.commit_config(true);
        }
        Action::CheckNetwork => s.check_network_now(),
        Action::Record { on } => {
            s.recording_hotkey = on;
            s.hotkey_error = None;
        }
        Action::Shortcut { key, cmd, ctrl, alt, shift } => {
            s.record_chord(&[(cmd, "Cmd"), (ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")], recordable(&key));
        }
        Action::Permission { page } => s.open_privacy_settings(&page),
        Action::Setup { page } => s.setup_page = Some(page.min(LAST_SETUP_PAGE)),
        Action::FinishSetup => s.finish_setup(false),
        Action::Refresh => {}
        Action::Open => open(s),
        Action::Close => {
            if !s.hide_to_tray(crate::notch::tray_ready()) {
                hide();
                if let Some(app) = &s.app_handle {
                    app.quit();
                }
            }
        }
    }
}

fn flip(s: &mut CompanionState, switch: Switch, on: bool) {
    if switch == Switch::StartAtLogin {
        if let Err(e) = crate::startup::set_launch_at_startup(on) {
            s.toast = Some(format!("Start at login could not be changed: {e:#}"));
            return;
        }
    }
    switch.set(s, on);
    match switch {
        Switch::LiveTyping => return,
        // The popup can also turn itself off until the app quits.
        Switch::AskFirst => crate::confirm::BYPASS.store(false, Ordering::Relaxed),
        Switch::ListenOnStartup => {
            if let Some(deps) = &s.deps {
                if on { deps.voice.start_listening() } else { deps.voice.stop_listening() }
            }
        }
        _ => {}
    }
    s.commit_config(true);
    if matches!(switch, Switch::ContextCorrection | Switch::Vietnamese) {
        reload_voice(s);
    }
}

fn reload_voice(s: &CompanionState) {
    if let Some(deps) = &s.deps {
        deps.voice.reload(s.cfg_snapshot.voice.clone());
    }
}

fn copy_run(s: &mut CompanionState, id: &str, json: bool) {
    let Some(run) = s.runs.iter().find(|r| r.run_id == id) else { return };
    let (text, label) = if json { (run.to_json_pretty(), "JSON") } else { (run.to_markdown(), "Markdown") };
    s.copy_text(&text, label);
}

fn copy_event(s: &mut CompanionState, id: &str) {
    let Some(event) = s.runs.iter().flat_map(|r| &r.events).find(|e| e.id == id) else { return };
    let (text, label) = (event.to_markdown(), format!("step {}", event.step));
    s.copy_text(&text, &label);
}

/// The name a shortcut stores for the key SwiftUI reports: one character, "Space" or "F5".
fn recordable(key: &str) -> Option<String> {
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
        return shortcut_key(&Key::Function(n), None);
    }
    if key == "Space" {
        return Some(key.into());
    }
    shortcut_key(&Key::Text(key.into()), None)
}

/// Draws one page of the window, for `buadive snap`. A name that ends in `-dark` is drawn dark.
pub(super) fn picture(s: &CompanionState, page: &str, path: &str) -> anyhow::Result<()> {
    let (page, dark) = page.strip_suffix("-dark").map_or((page, false), |name| (name, true));
    let (json, page, file) = (CString::new(screen(s).to_string())?, CString::new(page)?, CString::new(path)?);
    // SAFETY: `snap` runs on the main thread, and every pointer outlives the call.
    let drawn = unsafe {
        ffi::bua_window_picture(json.as_ptr(), page.as_ptr(), dark, file.as_ptr())
    };
    anyhow::ensure!(drawn, "The window could not be drawn");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn every_switch_changes_its_own_setting_and_no_other() {
        for changed in Switch::ALL.into_iter().filter(|s| *s != Switch::StartAtLogin) {
            let mut s = CompanionState::preview_demo();
            let before = Switch::ALL.map(|switch| switch.is_on(&s));
            let flipped = !changed.is_on(&s);
            changed.set(&mut s, flipped);
            for (switch, was_on) in Switch::ALL.into_iter().zip(before) {
                assert_eq!(switch.is_on(&s) != was_on, switch == changed, "{changed:?} moved {switch:?}");
            }
        }
    }

    #[test]
    fn asking_first_is_the_opposite_of_the_saved_bypass() {
        let mut s = CompanionState::preview_demo();
        Switch::AskFirst.set(&mut s, false);
        assert!(!s.cfg_snapshot.confirm_dialog_enabled);
        assert!(skips_approval(&s.cfg_snapshot));
    }

    #[test]
    fn reads_what_the_window_sends() {
        assert_eq!(action(r#"{"do":"submit","text":"open Notes"}"#), Action::Submit { text: "open Notes".into() });
        assert_eq!(action(r#"{"do":"switch","name":"askFirst","on":true}"#),
            Action::Switch { name: Switch::AskFirst, on: true });
        assert_eq!(action(r#"{"do":"account"}"#), Action::Account { id: None });
        assert_eq!(action(r#"{"do":"lookForClaude"}"#), Action::LookForClaude);
        assert_eq!(action(r#"{"do":"microphone","name":null}"#), Action::Microphone { name: None });
        assert!(serde_json::from_str::<Action>(r#"{"do":"format disk"}"#).is_err());
    }

    #[test]
    fn a_new_task_clears_the_page_until_a_task_is_picked() {
        let mut s = CompanionState::preview_demo();
        let id = s.runs[0].run_id.clone();
        apply(&mut s, Action::NewTask);
        assert!(screen(&s)["run"].is_null());
        apply(&mut s, Action::SelectRun { id: id.clone() });
        assert_eq!(screen(&s)["run"]["id"], id);
    }

    #[test]
    fn a_new_task_during_a_task_keeps_its_page() {
        let mut s = CompanionState::preview_demo();
        s.live_status.running = true;
        apply(&mut s, Action::NewTask);
        assert!(!screen(&s)["run"].is_null());
        assert!(s.toast.is_some());
    }

    #[test]
    fn accounts_stay_as_they_are_during_a_task() {
        let mut s = CompanionState::preview_demo();
        s.live_status.running = true;
        let before = s.cfg_snapshot.accounts.len();
        apply(&mut s, Action::AddAccount { name: "Work".into() });
        assert_eq!(s.cfg_snapshot.accounts.len(), before);
        assert!(s.toast.is_some());
    }

    #[test]
    fn a_message_is_sent_once_and_the_same_words_again_count_as_new() {
        let mut s = CompanionState::preview_demo();
        s.toast = Some("Copied Markdown to clipboard".into());
        CHANGED.set(true);
        publish(&mut s);
        let first = screen(&s)["toast"].clone();
        assert_eq!(first["text"], "Copied Markdown to clipboard");
        publish(&mut s);
        assert_eq!(screen(&s)["toast"], first);
        s.toast = Some("Copied Markdown to clipboard".into());
        CHANGED.set(true);
        publish(&mut s);
        assert_ne!(screen(&s)["toast"]["id"], first["id"]);
    }

    #[test]
    fn saving_a_setting_says_nothing_but_a_failure_does() {
        let mut s = CompanionState::preview_demo();
        s.toast = Some("Saved settings".into());
        CHANGED.set(true);
        publish(&mut s);
        assert!(screen(&s)["toast"].is_null());
        s.toast = Some("Save error: disk full".into());
        publish(&mut s);
        assert_eq!(screen(&s)["toast"]["text"], "Save error: disk full");
    }

    #[test]
    fn the_shortcut_that_is_already_set_ends_the_recording() {
        let mut s = CompanionState::preview_demo();
        assert!(!s.end_recording());
        apply(&mut s, Action::Record { on: true });
        assert!(s.end_recording());
        assert!(!s.recording_hotkey);
    }

    #[test]
    fn only_keys_a_shortcut_can_use_are_recorded() {
        assert_eq!(recordable("k").as_deref(), Some("K"));
        assert_eq!(recordable("Space").as_deref(), Some("Space"));
        assert_eq!(recordable("F5").as_deref(), Some("F5"));
        assert_eq!(recordable("F12"), None);
        assert_eq!(recordable("f").as_deref(), Some("F"));
        assert_eq!(recordable("é"), None);
        assert_eq!(recordable(""), None);
    }

    #[test]
    fn a_shortcut_without_a_modifier_is_refused_and_recording_goes_on() {
        let mut s = CompanionState::preview_demo();
        apply(&mut s, Action::Record { on: true });
        apply(&mut s, Action::Shortcut { key: "k".into(), cmd: false, ctrl: false, alt: false, shift: false });
        assert!(s.recording_hotkey && s.hotkey_error.is_some());
    }

    #[test]
    fn the_list_shows_the_newest_tasks_first() {
        let mut s = CompanionState::preview_demo();
        let first = s.runs[0].clone();
        s.runs = (0..60).map(|n| RunTrace { run_id: n.to_string(), ..first.clone() }).collect();
        let shown = visible_runs(&s);
        assert_eq!((shown[0].run_id.as_str(), shown.len()), ("59", 24));
    }
}
