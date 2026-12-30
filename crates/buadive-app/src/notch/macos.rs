//! The Mac notch. This side decides what it says; `macos/Island*.swift` draws and moves it.
use super::*;
#[path = "neighbour.rs"]
mod neighbour;
use crate::companion::CompanionState;
use buadive_cursor::panel::{note_panel, on_main};
use buadive_uia::Rect;
use neighbour::Neighbour;
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_foundation::{NSPoint, NSRect};
use parking_lot::Mutex;
use rune::{AppHandle, Shortcut, ShortcutId, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use serde::Serialize;
use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};

pub(super) use buadive_cursor::panel::escape_down;

/// How often a busy notch looks for news. SwiftUI fills in the movement at the display's own rate.
const TICK: Duration = Duration::from_millis(33);
// Only poll between frames on multi-display setups. Keep the slower refresh for
// display reconfiguration, menu bar changes and single-display desktops.
const POINTER_CHECK: Duration = Duration::from_millis(100);
const IDLE_CHECK: Duration = Duration::from_millis(1500);

/// How long the tick stays when the user can see for themself what was done.
const GLANCE: Duration = Duration::from_millis(1600);
/// An answer stays while the pointer is on it, and this long after.
const LINGER: Duration = Duration::from_millis(900);
/// But not for ever, because the pointer may just have been left there. The window keeps the answer.
const LONGEST: Duration = Duration::from_secs(20);
/// What fits on the card.
const CARD_CHARS: usize = 130;
/// His own window is in front, where the same things can be read.
static IS_IN_WINDOW: AtomicBool = AtomicBool::new(false);
const LOGO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba"));
const LOGO_SIDE: u32 = 256;
static FOLLOW_BOUNDS: Mutex<Option<NSRect>> = Mutex::new(None);

/// The panel lives on the main thread, so there is nothing to carry around here.
#[derive(Clone, Copy)]
pub(super) struct Window;

/// Defined in macos/IslandBridge.swift. All but `bua_notch_picture` need `bua_notch_start` first,
/// and all of them need the main thread.
mod island {
    use super::c_char;
    unsafe extern "C" {
        pub fn bua_notch_start(event: extern "C" fn(i32));
        pub fn bua_notch_show(json: *const c_char) -> bool;
        pub fn bua_notch_hide();
        pub fn bua_notch_hear(bands: *const f32, count: i32);
        /// Takes effect with the next `bua_notch_place`. A `bottom` of zero means that nobody is there.
        pub fn bua_notch_beside(left: f64, right: f64, bottom: f64, room: f64, row: f64, floor: f64);
        /// Defined in macos/WindowBridge.swift.
        pub fn bua_window_in_front() -> bool;
        pub fn bua_notch_place(x: f64, top: f64, width: f64, housing_w: f64, housing_h: f64, floating: bool, inset: f64);
        pub fn bua_notch_picture(
            json: *const c_char, path: *const c_char,
            housing_w: f64, housing_h: f64, floating: bool,
        ) -> bool;
    }
}

enum Input {
    Wake,
    Toggle,
    Lens,
    ToggleMode,
    Press,
    Stop,
    HideReply,
    Pointer(bool),
    /// Another app's island grew, shrank, came or went.
    Neighbour,
}

impl Input {
    /// Values match `IslandEvent` in macos/IslandModel.swift.
    fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            1 => Input::Press,
            2 => Input::Stop,
            3 => Input::HideReply,
            4 => Input::ToggleMode,
            5 => Input::Toggle,
            6 => Input::Pointer(true),
            7 => Input::Pointer(false),
            _ => return None,
        })
    }
}

extern "C" fn on_event(code: i32) {
    if let Some(input) = Input::from_code(code) {
        send(input);
    }
}

static INPUT: OnceLock<Sender<Input>> = OnceLock::new();
static HOTKEY: Mutex<Option<(AppHandle<CompanionState>, Option<ShortcutId>)>> = Mutex::new(None);
/// What the notch shows now, so that only changes cross to the main thread.
static SHOWN: Mutex<Option<String>> = Mutex::new(None);

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn send(input: Input) {
    if let Some(tx) = INPUT.get() {
        let _ = tx.send(input);
    }
}

