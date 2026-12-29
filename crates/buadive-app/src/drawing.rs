//! Hands the agent's pointer and the answers on the screen to macos/Pointer.swift and macos/Answer.swift.
use buadive_cursor::native::{draw_with, Drawing};
use buadive_cursor::panel::{note_panel, on_main};
use buadive_voice::{speech_out::{speak_with, Speaker}, SpeechFeedbackGuard};
use std::ffi::{c_char, CString};
use std::sync::OnceLock;

/// All of them need the main thread.
mod swift {
    use super::c_char;
    unsafe extern "C" {
        pub fn bua_pointer_glide(x: f64, y: f64, seconds: f64, label: *const c_char, clicks: bool);
        pub fn bua_pointer_follow(x: f64, y: f64);
        pub fn bua_pointer_hide();
        pub fn bua_answer(json: *const c_char);
        pub fn bua_say(text: *const c_char, ended: extern "C" fn());
        pub fn bua_quiet();
    }
}

/// Lets the answers of `guard` be heard, through macos/Voice.swift.
pub fn give_voice(guard: SpeechFeedbackGuard) {
    static GUARD: OnceLock<SpeechFeedbackGuard> = OnceLock::new();
    extern "C" fn ended() {
        if let Some(guard) = GUARD.get() {
            guard.finished();
        }
    }
    let _ = GUARD.set(guard);
    // SAFETY: as in `start`.
    speak_with(Speaker {
        say: |text| {
            let text = CString::new(text.replace('\0', "")).unwrap_or_default();
            on_main(move |_| unsafe { swift::bua_say(text.as_ptr(), ended) });
        },
        quiet: || on_main(|_| unsafe { swift::bua_quiet() }),
    });
}

/// Call this before the first `CursorAnimator` starts.
pub fn start() {
    // SAFETY, for every call below: `on_main` runs it on the main thread, and the text outlives it.
    draw_with(Drawing {
        glide: |x, y, seconds, label, clicks| {
            note_panel();
            let label = CString::new(label.replace('\0', "")).unwrap_or_default();
            on_main(move |_| unsafe { swift::bua_pointer_glide(x.into(), y.into(), seconds, label.as_ptr(), clicks) });
        },
        follow: |x, y| on_main(move |_| unsafe { swift::bua_pointer_follow(x.into(), y.into()) }),
        hide: || on_main(|_| unsafe { swift::bua_pointer_hide() }),
        answer: |answer| {
            note_panel();
            let json = answer.and_then(|a| CString::new(serde_json::to_string(a).ok()?).ok());
            on_main(move |_| unsafe { swift::bua_answer(json.as_ref().map_or(std::ptr::null(), |j| j.as_ptr())) });
        },
    });
}
