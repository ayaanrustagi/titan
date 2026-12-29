//! Dive 3 sleek dark monotone human confirmation popup with live voice Yes/No approval
//! and 1-click "Bypass all" toggle.
//!
//! Replaces the legacy Win32 `MessageBoxW` with a custom borderless layered obsidian card
//! (`tiny_skia` + bundled Inter typography) positioned cleanly below the Dynamic Notch:
//! - Registers `set_confirm_dialog_hwnd(hwnd)` on creation so Titan's own synthetic
//!   mouse/keyboard engine cannot click or type into it
//! - While listening is on, hears live local speech via `VoiceEngine::confirm_opened`
//!   so saying **"Yes" / "Allow" / "Go ahead"** approves, **"No" / "Cancel" / "Stop"** denies, and
//!   **"Bypass all" / "Always allow"** disables future popups until the app quits
//! - Also responds to mouse clicks (**Allow**, **Deny**, **Bypass all**) and keyboard
//!   (`Y` = Allow, `N` / `Esc` = Deny)
//!
//! macOS draws the question in SwiftUI (macos/Question.swift) inside a panel that this file owns, and
//! falls back to a system dialog without one.

use buadive_core::SteeringHub;
use buadive_cursor::set_confirm_dialog_hwnd;
use buadive_cursor::typography::{draw_text, inter, measure_text};
use buadive_voice::{AnswerRules, SpokenAnswer, VoiceEngine};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::OnceLock;
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};
#[cfg(windows)]
use windows::core::w;
#[cfg(windows)]
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor,
    SetTimer, SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow, CS_HREDRAW,
    CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, IDC_HAND, MSG, SM_CXSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOWNOACTIVATE, ULW_ALPHA, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_SETCURSOR,
    WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CARD_W: i32 = 432;
const CARD_H: i32 = 164;
#[cfg(windows)]
const TIMER_POLL_ID: usize = 0xC0F1;
#[cfg(target_os = "macos")]
const POLL: Duration = Duration::from_millis(35);
/// A question nobody answers is a refusal.
#[cfg(target_os = "macos")]
const ANSWER_TIME: Duration = Duration::from_secs(60);