pub fn wake() {
    send(Input::Wake);
}

/// Field names match `IslandState` in macos/IslandState.swift.
#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct Scene<'a> {
    open: bool,
    compact: bool,
    phase: &'a str,
    title: &'a str,
    detail: &'a str,
    live: bool,
    goal: &'a str,
    tools: &'a str,
    history: &'a [String],
    reply: &'a str,
    show_reply: bool,
    running: bool,
    listening: bool,
}

fn phase_name(phase: CompactPhase, rows: &NotchRows<'_>) -> &'static str {
    match phase {
        CompactPhase::StartingCli => "starting",
        CompactPhase::NetworkAlert => "network",
        CompactPhase::Speaking => "speaking",
        CompactPhase::Listening if rows.mic_problem.is_some() => "problem",
        CompactPhase::Listening if rows.listening => "listening",
        CompactPhase::Listening => "muted",
        CompactPhase::Thinking => "thinking",
        CompactPhase::Verifying => "verifying",
        CompactPhase::Acting => "acting",
        CompactPhase::Reading => "reading",
        CompactPhase::Watching => "watching",
        CompactPhase::Done => "done",
    }
}

/// `announce` says that the microphone was switched a moment ago.
fn scene_json(rows: &NotchRows<'_>, open: bool, announce: bool) -> Result<String> {
    let (phase, title, sub) = resolve_compact_phase(rows);
    let transcribing = rows.listening && !rows.partial.is_empty();
    // An old reply must not hide the news that the microphone went off.
    let muted = announce && !rows.show_compact_output && phase == CompactPhase::Done;
    let scene = Scene {
        open,
        compact: rows.compact,
        phase: if muted { "muted" } else { phase_name(phase, rows) },
        title: if muted { "Muted" } else { title },
        detail: if muted {
            ""
        } else if transcribing {
            rows.partial
        } else {
            sub.trim()
        },
        live: transcribing || phase == CompactPhase::Speaking,
        goal: if rows.speech == "Listening…" { "" } else { rows.speech },
        tools: rows.tools.trim(),
        history: rows.tool_history,
        reply: rows.output.trim(),
        show_reply: rows.show_compact_output,
        running: rows.running,
        listening: rows.listening,
    };
    // A closed notch looks the same whatever happened before.
    let scene = if open { scene } else { Scene { phase: "muted", compact: true, ..Scene::default() } };
    Ok(serde_json::to_string(&scene)?)
}

struct Look {
    scene: String,
    open: bool,
    busy: bool,
    hidden: bool,
    floating: bool,
    wave: Option<[f32; 16]>,
}

/// The last answer, if it is still on the notch. `true` for one that only needs the tick.
fn answer(st: &NotchWindowState, live: &LiveStatus) -> Option<bool> {
    (!live.running && is_compact_output_visible(&live.output_text, live.output_updated_at, st.dismissed_output_at))
        .then_some(live.output_quiet)
}

pub(super) fn is_showing_answer() -> bool {
    state_slot().lock().as_ref().is_some_and(|st| answer(st, &live_status(st)).is_some())
}

/// Whether an answer of this age was on the screen for long enough. `watched` is the time since the
/// pointer was on it.
fn is_read(text: &str, is_quiet: bool, age: Duration, watched: Option<Duration>) -> bool {
    let shown = text.trim().chars().count().min(CARD_CHARS) as u64;
    let enough = match text.trim_end() {
        _ if is_quiet => GLANCE,
        // He is waiting for a reply.
        text if text.ends_with('?') => LONGEST,
        _ => Duration::from_millis(2500 + shown * 35),
    };
    age >= LONGEST || age >= enough && watched.is_none_or(|ago| ago >= LINGER)
}

/// Puts the last answer away once it has been read. Nobody has to close it.
fn put_away(st: &mut NotchWindowState) {
    let live = live_status(st);
    let (Some(is_quiet), Some(at)) = (answer(st, &live), live.output_updated_at) else { return };
    let watched = if st.tracking_mouse { Some(Duration::ZERO) } else { st.pointer_left.map(|left| left.elapsed()) };
    if IS_IN_WINDOW.load(Ordering::Acquire) || is_read(&live.output_text, is_quiet, at.elapsed(), watched) {
        st.dismissed_output_at = Some(at);
    }
}

/// Works out what the notch should say right now.
fn look(st: &NotchWindowState) -> Result<Look> {
    let config = st.shared.config.read().clone();
    let voice = st.shared.voice.ui_state();
    let live = live_status(st);
    let listening = st.shared.voice.is_listening();
    let starting = st.shared.harness.providers.startup_status_for(&config.provider);
    let booting = starting.is_some() || live.activity == Activity::StartingCli;
    let starting = starting.or_else(|| voice.reloading.then(|| "Loading speech model…".to_string()));
    let answer = answer(st, &live);
    // The larger view would only cover what his own window already shows.
    let compact = IS_IN_WINDOW.load(Ordering::Acquire)
        || (answer.is_some() && !listening)
        || is_effective_compact(st, live.running, listening, answer.is_some(), booting);
    let announce = st.mic_until.is_some_and(|end| Instant::now() < end);
    let stopping = st.stop_flash_until.is_some_and(|end| Instant::now() < end);
    let speech = resolve_speech_text(&voice, &live, st.stop_flash_until);
    let rows = NotchRows {
        speech: &speech,
        flash: live.action_flash.as_ref().and_then(|(start, last, label)| {
            let strength = flash_strength(start.elapsed().as_secs_f32(), last.elapsed().as_secs_f32());
            (strength > 0.
                && matches!(live.activity, Activity::Acting | Activity::Idle)
                && !st.tracking_mouse
                && !st.shared.hub.is_cancelled())
            .then_some((label.as_str(), strength))
        }),
        activity: live.activity,
        clock: &live.output_clock,
        seconds: 0.,
        thinking: &live.thinking_text,
        tools: &live.tool_text,
        tool_history: &live.tool_history,
        output: &live.output_text,
        show_compact_output: answer == Some(false),
        partial: voice.partial_transcript.trim(),
        network_badge: live.offline_retry.as_deref().or(live.network_badge.as_deref()),
        cli_startup: starting.as_deref(),
        mic_problem: mic_problem(&voice, listening || announce),
        speaking: listening
            && (!voice.partial_transcript.trim().is_empty()
                || voice.rms_level > 0.014
                || st.wave.iter().any(|&v| v > 0.18)),
        floating: config.floating_notch,
        compact,
        running: live.running,
        listening,
    };
    let open = announce || listening || live.running || answer.is_some() || booting;
    Ok(Look {
        scene: scene_json(&rows, open, announce)?,
        open,
        busy: announce || listening || live.running || booting || stopping || answer.is_some(),
        hidden: config.hide_notch,
        floating: config.floating_notch,
        wave: listening.then_some(st.wave),
    })
}

/// Hands the notch to the main thread if anything about it changed.
fn show(look: Look) {
    if look.hidden {
        hide();
        return;
    }
    neighbour::need(true);
    let changed = {
        let mut shown = SHOWN.lock();
        let changed = shown.as_deref() != Some(look.scene.as_str());
        if changed {
            *shown = Some(look.scene.clone());
        }
        changed
    };
    let Ok(json) = CString::new(look.scene) else { return };
    let (floating, wave) = (look.floating, look.wave);
    on_main(move |mtm| {
        place(mtm, floating);
        // SAFETY: on the main thread, and both pointers outlive the calls.
        unsafe {
            IS_IN_WINDOW.store(island::bua_window_in_front(), Ordering::Release);
            if changed && !island::bua_notch_show(json.as_ptr()) {
                SHOWN.lock().take();
                tracing::warn!("The notch could not show its state");
            }
            if let Some(wave) = wave {
                island::bua_notch_hear(wave.as_ptr(), wave.len() as i32);
            }
        }
    });
}

pub(super) fn render_and_present(_: Window) {
    let look = {
        let mut guard = state_slot().lock();
        let Some(st) = guard.as_mut() else { return };
        st.painted = Instant::now();
        put_away(st);
        look(st).inspect(|look| st.expanded = look.open)
    };
    match look {
        Ok(look) => show(look),
        Err(e) => tracing::warn!("Could not describe the notch: {e}"),
    }
}

/// Runs while something is going on, also when the notch is hidden: it is what watches for Esc.
fn tick() {
    {
        let mut guard = state_slot().lock();
        let Some(st) = guard.as_mut() else { return };
        st.last_tick = Instant::now();
        update_caption(st);
        update_voice(st);
        let running = live_status(st).running;
        let lens_pinned = st.shared.harness.lens.current().is_some();
        if (running || lens_pinned) && !buadive_cursor::is_synthetic_escape_active() && escape_down() {
            if running {
                let _ = buadive_cursor::emergency_release_all_inputs();
                st.shared.hub.request_cancel();
            }
            st.shared.harness.lens.clear();
        }
        let heard = st.shared.voice.ui_state().waveform;
        for (bar, level) in st.wave.iter_mut().zip(heard) {
            *bar += (level - *bar) * 0.6;
        }
        let busy = look(st).is_ok_and(|look| look.busy);
        ensure_timer(Window, st, busy || lens_pinned);
    }
    render_and_present(Window);
}

/// Takes the notch off the screen. The next change shows it again.
fn hide() {
    neighbour::need(false);
    *FOLLOW_BOUNDS.lock() = None;
    if SHOWN.lock().take().is_some() {
        // SAFETY: on the main thread.
        on_main(|_| unsafe { island::bua_notch_hide() });
    }
}

// AppKit uses global points with the Y axis pointing up. Include the top and
// left edges so a pointer on a shared edge belongs to exactly one display.
fn contains_pointer(bounds: NSRect, point: NSPoint) -> bool {
    point.x >= bounds.origin.x && point.x < bounds.origin.x + bounds.size.width
        && point.y > bounds.origin.y && point.y <= bounds.origin.y + bounds.size.height
}

fn pointer_screen(mtm: MainThreadMarker) -> Option<Retained<NSScreen>> {
    let screens = NSScreen::screens(mtm);
    let primary = screens.firstObject()?;
    let mut bounds = FOLLOW_BOUNDS.lock();
    if screens.count() < 2 {
        *bounds = None;
        return Some(primary);
    }
    // Don't chase the temporary cursor moves used by desktop automation.
    let synthetic = buadive_cursor::input::is_synthetic_pointer_active();
    let point = NSEvent::mouseLocation();
    let screen = screens.into_iter().find(|screen| {
        if synthetic && bounds.is_some() {
            Some(screen.frame()) == *bounds
        } else {
            contains_pointer(screen.frame(), point)
        }
    }).unwrap_or(primary);
    *bounds = Some(screen.frame());
    Some(screen)
}

fn create(open_companion: Arc<AtomicBool>, quit: Arc<AtomicBool>) {
    // SAFETY: on the main thread, with a picture of the stated size.
    unsafe { island::bua_notch_start(on_event) };
    note_panel();
    let spec = TraySpec::new("buadive", "Titan", TrayIcon::rgba(LOGO_SIDE, LOGO_SIDE, LOGO.to_vec()))
        .tooltip("Titan · Click to toggle the mic · Right-click to open or quit")
        .menu(vec![
            TrayItem::action(TrayCommand::Open.id().to_string(), "Open Titan"),
            TrayItem::action(TrayCommand::Quit.id().to_string(), "Quit Titan"),
        ]);
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => send(Input::Toggle),
        TrayEvent::Menu(id) => {
            if let Some(command) = id.parse().ok().and_then(TrayCommand::from_id) {
                command.signal(&open_companion, &quit);
            }
        }
        _ => {}
    });
    if let Err(e) = &tray {
        tracing::warn!("Menu bar icon unavailable: {e}");
    }
    TRAY_READY.store(tray.is_ok(), Ordering::Release);
    TRAY.set(tray.ok());
}