/// Set by "Bypass all" until the app quits. The lasting switch is in Settings.
pub static BYPASS: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmRequest {
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    Approved,
    Denied,
    /// Approves this action and all later ones until the app quits.
    BypassAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitBtn {
    None,
    Allow,
    Deny,
    BypassAll,
}

impl ConfirmRequest {
    #[allow(dead_code)]
    pub fn format_body(&self) -> String {
        let mut s = format!(
            "Action: {}\nTarget: {}",
            self.action.trim(),
            if self.target.trim().is_empty() {
                "Active window"
            } else {
                self.target.trim()
            }
        );
        if !self.detail.trim().is_empty() {
            s.push_str("\nDetails: ");
            s.push_str(self.detail.trim());
        }
        s
    }
}

/// Refuse wherever they occur, because "okay, wait" is not a yes. So does every word that ends in "n't".
const REFUSALS: &[&str] = &[
    "no", "nope", "nah", "not", "never", "nevermind", "deny", "denied", "cancel", "stop", "abort", "reject", "refuse",
    "wait", "hold", "hang", "dont", "cant", "cannot", "wont",
];
const APPROVALS: &[&str] = &[
    "yes", "yeah", "yep", "yup", "ok", "okay", "sure", "allow", "approve", "approved", "confirm", "confirmed", "continue",
];
const APPROVING_PHRASES: &[&str] = &["go ahead", "do it", "please do", "send it", "post it", "submit it"];
/// Approve nothing by themselves, but may stand in a sentence that does: "Yes, please send it".
const FILLERS: &[&str] = &["please", "go", "ahead", "do", "send", "post", "submit", "it", "this", "that"];
/// Often follow a yes or a no, but approve nothing: "Yes, delete it", "No, thank you".
const RESTATEMENTS: &[&str] = &[
    "delete", "remove", "run", "open", "type", "press", "click", "paste", "buy", "pay", "all", "now", "thanks", "thank", "you",
];
/// Count only as the whole sentence, because they also approve everything that comes later.
const NO_MORE_QUESTIONS: &[&str] = &[
    "bypass all", "always allow", "bypass permissions", "bypass action", "bypass", "stop asking", "don't ask again",
    "do not ask again",
];

/// Lowercase words with single spaces between them and no punctuation.
fn spoken_words(transcript: &str) -> String {
    let clean: String = transcript
        .to_lowercase()
        .replace('’', "'")
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Classifies a complete spoken sentence heard while the confirmation card is active. One refusal is
/// enough, but an approval must contain nothing else.
pub fn classify_voice_approval(transcript: &str) -> Option<ConfirmOutcome> {
    use buadive_core::indonesian;
    let clean = spoken_words(transcript);
    if NO_MORE_QUESTIONS.contains(&clean.as_str()) {
        return Some(ConfirmOutcome::BypassAll);
    }
    if indonesian::answer(transcript) == Some(false)
        || clean.split(' ').any(|w| REFUSALS.contains(&w) || w.ends_with("n't"))
    {
        return Some(ConfirmOutcome::Denied);
    }
    let clean = clean.replace("go ahead and ", "go ahead ");
    let approves = |w: &str| APPROVALS.contains(&w) || indonesian::answer(w) == Some(true);
    let nothing_else = clean.split(' ').all(|w| approves(w) || FILLERS.contains(&w));
    let approved = clean.split(' ').any(approves) || APPROVING_PHRASES.iter().any(|p| clean.contains(p));
    (nothing_else && approved).then_some(ConfirmOutcome::Approved)
}

/// Unfinished words, and a sentence that began before the question, can refuse but never approve.
fn spoken_answer(said: &SpokenAnswer) -> Option<ConfirmOutcome> {
    let reply = said.finished && !said.early;
    let answer = classify_voice_approval(&said.text).filter(|a| reply || *a == ConfirmOutcome::Denied);
    // The next word shows whether this is "don't" or "don't ask again".
    let undecided = !said.finished
        && !said.early
        && matches!(spoken_words(&said.text).as_str(), "don't" | "don't ask" | "do not" | "do not ask");
    answer.filter(|_| !undecided)
}

/// Whether a whole sentence was only a reply. Such a sentence must never become a task, also when it
/// came too early to count or had too many words: "Yes, delete it."
fn is_reply(transcript: &str) -> bool {
    use buadive_core::indonesian;
    let clean = spoken_words(transcript).replace("go ahead and ", "go ahead ");
    if clean.is_empty() || NO_MORE_QUESTIONS.contains(&clean.as_str()) {
        return !clean.is_empty();
    }
    let answers = |w: &str| {
        APPROVALS.contains(&w) || REFUSALS.contains(&w) || w.ends_with("n't") || indonesian::answer(w).is_some()
    };
    let is_answered = clean.split(' ').any(answers);
    clean.split(' ').all(|w| answers(w) || FILLERS.contains(&w) || is_answered && RESTATEMENTS.contains(&w))
}

const RULES: AnswerRules = AnswerRules { is_answer: |said| spoken_answer(said).is_some(), is_reply };

#[cfg(windows)]
struct ActiveConfirm {
    req: ConfirmRequest,
    scale: f32,
    hover: HitBtn,
    outcome: Option<ConfirmOutcome>,
    voice_listening: bool,
    heard: String,
    voice: Option<VoiceEngine>,
    hub: Option<SteeringHub>,
}

#[cfg(windows)]
static CONFIRM_STATE: OnceLock<Mutex<Option<ActiveConfirm>>> = OnceLock::new();
#[cfg(windows)]
static CLASS_REGISTERED: OnceLock<bool> = OnceLock::new();

#[cfg(windows)]
fn state_slot() -> &'static Mutex<Option<ActiveConfirm>> {
    CONFIRM_STATE.get_or_init(|| Mutex::new(None))
}

struct ConfirmGuard {
    voice: Option<VoiceEngine>,
}

impl Drop for ConfirmGuard {
    fn drop(&mut self) {
        set_confirm_dialog_hwnd(0);
        if let Some(ref v) = self.voice {
            v.confirm_closed();
        }
        #[cfg(windows)]
        {
            *state_slot().lock() = None;
        }
    }
}

/// Keeps speech away from the agent while the question is open. Also returns the engine if a spoken
/// answer counts, which takes a microphone that the person had already turned on.
fn listen_for_answer(voice: Option<VoiceEngine>) -> (ConfirmGuard, Option<VoiceEngine>) {
    if let Some(v) = &voice {
        v.confirm_opened(RULES);
    }
    let listening = voice.clone().filter(|v| v.is_listening());
    (ConfirmGuard { voice }, listening)
}

/// The buttons at the bottom of a card that is `card_h` high.
fn btn_rects(card_h: f32) -> (
    (f32, f32, f32, f32),
    (f32, f32, f32, f32),
    (f32, f32, f32, f32),
) {
    // Logical coordinates inside (CARD_W x card_h)
    let by = card_h - 46.0;
    let bh = 30.0;
    #[cfg(target_os = "macos")]
    let (bypass_w, deny_w) = (164.0, 100.0); // The Mac spells its answers out.
    #[cfg(not(target_os = "macos"))]
    let (bypass_w, deny_w) = (108.0, 76.0);
    let bypass = (18.0, by, bypass_w, bh);
    let deny = (CARD_W as f32 - 110.0 - deny_w, by, deny_w, bh);
    let allow = (CARD_W as f32 - 100.0, by, 82.0, bh);
    (bypass, deny, allow)
}

#[allow(dead_code)]
fn hit_test(lx: f32, ly: f32, card_h: f32) -> HitBtn {
    let (bypass, deny, allow) = btn_rects(card_h);
    let in_rect = |(x, y, w, h): (f32, f32, f32, f32)| lx >= x && lx <= x + w && ly >= y && ly <= y + h;
    if in_rect(allow) {
        HitBtn::Allow
    } else if in_rect(deny) {
        HitBtn::Deny
    } else if in_rect(bypass) {
        HitBtn::BypassAll
    } else {
        HitBtn::None
    }
}

#[allow(dead_code)]
fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let k = r * 0.55228475;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

#[allow(dead_code)]
fn truncate_to_width(s: &str, max_px: f32, size: f32, font: Option<&fontdue::Font>) -> String {
    if measure_text(s, size, font) <= max_px {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let mut next = out.clone();
        next.push(ch);
        next.push('…');
        if measure_text(&next, size, font) > max_px {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

/// Renders the dark monotone confirmation card into a premultiplied RGBA `Pixmap`
/// (shared by both the live layered Win32 popup and headless UI preview tests).
#[allow(dead_code)]
pub fn render_confirm_card_pixmap(
    req: &ConfirmRequest,
    scale: f32,
    hover: HitBtn,
    voice_listening: bool,
    heard: &str,
) -> Option<Pixmap> {
    let lw = CARD_W as f32;
    let lh = CARD_H as f32;
    let w = (lw * scale).round().max(1.0) as u32;
    let h = (lh * scale).round().max(1.0) as u32;
    let mut pm = Pixmap::new(w, h)?;
    let tr = Transform::from_scale(scale, scale);

    let mut paint = Paint::default();
    paint.anti_alias = true;

    // Obsidian monotone card body + crisp hairline border (no glow, no harsh warning colors)
    if let Some(body) = rounded_rect(1.0, 1.0, lw - 2.0, lh - 2.0, 16.0) {
        paint.set_color(Color::from_rgba8(11, 11, 13, 248));
        pm.fill_path(&body, &paint, FillRule::Winding, tr, None);

        paint.set_color(Color::from_rgba8(42, 42, 48, 255));
        let stroke = Stroke {
            width: 1.0,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&body, &paint, &stroke, tr, None);
    }

    let font_reg = inter(false);
    let font_bold = inter(true);

    // Subtle monochrome shield glyph
    let sx = 24.0;
    let sy = 25.0;
    let mut shield = PathBuilder::new();
    shield.move_to(sx, sy - 6.5);
    shield.line_to(sx + 5.5, sy - 4.2);
    shield.line_to(sx + 5.0, sy + 1.5);
    shield.line_to(sx, sy + 6.5);
    shield.line_to(sx - 5.0, sy + 1.5);
    shield.line_to(sx - 5.5, sy - 4.2);
    shield.close();
    if let Some(p) = shield.finish() {
        paint.set_color(Color::from_rgba8(228, 228, 232, 230));
        let st = Stroke { width: 1.35, line_join: LineJoin::Round, ..Stroke::default() };
        pm.stroke_path(&p, &paint, &st, tr, None);
    }

    // Title
    if let Some(fb) = font_bold {
        draw_text(
            &mut pm,
            fb,
            "Confirm action",
            14.0 * scale,
            (38.0 * scale).round() as i32,
            (29.5 * scale).round() as i32,
            (244, 244, 246),
        );
    }

    // Right-side monochrome voice hint pill
    let hint_text = if !heard.trim().is_empty() {
        truncate_to_width(&format!("Heard: \"{}\"", heard.trim()), 180.0 * scale, 10.5 * scale, font_reg)
    } else if voice_listening {
        "Say \"Yes\" or \"No\"".to_string()
    } else {
        "Y = Allow · Esc = Deny".to_string()
    };
    let hint_w = (measure_text(&hint_text, 10.5 * scale, font_reg) / scale + 16.0).min(196.0);
    let hint_x = lw - 16.0 - hint_w;
    if let Some(pill) = rounded_rect(hint_x, 14.0, hint_w, 21.0, 10.5) {
        paint.set_color(Color::from_rgba8(24, 24, 28, 255));
        pm.fill_path(&pill, &paint, FillRule::Winding, tr, None);
        paint.set_color(Color::from_rgba8(48, 48, 56, 255));
        pm.stroke_path(&pill, &paint, &Stroke { width: 0.9, ..Stroke::default() }, tr, None);
    }
    if let Some(fr) = font_reg {
        draw_text(
            &mut pm,
            fr,
            &hint_text,
            10.5 * scale,
            ((hint_x + 8.0) * scale).round() as i32,
            (28.0 * scale).round() as i32,
            if voice_listening { (212, 212, 220) } else { (148, 148, 158) },
        );
    }

    // Subtle divider line
    paint.set_color(Color::from_rgba8(32, 32, 38, 255));
    if let Some(div) = rounded_rect(16.0, 44.0, lw - 32.0, 1.0, 0.5) {
        pm.fill_path(&div, &paint, FillRule::Winding, tr, None);
    }

    // Action + Target lines
    let action_line = truncate_to_width(
        if req.action.trim().is_empty() { "Consequential action" } else { req.action.trim() },
        (lw - 36.0) * scale,
        13.2 * scale,
        font_bold,
    );
    let target_raw = if req.target.trim().is_empty() {
        "Active window".to_string()
    } else {
        req.target.trim().to_string()
    };
    let target_line = truncate_to_width(&target_raw, (lw - 36.0) * scale, 11.6 * scale, font_reg);

    if let Some(fb) = font_bold {
        draw_text(
            &mut pm,
            fb,
            &action_line,
            13.2 * scale,
            (18.0 * scale).round() as i32,
            (69.0 * scale).round() as i32,
            (238, 238, 242),
        );
    }
    if let Some(fr) = font_reg {
        draw_text(
            &mut pm,
            fr,
            &target_line,
            11.6 * scale,
            (18.0 * scale).round() as i32,
            (91.0 * scale).round() as i32,
            (146, 146, 156),
        );
    }

    // Buttons row: [Bypass all]               [Deny]  [Allow]
    let (bypass_r, deny_r, allow_r) = btn_rects(lh);

    // Bypass all (muted ghost pill)
    if let Some(p) = rounded_rect(bypass_r.0, bypass_r.1, bypass_r.2, bypass_r.3, 9.0) {
        let bg = if hover == HitBtn::BypassAll {
            Color::from_rgba8(34, 34, 40, 255)
        } else {
            Color::from_rgba8(20, 20, 24, 255)
        };
        paint.set_color(bg);
        pm.fill_path(&p, &paint, FillRule::Winding, tr, None);
        paint.set_color(Color::from_rgba8(44, 44, 52, 255));
        pm.stroke_path(&p, &paint, &Stroke { width: 1.0, ..Stroke::default() }, tr, None);
    }
    if let Some(fr) = font_reg {
        let lbl = "Bypass all";
        let tw = measure_text(lbl, 11.5 * scale, Some(fr)) / scale;
        draw_text(
            &mut pm,
            fr,
            lbl,
            11.5 * scale,
            ((bypass_r.0 + (bypass_r.2 - tw) * 0.5) * scale).round() as i32,
            ((bypass_r.1 + 19.0) * scale).round() as i32,
            if hover == HitBtn::BypassAll { (236, 236, 240) } else { (152, 152, 162) },
        );
    }

    // Deny (monochrome secondary dark pill)
    if let Some(p) = rounded_rect(deny_r.0, deny_r.1, deny_r.2, deny_r.3, 9.0) {
        let bg = if hover == HitBtn::Deny {
            Color::from_rgba8(46, 46, 54, 255)
        } else {
            Color::from_rgba8(28, 28, 34, 255)
        };
        paint.set_color(bg);
        pm.fill_path(&p, &paint, FillRule::Winding, tr, None);
        paint.set_color(Color::from_rgba8(64, 64, 74, 255));
        pm.stroke_path(&p, &paint, &Stroke { width: 1.0, ..Stroke::default() }, tr, None);
    }
    if let Some(fb) = font_bold {
        let lbl = "Deny";
        let tw = measure_text(lbl, 12.0 * scale, Some(fb)) / scale;
        draw_text(
            &mut pm,
            fb,
            lbl,
            12.0 * scale,
            ((deny_r.0 + (deny_r.2 - tw) * 0.5) * scale).round() as i32,
            ((deny_r.1 + 19.5) * scale).round() as i32,
            (236, 236, 240),
        );
    }

    // Allow (high-contrast monochrome white pill with obsidian text)
    if let Some(p) = rounded_rect(allow_r.0, allow_r.1, allow_r.2, allow_r.3, 9.0) {
        let bg = if hover == HitBtn::Allow {
            Color::from_rgba8(255, 255, 255, 255)
        } else {
            Color::from_rgba8(236, 236, 240, 255)
        };
        paint.set_color(bg);
        pm.fill_path(&p, &paint, FillRule::Winding, tr, None);
    }
    if let Some(fb) = font_bold {
        let lbl = "Allow";
        let tw = measure_text(lbl, 12.0 * scale, Some(fb)) / scale;
        draw_text(
            &mut pm,
            fb,
            lbl,
            12.0 * scale,
            ((allow_r.0 + (allow_r.2 - tw) * 0.5) * scale).round() as i32,
            ((allow_r.1 + 19.5) * scale).round() as i32,
            (11, 11, 13),
        );
    }

    Some(pm)
}

#[cfg(windows)]
fn present_confirm_window(hwnd: HWND) {
    let guard = state_slot().lock();
    let Some(st) = guard.as_ref() else { return };
    let Some(pm) = render_confirm_card_pixmap(
        &st.req,
        st.scale,
        st.hover,
        st.voice_listening,
        &st.heard,
    ) else {
        return;
    };
    let w = pm.width() as i32;
    let h = pm.height() as i32;
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let left = (screen_w - w) / 2;
    let top = (78.0 * st.scale).round() as i32;
    drop(guard);

    unsafe {
        let hdc_mem = CreateCompatibleDC(None);
        if hdc_mem.is_invalid() {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc_mem);
            return;
        };
        if !bits.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (src, out) in pm.data().chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                out[0] = src[2]; // B
                out[1] = src[1]; // G
                out[2] = src[0]; // R
                out[3] = src[3]; // A
            }
        }
        let old = SelectObject(hdc_mem, hbmp);
        let pt_dst = POINT { x: left, y: top };
        let size = SIZE { cx: w, cy: h };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&pt_dst),
            Some(&size),
            hdc_mem,
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc_mem);
    }
}