pub(super) fn run_notch_window(shared: Arc<NotchShared>) -> Result<()> {
    let (tx, rx) = channel();
    INPUT.set(tx).map_err(|_| anyhow!("The notch is already running"))?;
    let (open_companion, quit) = (Arc::clone(&shared.open_companion), Arc::clone(&shared.quit));
    on_main(move |_| create(open_companion, quit));
    neighbour::watch(|| send(Input::Neighbour));
    wake();

    let mut next_frame = Instant::now();
    let mut next_check = Instant::now();
    loop {
        let animating = state_slot().lock().as_ref().is_some_and(|st| st.timer_running);
        let deadline = if animating {
            next_frame
        } else if FOLLOW_BOUNDS.lock().is_some() {
            next_check.min(Instant::now() + POINTER_CHECK)
        } else {
            next_check
        };
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(input) => handle(input),
            Err(RecvTimeoutError::Timeout) => {
                if !animating && Instant::now() < next_check {
                    if buadive_cursor::input::is_synthetic_pointer_active()
                        || FOLLOW_BOUNDS.lock().is_none_or(|rect| contains_pointer(rect, NSEvent::mouseLocation()))
                    {
                        continue;
                    }
                }
                next_check = Instant::now() + IDLE_CHECK;
                if animating {
                    next_frame = Instant::now() + TICK;
                    tick();
                } else {
                    render_and_present(Window);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn handle(input: Input) {
    match input {
        Input::Toggle => toggle_mic(Window),
        Input::Lens => trigger_dive_lens_point(Window),
        Input::ToggleMode => toggle_notch_mode(Window),
        Input::Wake => {
            if let Some(st) = state_slot().lock().as_mut() {
                st.last_tick = Instant::now();
                ensure_timer(Window, st, true);
            }
        }
        Input::Press => body_pressed(Window),
        Input::Stop => stop_pressed(Window),
        Input::HideReply => hide_output(Window),
        Input::Neighbour => render_and_present(Window),
        Input::Pointer(inside) => {
            if let Some(st) = state_slot().lock().as_mut() {
                st.tracking_mouse = inside;
                st.pointer_left = (!inside).then(Instant::now);
            }
        }
    }
}

pub(super) fn ensure_timer(_: Window, st: &mut NotchWindowState, run: bool) {
    st.timer_running = run;
}

/// Puts the notch on the screen with the pointer, around the camera if there is one.
fn place(mtm: MainThreadMarker, floating: bool) {
    let Some(screen) = pointer_screen(mtm) else { return };
    let bounds = screen.frame();
    let camera = screen.safeAreaInsets().top;
    let housing = housing_width(bounds, screen.auxiliaryTopLeftArea(), screen.auxiliaryTopRightArea());
    let inset = floating_inset(bounds, screen.visibleFrame(), camera);
    let top = bounds.origin.y + bounds.size.height;
    let main = NSScreen::screens(mtm).firstObject().map_or(top, |main| main.frame().size.height);
    let other = neighbour::on(from_top(bounds, main), (housing, camera));
    let Neighbour { left, right, bottom, room } = other.unwrap_or_default();
    let floating = floating || other.is_some();
    // SAFETY: on the main thread.
    unsafe {
        island::bua_notch_beside(left, right, bottom, room, inset - f64::from(FLOATING_GAP), bounds.size.height);
        island::bua_notch_place(bounds.origin.x, top, bounds.size.width, housing, camera, floating, inset);
    }
}

/// AppKit counts from the bottom of the main screen, and the list of windows from its top.
fn from_top(rect: NSRect, main_height: f64) -> Rect {
    let top = main_height - rect.origin.y - rect.size.height;
    Rect {
        left: rect.origin.x.round() as i32,
        top: top.round() as i32,
        right: (rect.origin.x + rect.size.width).round() as i32,
        bottom: (top + rect.size.height).round() as i32,
    }
}

/// The camera housing is what the two free areas beside it leave over.
fn housing_width(screen: NSRect, left: NSRect, right: NSRect) -> f64 {
    if left.size.width <= 0. || right.size.width <= 0. {
        return 0.;
    }
    (screen.size.width - left.size.width - right.size.width).max(0.)
}

fn floating_inset(screen: NSRect, visible: NSRect, camera: f64) -> f64 {
    let top = |rect: NSRect| rect.origin.y + rect.size.height;
    camera.max(top(screen) - top(visible)) + f64::from(FLOATING_GAP)
}

fn parse_hotkey(spec: &str) -> Result<Shortcut> {
    anyhow::ensure!(spec.contains('+'), "Include Cmd, Ctrl, Option or Shift");
    spec.parse().map_err(|_| anyhow!("Use Cmd, Ctrl, Shift or Option with Space, a letter, number or function key"))
}

/// Global shortcuts need Rune's running event loop, so the companion hands over its handle.
pub fn attach(handle: AppHandle<CompanionState>) {
    let hotkeys = state_slot().lock().as_ref().map(|st| st.shared.config.read().hotkeys.clone());
    let hotkeys = hotkeys.unwrap_or_default();
    let (chord, lens) = (hotkeys.toggle_notch, hotkeys.dive_lens);
    if !parse_hotkey(&lens).is_ok_and(|key| handle.register_shortcut(key, |_, _| send(Input::Lens)).is_ok()) {
        tracing::debug!("Dive Lens shortcut {lens} unavailable.");
    }
    *HOTKEY.lock() = Some((handle, None));
    if let Err(e) = rebind("", &chord) {
        tracing::warn!("Shortcut {chord} unavailable ({e}). Click the notch or change it in Controls.");
    }
}

pub fn registered() -> bool {
    HOTKEY.lock().as_ref().is_some_and(|(_, id)| id.is_some())
}

pub fn rebind(previous: &str, requested: &str) -> Result<()> {
    let chord = parse_hotkey(requested)?;
    let mut slot = HOTKEY.lock();
    let (handle, id) = slot.as_mut().ok_or_else(|| anyhow!("The notch is still starting"))?;
    if id.is_some() && parse_hotkey(previous).ok().as_ref() == Some(&chord) {
        return Ok(());
    }
    let new = handle
        .register_shortcut(chord, |s, _| if !s.end_recording() { send(Input::Toggle) })
        .map_err(|_| anyhow!("Shortcut unavailable. Try a different combination."))?;
    if let Some(old) = id.replace(new) {
        let _ = handle.unregister_shortcut(old);
    }
    Ok(())
}

/// Rune drops its registrations when its loop ends. This removes the menu bar icon.
pub fn release_shortcut() {
    TRAY_READY.store(false, Ordering::Release);
    HOTKEY.lock().take();
    TRAY.take();
}

/// Draws every state of the notch, attached and floating, for `buadive snap --tab notch`.
pub fn preview(path: &str) -> Result<()> {
    let history = ["Opening Paint", "Clicking Brush", "Drawing 4 stroke(s)", "Selecting Red"].map(String::from);
    let base = NotchRows {
        flash: None, activity: Activity::Idle, clock: "14:08:37", seconds: 0.,
        speech: "Draw a house with a red roof",
        thinking: "Checking the roof and windows against the canvas.",
        tools: "Drawing the roof and windows", tool_history: &history, output: "",
        show_compact_output: false, partial: "", network_badge: None, cli_startup: None,
        mic_problem: None, speaking: false, floating: false, compact: true, running: true, listening: true,
    };
    let reply = "Drew the house in Paint with a red roof and two windows.";
    let act = |activity| NotchRows { activity, ..base };
    let scenes = [
        ("idle", NotchRows { running: false, listening: false, ..base }),
        ("listening", NotchRows { running: false, ..base }),
        ("speaking", NotchRows { running: false, speaking: true, partial: "draw a house with a red", ..base }),
        ("thinking", act(Activity::Thinking)),
        ("acting", act(Activity::Acting)),
        ("verifying", act(Activity::Verifying)),
        ("watching", act(Activity::Watching)),
        ("offline", NotchRows { network_badge: Some("Offline - retrying 2/3"), ..base }),
        ("starting", NotchRows { running: false, listening: false, cli_startup: Some("Starting Claude CLI…"), ..base }),
        ("reply", NotchRows { running: false, listening: false, output: reply, show_compact_output: true, ..base }),
        ("detailed", NotchRows { compact: false, activity: Activity::Verifying, output: reply, ..base }),
        ("detailed-acting", NotchRows { compact: false, activity: Activity::Acting, flash: Some(("Drawing the house", 1.)), ..base }),
    ];
    let stem = path.trim_end_matches(".png");
    let draw = |rows: &NotchRows, awake: bool, floating: bool, other: Neighbour, file: &str| -> Result<()> {
        let json = CString::new(scene_json(rows, awake, false)?)?;
        let (file, housing) = (CString::new(file)?, if floating { (0., 0.) } else { (179., 32.) });
        // SAFETY: `snap` runs on the main thread, and every pointer outlives the call.
        let drawn = unsafe {
            island::bua_notch_beside(other.left, other.right, other.bottom, other.room, 32., 956.);
            island::bua_notch_picture(
                json.as_ptr(), file.as_ptr(), housing.0, housing.1, floating,
            )
        };
        anyhow::ensure!(drawn, "Could not draw the notch as {}", file.to_string_lossy());
        Ok(())
    };
    let nobody = Neighbour::default();
    // Vorssaint's island at rest, and with a page open.
    let resting = Neighbour { left: -89.5, right: 89.5, bottom: 32., room: 260. };
    let page = Neighbour { left: -180., right: 180., bottom: 260., room: 170. };
    for (name, rows) in &scenes {
        let awake = *name != "idle";
        draw(rows, awake, false, nobody, &format!("{stem}-{name}.png"))?;
        draw(rows, awake, true, nobody, &format!("{stem}-{name}-floating.png"))?;
        draw(rows, awake, true, resting, &format!("{stem}-{name}-beside.png"))?;
        draw(rows, awake, true, page, &format!("{stem}-{name}-beside-page.png"))?;
        if *name == "detailed" { draw(rows, true, false, nobody, path)?; }
    }
    println!("Saved {path} and {} notch pictures as {stem}-*.png", scenes.len() * 4);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSSize;

    #[test]
    fn validates_shortcuts() {
        for valid in ["Alt+Shift+Space", "Cmd+Shift+K", " Ctrl + alt + k ", "Shift+F9"] {
            assert!(parse_hotkey(valid).is_ok(), "{valid}");
        }
        for invalid in ["", "Alt", "A", "Alt+Shift+X+Y", "Ctrl+Ctrl+K", "Alt+Unknown"] {
            assert!(parse_hotkey(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn floating_clears_menu_and_camera_even_with_a_dock() {
        let screen = NSRect::new(NSPoint::new(0., 100.), NSSize::new(1512., 982.));
        let visible = NSRect::new(NSPoint::new(0., 160.), NSSize::new(1512., 885.));
        assert_eq!(floating_inset(screen, visible, 32.), 47.);
        assert_eq!(floating_inset(screen, visible, 0.), 47.);
        assert_eq!(floating_inset(screen, screen, 32.), 42.);
        assert_eq!(floating_inset(screen, screen, 0.), 10.);
    }

    #[test]
    fn screens_are_counted_from_the_top_of_the_main_one() {
        let rect = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        assert_eq!(from_top(rect(0., 0., 1470., 956.), 956.), Rect { left: 0, top: 0, right: 1470, bottom: 956 });
        // One above it and to the left.
        assert_eq!(from_top(rect(-1920., 956., 1920., 1080.), 956.), Rect { left: -1920, top: -1080, right: 0, bottom: 0 });
    }

    #[test]
    fn the_housing_is_the_gap_between_the_free_areas() {
        let screen = NSRect::new(NSPoint::new(0., 0.), NSSize::new(1470., 956.));
        let area = |x, w| NSRect::new(NSPoint::new(x, 924.), NSSize::new(w, 32.));
        assert_eq!(housing_width(screen, area(0., 645.5), area(824.5, 645.5)), 179.);
        assert_eq!(housing_width(screen, NSRect::ZERO, NSRect::ZERO), 0.);
    }

    fn rows<'a>() -> NotchRows<'a> {
        NotchRows {
            flash: None, activity: Activity::Idle, clock: "14:08:37", seconds: 0., speech: "", thinking: "",
            tools: "", tool_history: &[], output: "", show_compact_output: false, partial: "",
            network_badge: None, cli_startup: None, mic_problem: None, speaking: false, floating: false,
            compact: true, running: false, listening: true,
        }
    }

    fn scene(rows: &NotchRows<'_>, open: bool, announce: bool) -> serde_json::Value {
        serde_json::from_str(&scene_json(rows, open, announce).unwrap()).unwrap()
    }

    #[test]
    fn an_answer_goes_once_it_can_have_been_read() {
        let secs = Duration::from_secs_f32;
        let (short, long) = ("It is 14:08.", "word ".repeat(80));
        assert!(!is_read(short, false, secs(2.8), None));
        assert!(is_read(short, false, secs(3.), None));
        assert!(!is_read(&long, false, secs(6.9), None));
        assert!(is_read(&long, false, secs(7.1), None), "the rest of a long one is in the window");
        assert!(is_read("Opened Music.", true, secs(1.6), None), "that can be seen anyway");
        assert!(!is_read("Which Sam?", false, secs(19.), None), "he needs a reply");
        assert!(is_read("Which Sam?", false, LONGEST, None));
    }

    #[test]
    fn an_answer_waits_for_the_pointer_but_not_for_ever() {
        let secs = Duration::from_secs_f32;
        assert!(!is_read("Yes.", false, secs(9.), Some(Duration::ZERO)));
        assert!(!is_read("Yes.", false, secs(9.), Some(secs(0.5))));
        assert!(is_read("Yes.", false, secs(9.), Some(secs(1.))));
        assert!(is_read("Yes.", false, LONGEST, Some(Duration::ZERO)));
    }

    #[test]
    fn a_closed_notch_never_changes() {
        let busy = NotchRows { output: "Done that.", thinking: "plan", ..rows() };
        assert_eq!(scene_json(&busy, false, false).unwrap(), scene_json(&rows(), false, false).unwrap());
    }

    #[test]
    fn turning_the_microphone_off_is_said_even_after_a_reply() {
        let off = NotchRows { listening: false, output: "An older reply", ..rows() };
        assert_eq!(scene(&off, true, true)["title"], "Muted");
        let shown = NotchRows { show_compact_output: true, ..off };
        assert_eq!(scene(&shown, true, true)["title"], "Done");
    }

    #[test]
    fn speech_replaces_the_detail_while_a_task_runs() {
        let task = NotchRows { running: true, activity: Activity::Acting, tools: "Clicking Search…", ..rows() };
        assert_eq!(scene(&task, true, false)["detail"], "Clicking Search");
        let spoken = scene(&NotchRows { partial: "no, the other tab", ..task }, true, false);
        assert_eq!((&spoken["detail"], &spoken["live"]), (&"no, the other tab".into(), &true.into()));
    }

    #[test]
    fn a_refused_microphone_is_not_shown_as_listening() {
        let refused = NotchRows { mic_problem: Some("Microphone problem"), listening: false, ..rows() };
        assert_eq!(scene(&refused, true, true)["phase"], "problem");
    }

    #[test]
    fn follows_side_by_side_and_stacked_displays() {
        let rect = |x, y| NSRect::new(NSPoint::new(x, y), NSSize::new(1440., 900.));
        let displays = [rect(0., 0.), rect(-1440., 0.), rect(0., 900.), rect(0., -900.)];
        for (x, y, expected) in [
            (-1., 500., 1), (0., 500., 0), (900., 900., 0), (900., 901., 2),
            (400., 0., 3), (400., 1., 0), (-1440., 900., 1),
        ] {
            let matches: Vec<_> = displays.iter().enumerate()
                .filter(|(_, rect)| contains_pointer(**rect, NSPoint::new(x, y)))
                .map(|(index, _)| index).collect();
            assert_eq!(matches, [expected]);
        }
    }
}