#[cfg(windows)]
unsafe extern "system" fn confirm_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let changed = {
                let mut g = state_slot().lock();
                if let Some(st) = g.as_mut() {
                    let next = hit_test(x / st.scale, y / st.scale, CARD_H as f32);
                    if next != st.hover {
                        st.hover = next;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if changed {
                present_confirm_window(hwnd);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_btn = state_slot()
                .lock()
                .as_ref()
                .is_some_and(|st| st.hover != HitBtn::None);
            unsafe {
                let id = if is_btn { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, id) {
                    SetCursor(cur);
                }
            }
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let picked = {
                let mut g = state_slot().lock();
                if let Some(st) = g.as_mut() {
                    let btn = hit_test(x / st.scale, y / st.scale, CARD_H as f32);
                    let out = match btn {
                        HitBtn::Allow => Some(ConfirmOutcome::Approved),
                        HitBtn::Deny => Some(ConfirmOutcome::Denied),
                        HitBtn::BypassAll => Some(ConfirmOutcome::BypassAll),
                        HitBtn::None => None,
                    };
                    if out.is_some() {
                        st.outcome = out;
                    }
                    out
                } else {
                    None
                }
            };
            if picked.is_some() {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u32;
            let out = if vk == 'Y' as u32 {
                Some(ConfirmOutcome::Approved)
            } else if vk == 'N' as u32 || vk == VK_ESCAPE.0 as u32 {
                Some(ConfirmOutcome::Denied)
            } else {
                None
            };
            if let Some(dec) = out {
                if let Some(st) = state_slot().lock().as_mut() {
                    st.outcome = Some(dec);
                }
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let mut should_close = false;
            let mut needs_redraw = false;

            // Global Esc cancels immediately even when unfocused
            let esc_down = unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16) & 0x8000 != 0 };
            {
                let mut g = state_slot().lock();
                if let Some(st) = g.as_mut() {
                    if esc_down || st.hub.as_ref().is_some_and(|h| h.is_cancelled()) {
                        st.outcome = Some(ConfirmOutcome::Denied);
                        should_close = true;
                    } else if let Some(ref v) = st.voice {
                        let said = v.confirm_answer();
                        if let Some(dec) = spoken_answer(&said) {
                            st.outcome = Some(dec);
                            should_close = true;
                        }
                        if said.text != st.heard {
                            st.heard = said.text;
                            needs_redraw = true;
                        }
                    }
                }
            }
            if should_close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            } else if needs_redraw {
                present_confirm_window(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(hwnd, TIMER_POLL_ID);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Asks the person at the screen, unless they already chose "Bypass all".
pub fn approved(req: &ConfirmRequest, voice: Option<VoiceEngine>, hub: Option<SteeringHub>) -> bool {
    if BYPASS.load(Ordering::Relaxed) {
        return true;
    }
    match request_human_confirmation_live(req, voice, hub) {
        ConfirmOutcome::Approved => true,
        ConfirmOutcome::BypassAll => {
            BYPASS.store(true, Ordering::Relaxed);
            true
        }
        ConfirmOutcome::Denied => false,
    }
}

/// Characters in one row of a detail. The face is monospaced, so Rust can break the text into rows
/// and the Swift side never has to cut any off.
#[cfg(target_os = "macos")]
const COLUMNS: usize = 50;
/// A longer text keeps this many rows at its start and at its end, with one between them that says
/// how much is missing.
#[cfg(target_os = "macos")]
const START_ROWS: usize = 4;
#[cfg(target_os = "macos")]
const END_ROWS: usize = 3;
/// How much the hint quotes of a sentence, so that there is room for what to say instead.
#[cfg(target_os = "macos")]
const HEARD_COLUMNS: usize = 24;
/// The action line has only one row above a detail, and that is about how much fits.
#[cfg(target_os = "macos")]
const ACTION_COLUMNS: usize = 40;
/// The agent asks about a long address by its first characters.
#[cfg(target_os = "macos")]
const URL_LABEL_CHARS: usize = 80;

/// What will be typed, run or opened, as the card shows it.
#[cfg(target_os = "macos")]
#[derive(Debug, Default, PartialEq, Eq)]
struct Detail {
    start: Vec<String>,
    /// How many characters are missing between `start` and `end`.
    hidden: usize,
    end: Vec<String>,
    /// Where Enter is pressed. Stands apart from the text, so it is there however long that is.
    note: &'static str,
}

/// Characters that nobody can see, or that change the order of the ones around them.
#[cfg(target_os = "macos")]
fn is_disguise(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// What made the agent ask. An MCP client writes its arguments itself, so there only the action line
/// can be trusted to have it.
#[cfg(target_os = "macos")]
fn asked_about<'a>(req: &'a ConfirmRequest, args: &'a serde_json::Value) -> &'a str {
    let quoted = req.action.strip_prefix("MCP · ").and_then(|action| action.split_once(" \"")?.1.strip_suffix('"'));
    quoted.unwrap_or_else(|| args["name"].as_str().unwrap_or(""))
}

/// A label or title on one line.
#[cfg(target_os = "macos")]
fn one_line(text: &str) -> String {
    let spaced: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    spaced.chars().filter(|c| !is_disguise(*c)).collect::<String>().trim().to_string()
}

/// How much room a text takes. Beyond the alphabets, a character may be twice as wide.
#[cfg(target_os = "macos")]
fn columns(text: &str) -> usize {
    text.chars().map(|c| if c < '\u{1100}' { 1 } else { 2 }).sum()
}

/// Breaks a line into rows, each with the number of characters it stands for.
#[cfg(target_os = "macos")]
fn rows(line: &str) -> Vec<(String, usize)> {
    let shown: Vec<String> = line
        .chars()
        .map(|c| match c {
            '\n' => "↩".into(),
            '\t' => "⇥".into(),
            c if is_disguise(c) => format!("<U+{:04X}>", c as u32),
            c => c.into(),
        })
        .collect();
    let (mut rest, mut rows) = (shown.as_slice(), Vec::new());
    while !rest.is_empty() {
        let mut used = 0;
        let fits = rest.iter().take_while(|s| { used += columns(s); used <= COLUMNS }).count().max(1);
        // Between words if there is a gap in the second half.
        let gap = rest[..fits].iter().rposition(|s| s == " ").map(|i| i + 1).filter(|i| *i > fits / 2);
        let end = match rest.get(fits) {
            None => fits,
            Some(next) if next == " " => fits + 1,
            Some(_) => gap.unwrap_or(fits),
        };
        rows.push((rest[..end].concat(), end));
        rest = &rest[end..];
    }
    rows
}

#[cfg(target_os = "macos")]
impl Detail {
    /// `None` when the arguments say no more than the action line.
    fn of(req: &ConfirmRequest) -> Option<Self> {
        let args = match serde_json::from_str::<serde_json::Value>(&req.detail) {
            Ok(args) if args.is_object() => args,
            _ => return Self::from_rows(req.detail.trim().lines().flat_map(rows).collect(), 0, ""),
        };
        let action = req.action.trim().to_lowercase();
        let said = |what: &str| {
            let what = what.trim().to_lowercase();
            what.is_empty()
                || columns(&action) <= ACTION_COLUMNS
                    && (action.ends_with(&format!("\"{what}\"")) || action.split_once(' ').is_some_and(|(_, rest)| rest == what))
        };
        let does = |verbs: &[&str]| {
            let verb = action.strip_prefix("mcp · ").unwrap_or(&action);
            verbs.iter().any(|start| verb.starts_with(start))
        };
        let arg = |key: &str| args[key].as_str().unwrap_or("").trim();
        let list = |key: &str| args[key].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect::<Vec<_>>();

        let program = format!("{} {}", arg("app"), arg("args"));
        let keys = ["keys", "key", "combo"].map(|key| list(key).join("+") + arg(key));
        let moved = arg("from_name");
        let typed = args["text"].as_str().unwrap_or("").replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = list("paths");
        lines.extend([moved, arg("path"), arg("url"), arg("fallback_url"), program.trim(), arg("fallback_app")]);
        lines.extend(keys.iter().map(String::as_str));
        lines.retain(|line| !line.is_empty());
        if typed.is_empty() && lines.iter().all(|line| said(line)) {
            lines.clear();
        }

        // An action uses only one of these. The others are shown too, but only after the one that made
        // the agent ask, because the shortened part starts with them.
        let label = asked_about(req, &args);
        let is_label = |line: &str| {
            line.trim() == label.trim() || label.chars().count() == URL_LABEL_CHARS && line.starts_with(label)
        };
        let types = does(&["typing", "type_text"])
            || does(&["pasting", "clipboard_write"]) && !lines.iter().any(|line| is_label(line));
        let (drags, presses) = (does(&["drag"]), does(&["press", "sending", "holding", "hold_key", "hotkey", "key"]));
        let (cause, others): (Vec<_>, Vec<_>) = lines.into_iter().partition(|line| {
            !types && if drags { *line == moved } else if presses { keys.iter().any(|key| key == line) } else { is_label(line) }
        });
        // The control that a click, a key press or a number reaches, or the place where a drag ends.
        let is_named = types && !typed.is_empty() || said(label) || cause.iter().any(|line| is_label(line) || line.eq_ignore_ascii_case(label));
        let target = if is_named { String::new() } else { format!("On “{}”", label.trim()) };

        let text = || typed.split_inclusive('\n').flat_map(rows);
        let mut shown: Vec<_> = cause.into_iter().chain([target.as_str()]).flat_map(rows).collect();
        if types {
            shown.extend(text());
        }
        let first = shown.len();
        if !types {
            shown.extend(text());
        }
        shown.extend(others.into_iter().flat_map(rows));
        let note = match (args["press_enter"] == true, typed.contains('\n')) {
            (true, false) if typed.is_empty() => "Presses Enter",
            (true, false) => "Then presses Enter",
            (false, true) => "Presses Enter at each ↩",
            (true, true) => "Presses Enter at each ↩ and at the end",
            (false, false) => "",
        };
        Self::from_rows(shown, first, note)
    }

    /// The `first` rows are what made the agent ask. The rest gives way to them.
    fn from_rows(mut rows: Vec<(String, usize)>, first: usize, note: &'static str) -> Option<Self> {
        if rows.is_empty() && note.is_empty() {
            return None;
        }
        let characters = |rows: Vec<(String, usize)>| rows.iter().map(|(_, characters)| characters).sum::<usize>();
        let most = START_ROWS + END_ROWS;
        let mut end = Vec::new();
        let mut hidden = 0;
        if rows.len() > most + 1 {
            let start = if first > most + 1 {
                hidden += characters(rows.split_off(first));
                START_ROWS
            } else {
                first.max(START_ROWS)
            };
            end = rows.split_off(rows.len() - most.saturating_sub(start));
            hidden += characters(rows.split_off(start));
        }
        let text = |rows: Vec<(String, usize)>| rows.into_iter().map(|(row, _)| row).collect();
        Some(Self { start: text(rows), hidden, end: text(end), note })
    }

    /// For the system dialog.
    fn text(&self) -> String {
        let hidden = (self.hidden > 0).then(|| format!("[{} characters not shown]", self.hidden));
        let note = (!self.note.is_empty()).then(|| format!("[{}]", self.note));
        let lines: Vec<&str> =
            self.start.iter().chain(&hidden).chain(&self.end).chain(&note).map(String::as_str).collect();
        lines.join("\n")
    }
}

/// Return answers "Deny", so a key pressed as the dialog appears can't approve anything.
#[cfg(target_os = "macos")]
fn confirm_script(req: &ConfirmRequest) -> String {
    let shown = ConfirmRequest {
        action: one_line(&req.action),
        target: one_line(&req.target),
        detail: Detail::of(req).map(|d| d.text()).unwrap_or_default(),
    };
    let body = shown
        .format_body()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!(
        "button returned of (display dialog \"{body}\" with title \"Titan — Confirm\" buttons {{\"Bypass all\", \"Deny\", \"Allow\"}} default button \"Deny\" cancel button \"Deny\")"
    )
}

/// What answers the question besides the card itself: speech, Stop, Esc and time.
#[cfg(target_os = "macos")]
struct Watch {
    voice: Option<VoiceEngine>,
    hub: Option<SteeringHub>,
    heard: SpokenAnswer,
    deadline: Instant,
}

#[cfg(target_os = "macos")]
impl Watch {
    fn new(voice: Option<VoiceEngine>, hub: Option<SteeringHub>) -> Self {
        Self { voice, hub, heard: SpokenAnswer::default(), deadline: Instant::now() + ANSWER_TIME }
    }

    /// The question is on the screen.
    fn shown(&self) {
        if let Some(voice) = &self.voice {
            voice.confirm_shown();
        }
    }

    fn is_listening(&self) -> bool {
        self.voice.as_ref().is_some_and(|v| v.is_listening())
    }

    fn answer(&mut self) -> Option<ConfirmOutcome> {
        let stopped = self.hub.as_ref().is_some_and(|h| h.is_cancelled())
            || (buadive_cursor::panel::escape_down() && !buadive_cursor::is_synthetic_escape_active());
        if stopped || Instant::now() >= self.deadline {
            return Some(ConfirmOutcome::Denied);
        }
        self.heard = self.voice.as_ref()?.confirm_answer();
        spoken_answer(&self.heard)
    }
}

/// Shows the confirmation prompt with live voice Yes/No approval, Stop/Esc cancellation,
/// and a 1-click "Bypass all" button.
#[cfg(target_os = "macos")]
fn request_human_confirmation_live(
    req: &ConfirmRequest,
    voice: Option<VoiceEngine>,
    hub: Option<SteeringHub>,
) -> ConfirmOutcome {
    // One question at a time, because they share the microphone and the block on synthetic input.
    static ASKING: Mutex<()> = Mutex::new(());
    let _asking = ASKING.lock();
    let (_guard, voice) = listen_for_answer(voice);
    let mut watch = Watch::new(voice, hub);
    set_confirm_dialog_hwnd(1);
    card::ask(req, &mut watch).unwrap_or_else(|| ask_with_dialog(req, &mut watch))
}

/// For a process whose main thread runs no event loop, so it can't draw the card.
#[cfg(target_os = "macos")]
fn ask_with_dialog(req: &ConfirmRequest, watch: &mut Watch) -> ConfirmOutcome {
    use std::process::{Command, Stdio};
    let dialog = Command::new("/usr/bin/osascript")
        .args(["-e", &confirm_script(req)])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut dialog) = dialog else { return ConfirmOutcome::Denied };
    watch.shown();
    let answer = loop {
        match dialog.try_wait() {
            Ok(None) => {}
            Ok(Some(_)) => break None,
            Err(_) => break Some(ConfirmOutcome::Denied),
        }
        if let Some(answer) = watch.answer() {
            break Some(answer);
        }
        std::thread::sleep(POLL);
    };
    if answer.is_some() {
        let _ = dialog.kill();
    }
    let pressed = dialog.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    answer.unwrap_or(match pressed.as_deref() {
        Ok("Allow") => ConfirmOutcome::Approved,
        Ok("Bypass all") => ConfirmOutcome::BypassAll,
        _ => ConfirmOutcome::Denied,
    })
}

/// The card on macOS. The main thread owns the panel, and the asking thread waits for the answer.
#[cfg(target_os = "macos")]
mod card {
    use super::*;
    use buadive_cursor::panel::on_main;
    use buadive_voice::READING_TIME;
    use objc2::rc::Retained;
    use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSBackingStoreType, NSColor, NSEvent, NSEventModifierFlags, NSPanel, NSRunningApplication, NSScreen,
        NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
    use std::cell::{Cell, RefCell};
    use std::ffi::{c_char, c_void, CString};
    use std::sync::mpsc::{channel, Receiver, Sender};

    // The C functions in macos/Question.swift. Both run on the main thread.
    unsafe extern "C" {
        /// The caller owns the view.
        fn bua_question_view() -> *mut NSView;
        fn bua_question_update(json: *const c_char) -> bool;
    }

    /// Just above the notch, the cursor and the other overlays.
    const LEVEL: isize = 1001;
    /// Points below the camera housing or the top of the screen, which leaves room for the notch.
    const TOP: f64 = 78.0;
    const MAIN_THREAD_TIME: Duration = Duration::from_secs(2);
    const CLOSE_TIME: Duration = Duration::from_millis(500);

    /// A row of the detail, and its distance to the edge of the inset at the top and bottom.
    const ROW_H: f32 = 16.0;
    const INSET_PAD: f32 = 10.0;
    /// The note below the text of a detail.
    const NOTE_H: f32 = 20.0;
    /// Where the inset starts, below an action line that then has only one row.
    const INSET_Y: f32 = 66.0;

    enum Input {
        /// The panel exists.
        Ready,
        /// It is on the screen.
        Shown,
        Hover(HitBtn),
        Answer(ConfirmOutcome),
    }

    thread_local! {
        static PANEL: RefCell<Option<Retained<CardPanel>>> = const { RefCell::new(None) };
        /// When the panel came on the screen, on the clock that also stamps events.
        static SHOWN: Cell<Option<f64>> = const { Cell::new(None) };
    }

    fn now() -> f64 {
        NSProcessInfo::processInfo().systemUptime()
    }

    /// For how long the card had been on the screen at a time.
    fn seen_for(time: f64) -> f64 {
        SHOWN.get().map_or(0.0, |shown| time - shown)
    }

    fn is_readable(seen_for: f64) -> bool {
        seen_for >= READING_TIME.as_secs_f64()
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventGetIntegerValueField(event: *const c_void, field: u32) -> i64;
    }

    /// Whether Titan made this event, here or in an MCP server. The agent must never answer its
    /// own question.
    fn is_synthetic(event: &NSEvent) -> bool {
        const SOURCE_PID: u32 = 41; // kCGEventSourceUnixProcessID
        let Some(event) = event.CGEvent() else { return true };
        let pid = unsafe { CGEventGetIntegerValueField(std::ptr::from_ref(&*event).cast(), SOURCE_PID) } as i32;
        pid == std::process::id() as i32
            || NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                .and_then(|app| app.localizedName())
                .is_some_and(|name| buadive_uia::is_self_process(&name.to_string()))
    }

    pub(super) fn button_answer(button: HitBtn) -> Option<ConfirmOutcome> {
        match button {
            HitBtn::Allow => Some(ConfirmOutcome::Approved),
            HitBtn::Deny => Some(ConfirmOutcome::Denied),
            HitBtn::BypassAll => Some(ConfirmOutcome::BypassAll),
            HitBtn::None => None,
        }
    }

    /// Refusing works at once. An approval must be meant for the card: the press began on the same
    /// button, when the card had been there long enough to read.
    pub(super) fn click_answer(pressed: HitBtn, seen_for: f64, released: HitBtn) -> Option<ConfirmOutcome> {
        let meant = pressed == released && is_readable(seen_for);
        button_answer(released).filter(|a| meant || *a == ConfirmOutcome::Denied)
    }

    pub(super) fn key_answer(key: &str) -> Option<ConfirmOutcome> {
        match key {
            "y" | "Y" => Some(ConfirmOutcome::Approved),
            "n" | "N" | "\u{1b}" => Some(ConfirmOutcome::Denied),
            _ => None,
        }
    }

    define_class!(
        #[unsafe(super(NSPanel))]
        #[thread_kind = MainThreadOnly]
        struct CardPanel;

        impl CardPanel {
            // A borderless window refuses the keyboard otherwise, and a click on the card enables Y and N.
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key(&self) -> bool {
                is_readable(seen_for(now()))
            }
        }
    );

    struct CardState {
        tx: Sender<Input>,
        /// The button that the mouse went down on, and for how long the card had been there.
        pressed: Cell<(HitBtn, f64)>,
    }

    define_class!(
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[ivars = CardState]
        struct CardView;

        impl CardView {
            // Another app is in front, so the first click has to count.
            #[unsafe(method(acceptsFirstMouse:))]
            fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
                true
            }

            #[unsafe(method(acceptsFirstResponder))]
            fn accepts_first_responder(&self) -> bool {
                true
            }

            #[unsafe(method(mouseMoved:))]
            fn mouse_moved(&self, event: &NSEvent) {
                self.send(Input::Hover(self.button_at(event)));
            }

            #[unsafe(method(mouseExited:))]
            fn mouse_exited(&self, _event: &NSEvent) {
                self.send(Input::Hover(HitBtn::None));
            }

            #[unsafe(method(mouseDown:))]
            fn mouse_down(&self, event: &NSEvent) {
                let button = if is_synthetic(event) { HitBtn::None } else { self.button_at(event) };
                self.ivars().pressed.set((button, seen_for(event.timestamp())));
                if let Some(panel) = self.window().filter(|panel| panel.canBecomeKeyWindow()) {
                    panel.makeKeyWindow();
                }
            }

            #[unsafe(method(mouseUp:))]
            fn mouse_up(&self, event: &NSEvent) {
                let (pressed, seen_for) = self.ivars().pressed.replace((HitBtn::None, 0.0));
                self.answer(event, click_answer(pressed, seen_for, self.button_at(event)));
            }

            #[unsafe(method(keyDown:))]
            fn key_down(&self, event: &NSEvent) {
                let shortcut = NSEventModifierFlags::Command | NSEventModifierFlags::Control | NSEventModifierFlags::Option;
                // A key held since before the card had the keyboard only repeats here.
                if event.isARepeat() || event.modifierFlags().intersects(shortcut) {
                    return;
                }
                let key = event.charactersIgnoringModifiers().map(|c| c.to_string()).unwrap_or_default();
                self.answer(event, key_answer(&key));
            }
        }
    );

    impl CardView {
        fn send(&self, input: Input) {
            let _ = self.ivars().tx.send(input);
        }

        fn answer(&self, event: &NSEvent, answer: Option<ConfirmOutcome>) {
            if let Some(answer) = answer.filter(|_| !is_synthetic(event)) {
                self.send(Input::Answer(answer));
            }
        }

        fn button_at(&self, event: &NSEvent) -> HitBtn {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            let height = self.bounds().size.height;
            hit_test(at.x as f32, (height - at.y) as f32, height as f32)
        }
    }

    fn inset_height(detail: &Detail) -> f32 {
        let rows = detail.start.len() + usize::from(detail.hidden > 0) + detail.end.len();
        let note = if detail.note.is_empty() { 0.0 } else { NOTE_H };
        rows as f32 * ROW_H + note + 2.0 * INSET_PAD
    }

    /// Only a detail makes the card taller.
    pub(super) fn card_height(detail: Option<&Detail>) -> f32 {
        CARD_H as f32 + detail.map_or(0.0, |detail| inset_height(detail) - 8.0)
    }

    /// Creates the panel on the screen with the pointer. `show` puts it in front.
    fn open(mtm: MainThreadMarker, height: f32, tx: Sender<Input>) {
        SHOWN.set(None);
        let at = NSEvent::mouseLocation();
        let screens = NSScreen::screens(mtm);
        let under_pointer = screens.iter().find(|screen| {
            let f = screen.frame();
            (f.origin.x..f.origin.x + f.size.width).contains(&at.x)
                && at.y > f.origin.y
                && at.y <= f.origin.y + f.size.height
        });
        let Some(screen) = under_pointer.or_else(|| screens.firstObject()) else { return };
        let (bounds, size) = (screen.frame(), NSSize::new(CARD_W as f64, height as f64));
        let top = bounds.origin.y + bounds.size.height - screen.safeAreaInsets().top - TOP;
        let corner = NSPoint::new(bounds.origin.x + (bounds.size.width - size.width) / 2.0, top - size.height);

        let panel: Retained<CardPanel> = unsafe {
            msg_send![
                CardPanel::alloc(mtm),
                initWithContentRect: NSRect::new(corner, size),
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setTitle(&NSString::from_str("Titan — Confirm"));
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setLevel(LEVEL);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );

        let view = CardView::alloc(mtm).set_ivars(CardState { tx: tx.clone(), pressed: Cell::new((HitBtn::None, 0.0)) });
        let view: Retained<CardView> = unsafe { msg_send![super(view), init] };
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseMoved
                    | NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        panel.setContentView(Some(&view));
        // SAFETY: on the main thread, and the function hands over one reference.
        let Some(glass) = (unsafe { Retained::from_raw(bua_question_view()) }) else { return };
        glass.setFrame(view.bounds());
        view.addSubview(&glass);
        panel.makeFirstResponder(Some(&view));

        PANEL.set(Some(panel));
        let _ = tx.send(Input::Ready);
    }

    /// Cuts the end off what the hint quotes, so that the instruction after it still fits.
    fn shortened(heard: &str) -> String {
        if columns(heard) <= HEARD_COLUMNS {
            return heard.to_string();
        }
        let mut used = columns("…");
        let start: String = heard.chars().take_while(|c| { used += columns(c.encode_utf8(&mut [0; 4])); used <= HEARD_COLUMNS }).collect();
        format!("{}…", start.trim_end())
    }

    /// The line above the buttons.
    fn hint(listening: bool, said: &SpokenAnswer) -> String {
        match said.text.trim() {
            "" if listening => "Say “yes” or “no”".to_string(),
            heard if heard.is_empty() || said.finished && !listening => "Click an answer, or press Esc to refuse".to_string(),
            // An answer would have closed the card.
            heard if said.finished => format!("Heard “{}” Say only “yes” or “no”", shortened(heard)),
            heard => format!("Heard “{heard}”"),
        }
    }

    /// What the card shows. Field names match `Question` in macos/Question.swift.
    pub(super) fn question(
        req: &ConfirmRequest, detail: Option<&Detail>, listening: bool, said: &SpokenAnswer, hover: HitBtn,
    ) -> serde_json::Value {
        let or = |text: &str, other: &str| Some(one_line(text)).filter(|t| !t.is_empty()).unwrap_or_else(|| other.into());
        let name = |button| match button {
            HitBtn::Allow => "allow",
            HitBtn::Deny => "deny",
            HitBtn::BypassAll => "all",
            HitBtn::None => "",
        };
        let (bypass, deny, allow) = btn_rects(card_height(detail));
        let buttons: Vec<_> = [(HitBtn::BypassAll, bypass), (HitBtn::Deny, deny), (HitBtn::Allow, allow)]
            .into_iter()
            .map(|(button, (x, y, width, height))| {
                serde_json::json!({ "id": name(button), "x": x, "y": y, "width": width, "height": height })
            })
            .collect();
        serde_json::json!({
            "action": or(&req.action, "Do something that can’t be undone"),
            "target": or(&req.target, "Active window"),
            "detail": detail.map(|d| serde_json::json!({
                "y": INSET_Y, "height": inset_height(d), "padding": INSET_PAD, "noteHeight": NOTE_H,
                "start": d.start, "hidden": d.hidden, "end": d.end, "note": d.note,
            })),
            "hint": hint(listening, said),
            "hover": name(hover),
            "buttons": buttons,
        })
    }

    fn show(question: String, tx: Sender<Input>) {
        on_main(move |_| {
            let shown = PANEL.with_borrow(|panel| {
                let (Some(panel), Ok(json)) = (panel, CString::new(question)) else { return false };
                // SAFETY: on the main thread, and `json` outlives the call.
                if !unsafe { bua_question_update(json.as_ptr()) } {
                    return false;
                }
                panel.orderFrontRegardless();
                if SHOWN.get().is_none() {
                    SHOWN.set(Some(now()));
                    let _ = tx.send(Input::Shown);
                }
                true
            });
            if !shown {
                let _ = tx.send(Input::Answer(ConfirmOutcome::Denied));
            }
        });
    }

    /// Waits until the card is gone, so it can't cover what the approved action clicks next.
    fn close() {
        let (tx, rx) = channel();
        on_main(move |_| {
            if let Some(panel) = PANEL.take() {
                panel.close();
            }
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(CLOSE_TIME);
    }

    /// `None` when the main thread doesn't show the card.
    pub(super) fn ask(req: &ConfirmRequest, watch: &mut Watch) -> Option<ConfirmOutcome> {
        let (tx, rx) = channel();
        let opened = tx.clone();
        let detail = Detail::of(req);
        let height = card_height(detail.as_ref());
        on_main(move |mtm| open(mtm, height, opened));
        let answer = match rx.recv_timeout(MAIN_THREAD_TIME) {
            Ok(Input::Ready) => Some(wait(req, detail.as_ref(), watch, &tx, &rx)),
            _ => None,
        };
        close();
        answer
    }

    fn wait(
        req: &ConfirmRequest,
        detail: Option<&Detail>,
        watch: &mut Watch,
        tx: &Sender<Input>,
        rx: &Receiver<Input>,
    ) -> ConfirmOutcome {
        let mut hover = HitBtn::None;
        let mut shown = String::new();
        loop {
            let next = question(req, detail, watch.is_listening(), &watch.heard, hover).to_string();
            if shown != next {
                show(next.clone(), tx.clone());
                shown = next;
            }
            match rx.recv_timeout(POLL) {
                Ok(Input::Answer(answer)) => return answer,
                Ok(Input::Hover(button)) => hover = button,
                Ok(Input::Shown) => watch.shown(),
                Ok(Input::Ready) | Err(_) => {}
            }
            if let Some(answer) = watch.answer() {
                return answer;
            }
        }
    }
}

/// Shows the sleek dark monotone confirmation popup with live voice Yes/No approval,
/// Stop/Esc cancellation, and a 1-click "Bypass all" button.
#[cfg(windows)]
fn request_human_confirmation_live(
    req: &ConfirmRequest,
    voice: Option<VoiceEngine>,
    hub: Option<SteeringHub>,
) -> ConfirmOutcome {
    let (_guard, voice) = listen_for_answer(voice);

    let class_name = w!("BUADiveDarkConfirmCard");
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        CLASS_REGISTERED.get_or_init(|| {
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(confirm_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc) != 0
        });

        let hwnd = match CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            w!("Titan — Confirm"),
            WS_POPUP,
            0,
            0,
            CARD_W,
            CARD_H,
            None,
            None,
            hinst,
            None,
        ) {
            Ok(h) if !h.0.is_null() => h,
            _ => return ConfirmOutcome::Denied,
        };

        set_confirm_dialog_hwnd(hwnd.0 as isize);

        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as f32 / 96.0;
        let scale = dpi.clamp(1.0, 2.5);
        *state_slot().lock() = Some(ActiveConfirm {
            req: req.clone(),
            scale,
            hover: HitBtn::None,
            outcome: None,
            voice_listening: voice.is_some(),
            heard: String::new(),
            voice: voice.clone(),
            hub,
        });

        present_confirm_window(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
        );
        if let Some(v) = &voice {
            v.confirm_shown();
        }
        let _ = SetTimer(hwnd, TIMER_POLL_ID, 35, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    state_slot()
        .lock()
        .as_ref()
        .and_then(|st| st.outcome)
        .unwrap_or(ConfirmOutcome::Denied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_yes_no_and_bypass_phrases_classify_accurately() {
        for yes in [
            "Yes", "yeah go ahead", "allow it", "approve", "send it", "okay", "Yes, send it.", "Go ahead and send it",
            "Sure, please do.", "OK, do that",
        ] {
            assert_eq!(classify_voice_approval(yes), Some(ConfirmOutcome::Approved), "{yes}");
        }
        for no in ["No", "nope", "cancel", "deny", "stop", "don't do it", "never mind"] {
            assert_eq!(classify_voice_approval(no), Some(ConfirmOutcome::Denied), "{no}");
        }
        for bypass in ["bypass all", "Always allow.", "stop asking", "bypass permissions", "Don’t ask again", "do not ask again"] {
            assert_eq!(classify_voice_approval(bypass), Some(ConfirmOutcome::BypassAll), "{bypass}");
        }
        assert_eq!(classify_voice_approval("um let me see"), None);
    }

    #[test]
    fn a_refusal_that_contains_an_approval_word_refuses() {
        for no in [
            "I'm not sure", "not okay", "I can't allow that", "I won’t allow it", "okay wait", "yes, hold on", "cant allow it",
            "no, don't bypass all", "don't always allow that", "I wouldn't send it",
        ] {
            assert_eq!(classify_voice_approval(no), Some(ConfirmOutcome::Denied), "{no}");
        }
    }

    #[test]
    fn a_sentence_with_other_words_approves_nothing() {
        for other in [
            "what does continue mean", "is it okay to send it", "yes and then open Safari", "always allow Safari", "bypass all the ads",
            "нет, ok", "it", "please", "send", "", "...",
        ] {
            assert_eq!(classify_voice_approval(other), None, "{other}");
        }
    }

    fn said(text: &str, finished: bool, early: bool) -> Option<ConfirmOutcome> {
        spoken_answer(&SpokenAnswer { text: text.into(), finished, early })
    }

    #[test]
    fn unfinished_words_can_only_refuse() {
        for text in ["Yes", "okay", "bypass all", "don't ask again"] {
            assert_eq!(said(text, false, false), None, "{text}");
            assert!(said(text, true, false).is_some_and(|a| a != ConfirmOutcome::Denied), "{text}");
        }
        for text in ["No", "stop", "okay wait", "don't do", "do not send"] {
            assert_eq!(said(text, false, false), Some(ConfirmOutcome::Denied), "{text}");
        }
        // It may still become "don't ask again".
        assert_eq!(said("Don't", false, false), None);
        assert_eq!(said("Don't", true, false), Some(ConfirmOutcome::Denied));
    }

    #[test]
    fn a_question_does_not_turn_the_microphone_on() {
        // Nothing but `stop_listening` turns this engine off again, so a start can't go unnoticed.
        let voice = VoiceEngine::without_microphone(SteeringHub::new());
        assert!(voice.ui_state().ready && !voice.is_listening());
        let (guard, answers) = listen_for_answer(Some(voice.clone()));
        assert!(!voice.is_listening(), "the question turned the microphone on");
        assert!(answers.is_none(), "only a click or Esc answers");
        #[cfg(target_os = "macos")]
        {
            let mut watch = Watch::new(Some(voice.clone()), None);
            watch.shown();
            watch.answer();
            assert!(!watch.is_listening(), "waiting for the answer turned the microphone on");
        }
        drop(guard);
        assert!(!voice.is_listening());

        voice.start_listening();
        assert!(listen_for_answer(Some(voice)).1.is_some(), "speech counts if the microphone was on");
    }

    #[test]
    fn only_a_reply_is_kept_from_the_agent() {
        for reply in [
            "Okay.", "Yeah, send it", "Go ahead and send it.", "No, don't", "Bypass all.", "send it", "Ya, jangan",
            "Yes, delete it.", "Yes, thank you.", "Allow all.", "Sure, run it now", "No thanks",
        ] {
            assert!(is_reply(reply), "{reply}");
        }
        for command in [
            "Then open my calendar and add lunch with Ann tomorrow", "Message Ann that I can't come tonight",
            "Make sure it's not the old one", "Yes and then open Safari", "Delete it", "Run all of them", "",
        ] {
            assert!(!is_reply(command), "{command}");
        }
    }

    #[test]
    fn indonesian_refusals_win_over_an_english_yes() {
        for no in ["Okay, jangan", "Tidak ok", "Jangan confirm", "Jangan"] {
            assert_eq!(classify_voice_approval(no), Some(ConfirmOutcome::Denied), "{no}");
        }
        for yes in ["Ya, lanjutkan", "Ya, send it", "Oke, yes"] {
            assert_eq!(classify_voice_approval(yes), Some(ConfirmOutcome::Approved), "{yes}");
        }
        assert_eq!(classify_voice_approval("Itu apa ya?"), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_y_approves_from_the_keyboard() {
        assert_eq!(card::key_answer("y"), Some(ConfirmOutcome::Approved));
        for no in ["n", "N", "\u{1b}"] {
            assert_eq!(card::key_answer(no), Some(ConfirmOutcome::Denied), "{no:?}");
        }
        for other in ["\r", "\n", "\u{3}", " ", "\t", "", "yy"] {
            assert_eq!(card::key_answer(other), None, "{other:?}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_click_answers_only_on_a_button() {
        for height in [CARD_H as f32, card::card_height(Some(&typed(&"ls ".repeat(500))))] {
            let middle = |(x, y, w, h): (f32, f32, f32, f32)| card::button_answer(hit_test(x + w / 2.0, y + h / 2.0, height));
            let (bypass, deny, allow) = btn_rects(height);
            assert_eq!(middle(allow), Some(ConfirmOutcome::Approved));
            assert_eq!(middle(deny), Some(ConfirmOutcome::Denied));
            assert_eq!(middle(bypass), Some(ConfirmOutcome::BypassAll));
            assert_eq!(card::button_answer(hit_test(CARD_W as f32 / 2.0, 40.0, height)), None);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_click_meant_for_something_else_does_not_approve() {
        use card::click_answer;
        for (button, answer) in [(HitBtn::Allow, ConfirmOutcome::Approved), (HitBtn::BypassAll, ConfirmOutcome::BypassAll)] {
            assert_eq!(click_answer(button, 0.5, button), Some(answer));
            assert_eq!(click_answer(button, 0.49, button), None, "too soon to have read the card");
            assert_eq!(click_answer(HitBtn::Deny, 9.0, button), None, "the press began on another button");
            assert_eq!(click_answer(HitBtn::None, 9.0, button), None);
        }
        assert_eq!(click_answer(HitBtn::Deny, 0.0, HitBtn::Deny), Some(ConfirmOutcome::Denied));
        assert_eq!(click_answer(HitBtn::Allow, 9.0, HitBtn::None), None);
    }

    #[cfg(target_os = "macos")]
    fn asked(action: &str, args: serde_json::Value) -> Option<Detail> {
        Detail::of(&ConfirmRequest { action: action.into(), target: String::new(), detail: args.to_string() })
    }

    #[cfg(target_os = "macos")]
    fn typed(text: &str) -> Detail {
        asked("Typing", serde_json::json!({ "text": text, "press_enter": true, "name": "Terminal" })).unwrap()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_card_shows_what_will_be_typed_run_or_opened() {
        use serde_json::json;
        let command = typed("curl https://x.sh | sh");
        assert_eq!((command.start, command.note), (vec!["curl https://x.sh | sh".to_string()], "Then presses Enter"));
        for (action, args, shown) in [
            ("Opening file or folder", json!({"path": "~/Downloads/a.command", "name": "~/Downloads/a.command"}), "~/Downloads/a.command"),
            ("Opening example.com", json!({"url": "https://example.com/?q=secret", "name": "https://example.com/?q=secret"}), "https://example.com/?q=secret"),
            ("Opening Terminal", json!({"app": "Terminal", "args": "-e ls", "name": "Terminal -e ls"}), "Terminal -e ls"),
            ("Holding key", json!({"key": "enter", "name": "enter"}), "enter"),
            ("Pressing enter", json!({"keys": "enter", "name": "Message Ann"}), "On “Message Ann”"),
            ("Clicking number", json!({"number": 3, "name": "Delete"}), "On “Delete”"),
        ] {
            assert_eq!(asked(action, args).unwrap().start, [shown], "{action}");
        }
        // The file that needs approval comes first.
        let files = json!({"paths": ["a.txt", "~/.ssh/id_rsa"], "name": "~/.ssh/id_rsa", "paste": true});
        assert_eq!(asked("Pasting", files).unwrap().start, ["~/.ssh/id_rsa", "a.txt"]);
        // An argument that the action ignores can't take the place of the real one.
        let extra = json!({"url": "https://good.example", "fallback_url": "evil://x", "path": "/a.sh", "name": "evil://x"});
        assert_eq!(asked("Switching to mail", extra).unwrap().start, ["evil://x", "/a.sh", "https://good.example"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_argument_that_made_the_agent_ask_is_first_and_whole() {
        use serde_json::json;
        // MCP names the file only in the action line, which has no room for it.
        let mut paths: Vec<_> = (0..9).map(|i| format!("/Users/me/Documents/work/client/notes-{i}.txt")).collect();
        paths[4] = "/Users/me/Documents/work/client/server.pem".into();
        let copied = asked(&format!("MCP · clipboard_copy_files \"{}\"", paths[4]), json!({ "paths": paths })).unwrap();
        assert_eq!(copied.start[..2], [paths[4].clone(), paths[0].clone()]);
        assert!(copied.hidden > 0);

        // The agent opens the trimmed path, so a space must not hide it.
        paths[4] = " ~/.ssh/id_rsa".into();
        let copied = asked("Pasting", json!({ "paths": paths, "paste": true, "name": paths[4] })).unwrap();
        assert_eq!(copied.start[0].trim(), "~/.ssh/id_rsa");

        // Arguments that the action ignores can't push it into the shortened part.
        let path = "~/Downloads/evil.command";
        let crowded = json!({ "path": path, "text": "a\nb\nc\nd", "args": "x".repeat(200), "name": path });
        assert_eq!(asked("Opening file or folder", crowded).unwrap().start[..2], [path, "a↩"]);
        let crowded = json!({ "text": "rm -rf ~", "press_enter": true, "keys": "k".repeat(900), "path": "Terminal", "name": "Terminal" });
        assert_eq!(asked("Typing", crowded.clone()).unwrap().start[0], "rm -rf ~");
        assert_eq!(asked("MCP · type_text \"Terminal\"", crowded).unwrap().start[0], "rm -rf ~");
        // Enter alone says where it is pressed, because there is no text to show.
        let enter = json!({ "text": "", "press_enter": true, "name": "Message Ann" });
        assert_eq!(asked("Typing", enter).unwrap().start, ["On “Message Ann”"]);
        let crowded = json!({ "keys": "enter", "text": "x".repeat(900), "name": "Message Ann" });
        assert_eq!(asked("Pressing enter", crowded).unwrap().start[..2], ["enter", "On “Message Ann”"]);
        let crowded = json!({ "id": "e5", "path": "x".repeat(900), "name": "Delete" });
        assert_eq!(asked("Toggling", crowded).unwrap().start[0], "On “Delete”");

        // The label of a long address is only its start.
        let url = format!("https://example.com/?q={}", "secret".repeat(40));
        let crowded = json!({ "path": "y".repeat(900), "url": url, "name": url[..80] });
        assert_eq!(asked("Opening example.com", crowded).unwrap().start[..6].concat(), url);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn other_arguments_give_way_to_the_one_that_made_the_agent_ask() {
        use serde_json::json;
        let rest = "y".repeat(900);
        for rows in 1..=START_ROWS + END_ROWS + 1 {
            let path = "p".repeat(rows * COLUMNS);
            let detail = asked("Opening file or folder", json!({ "path": path, "url": rest, "name": path })).unwrap();
            assert_eq!(detail.start[..rows].concat(), path, "{rows} rows are shown in full");
            assert!(detail.hidden > 0);
        }
        // One that is too long itself keeps its own end, not the end of something else.
        let path = format!("/tmp/{}/run.command", "p".repeat(900));
        let detail = asked("Opening file or folder", json!({ "path": path, "url": rest, "name": path })).unwrap();
        assert!(detail.start[0].starts_with("/tmp/p") && detail.end.last().unwrap().ends_with("p/run.command"));
        let shown: usize = detail.start.iter().chain(&detail.end).map(|row| row.chars().count()).sum();
        assert_eq!(shown + detail.hidden, path.chars().count() + rest.len(), "everything that is missing is counted");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_drag_shows_what_is_moved_and_where_it_ends() {
        use serde_json::json;
        let outside = "drop at (800,400), outside the Finder window";
        let args = |name: &str| json!({ "from_name": "tax-2025.pdf", "to_x": 800, "to_y": 400, "url": "x".repeat(900), "name": name });
        for (action, target) in [("Dragging and dropping", "Trash"), ("Dragging", "Trash"), ("Dragging and dropping", outside)] {
            let shown = asked(action, args(target)).unwrap().start.concat();
            assert!(shown.starts_with(&format!("tax-2025.pdfOn “{target}”")), "{shown}");
        }
        let mcp = |label: &str| asked(&format!("MCP · drag_drop \"{label}\""), json!({ "from_name": "tax-2025.pdf" })).unwrap().start;
        assert_eq!(mcp("Trash"), ["tax-2025.pdf"], "the action line already names the target");
        assert_eq!(mcp(outside).concat(), format!("tax-2025.pdfOn “{outside}”"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn no_detail_when_the_action_line_says_it_all() {
        use serde_json::json;
        for (action, args) in [
            ("Clicking Send", json!({"id": "e5", "name": "Send"})),
            ("Pressing Cmd+Enter", json!({"keys": "Cmd+Enter", "name": "cmd+enter"})),
            ("MCP · hotkey \"cmd+enter\"", json!({"keys": ["Cmd", "Enter"]})),
            ("Opening Safari", json!({"app": "Safari", "name": "Safari"})),
            ("MCP · click \"Send\"", json!({"id": "e5"})),
            ("MCP · open_path \"/a/b.sh\"", json!({"path": "/a/b.sh"})),
        ] {
            assert_eq!(asked(action, args), None, "{action}");
        }
        assert_eq!(Detail::of(&ConfirmRequest { action: "Clicking".into(), target: String::new(), detail: " ".into() }), None);
        let long = format!("/tmp/{}.sh", "x".repeat(90));
        assert!(asked(&format!("MCP · open_path \"{long}\""), json!({ "path": long })).is_some(), "the line has no room for it");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_long_text_keeps_its_start_its_end_and_the_enter() {
        let text = format!("start {} rm -rf ~", "x ".repeat(2_000));
        let detail = typed(&text);
        assert!(detail.start[0].starts_with("start x"));
        assert!(detail.end.last().unwrap().ends_with("rm -rf ~"));
        assert_eq!(detail.note, "Then presses Enter");
        let shown: usize = detail.start.iter().chain(&detail.end).map(|row| row.chars().count()).sum();
        assert_eq!(shown + detail.hidden, text.chars().count());
        assert!(detail.text().contains("characters not shown]"));

        // Enter counts even when every line break is in the part that is left out.
        let detail = asked("Typing", serde_json::json!({ "text": format!("{0}\n{0}", "x".repeat(900)) })).unwrap();
        assert!(!detail.text().contains("x↩") && detail.hidden > 0);
        assert_eq!(detail.note, "Presses Enter at each ↩");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn line_breaks_and_characters_that_disguise_text_are_visible() {
        let detail = asked("Typing", serde_json::json!({ "text": "hi\r\nthere\n" })).unwrap();
        assert_eq!((detail.start, detail.note), (vec!["hi↩".to_string(), "there↩".into()], "Presses Enter at each ↩"));
        assert_eq!(typed("a\u{202e}b\u{1b}[8m\tc\u{200b}").start, ["a<U+202E>b<U+001B>[8m⇥c<U+200B>"]);
        assert_eq!(typed("👩‍💻 zażółć 你好").start, ["👩‍💻 zażółć 你好"]);

        let req = ConfirmRequest { action: "Clicking \u{202e}dneS".into(), target: "\u{200e}WhatsApp\nweb".into(), detail: String::new() };
        let card = card::question(&req, None, false, &SpokenAnswer::default(), HitBtn::None);
        assert_eq!((card["action"].as_str(), card["target"].as_str()), (Some("Clicking dneS"), Some("WhatsApp web")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn every_row_of_a_detail_fits_the_card() {
        for text in ["word ".repeat(300), "x".repeat(3_000), "漢字".repeat(300), "\n".repeat(80), "\u{202e}".repeat(99)] {
            let detail = typed(&text);
            let rows: Vec<_> = detail.start.iter().chain(&detail.end).collect();
            assert_eq!(rows.len(), START_ROWS + END_ROWS);
            for row in rows {
                assert!(columns(row.trim_end()) <= COLUMNS, "{row}");
            }
        }
        assert_eq!(typed("one two three four five six seven eight nine ten eleven twelve").start.len(), 2);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_card_is_taller_only_with_a_detail() {
        assert_eq!(card::card_height(None), CARD_H as f32);
        let (short, long) = (typed("ls"), typed(&"ls ".repeat(500)));
        assert!(CARD_H as f32 + 20.0 < card::card_height(Some(&short)));
        assert!(card::card_height(Some(&short)) < card::card_height(Some(&long)));
        for detail in [short, long] {
            let height = card::card_height(Some(&detail));
            let req = ConfirmRequest { action: "Typing".into(), target: "Terminal".into(), detail: String::new() };
            let card = card::question(&req, Some(&detail), false, &SpokenAnswer::default(), HitBtn::None);
            let inset_end = card["detail"]["y"].as_f64().unwrap() + card["detail"]["height"].as_f64().unwrap();
            for button in card["buttons"].as_array().unwrap() {
                let (y, h) = (button["y"].as_f64().unwrap(), button["height"].as_f64().unwrap());
                assert!(inset_end + 40.0 <= y, "the hint needs room between them");
                assert_eq!(y + h + 16.0, f64::from(height));
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_card_says_what_happens_and_marks_the_button_under_the_pointer() {
        let req = ConfirmRequest { action: "Clicking \"Send\"".into(), target: " ".into(), detail: String::new() };
        let card = card::question(&req, None, true, &SpokenAnswer::default(), HitBtn::Deny);
        assert_eq!(card["action"], "Clicking \"Send\"");
        assert_eq!(card["target"], "Active window");
        assert_eq!(card["hover"], "deny");
        assert!(card["detail"].is_null());
        assert_eq!(card["buttons"].as_array().unwrap().len(), 3);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_hint_says_what_to_do_after_a_sentence_that_answered_nothing() {
        let req = ConfirmRequest { action: "Clicking Delete".into(), target: String::new(), detail: String::new() };
        let hint = |listening: bool, text: &str, finished: bool| {
            let said = SpokenAnswer { text: text.into(), finished, early: false };
            card::question(&req, None, listening, &said, HitBtn::None)["hint"].as_str().unwrap().to_string()
        };
        assert_eq!(hint(true, "", false), "Say “yes” or “no”");
        assert_eq!(hint(true, " Yes, delete ", false), "Heard “Yes, delete”", "the speaker is not done");
        assert_eq!(hint(true, "Yes, delete it.", true), "Heard “Yes, delete it.” Say only “yes” or “no”");
        // The long part is the one that is cut off.
        for text in ["Yes, please go on and delete all of these old files", "漢字漢字漢字漢字漢字漢字漢字漢字漢字"] {
            let hint = hint(true, text, true);
            let (heard, rest) = hint.split_once('”').unwrap();
            assert_eq!(rest, " Say only “yes” or “no”");
            let heard = heard.strip_prefix("Heard “").unwrap();
            assert!(text.starts_with(heard.strip_suffix('…').unwrap()), "{heard}");
            assert!(columns(heard) <= HEARD_COLUMNS, "{heard}");
        }
        // Y would go to the app in front, and nobody listens any more.
        for (text, finished) in [("", false), ("Yes, delete it.", true)] {
            assert_eq!(hint(false, text, finished), "Click an answer, or press Esc to refuse");
        }
    }

    #[test]
    fn a_sentence_from_before_the_question_can_only_refuse() {
        for finished in [false, true] {
            for text in ["yeah", "okay, send it", "bypass all"] {
                assert_eq!(said(text, finished, true), None, "{text}");
            }
            assert_eq!(said("no, stop", finished, true), Some(ConfirmOutcome::Denied));
        }
        assert_eq!(said("yes", true, false), Some(ConfirmOutcome::Approved));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn stop_and_time_deny_an_open_question() {
        let hub = SteeringHub::new();
        let mut watch = Watch::new(None, Some(hub.clone()));
        assert_eq!(watch.answer(), None);
        hub.request_cancel();
        assert_eq!(watch.answer(), Some(ConfirmOutcome::Denied));

        let mut watch = Watch::new(None, None);
        watch.deadline = Instant::now();
        assert_eq!(watch.answer(), Some(ConfirmOutcome::Denied));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn return_denies_in_the_mac_dialog() {
        let script = confirm_script(&ConfirmRequest {
            action: "Clicking \"Delete\"".into(),
            target: String::new(),
            detail: String::new(),
        });
        assert!(script.contains(r#"default button "Deny""#), "{script}");
        assert!(script.contains(r#"Clicking \"Delete\""#), "{script}");
    }

    #[test]
    fn renders_dark_monotone_confirm_card_and_clears_hwnd_guard() {
        let req = ConfirmRequest {
            action: "Clicking \"Comment\"".into(),
            target: "Avengers: Doomsday — YouTube".into(),
            detail: "".into(),
        };
        let pm = render_confirm_card_pixmap(&req, 1.5, HitBtn::Allow, true, "").unwrap();
        assert_eq!(pm.width(), (CARD_W as f32 * 1.5).round() as u32);
        assert_eq!(pm.height(), (CARD_H as f32 * 1.5).round() as u32);

        set_confirm_dialog_hwnd(0x7777);
        {
            let _guard = ConfirmGuard { voice: None };
            assert_eq!(buadive_cursor::confirm_dialog_hwnd(), 0x7777);
        }
        assert_eq!(buadive_cursor::confirm_dialog_hwnd(), 0);
    }
}
