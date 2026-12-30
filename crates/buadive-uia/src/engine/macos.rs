//! macOS Accessibility backend. Lives on the engine's worker thread.
//! `hwnd` is a CGWindowID and every coordinate is a global point with a top-left origin.
use super::{
    is_browser_process, is_worth_showing, is_zero_uia_gpu_process, rect_intersects_viewport,
    score_browser_tab_match, NodeFilter, UiaActionResult,
};
use crate::ax::{self, Element};
use crate::types::{
    verify_live_target, BrowserTab, Rect, TargetVerification, UiAction, UiLayer, UiNode,
    UiSnapshot, Under, WindowInfo,
};
use anyhow::{anyhow, bail, Result};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSRunningApplication, NSWindow};
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSPoint, NSString};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Leaves room under the engine's 4.5 second reply limit.
const WALK_BUDGET: Duration = Duration::from_millis(1800);
/// Together with `WALK_BUDGET`, still under that limit.
const WAKE_BUDGET: Duration = Duration::from_millis(2000);
const MAX_VISITED: usize = 2400;
/// For all the menus of an app, which can be busy with something else.
const MENU_BUDGET: Duration = Duration::from_millis(200);
/// Of a menu bar, on one screen.
const MAX_ICONS: usize = 128;
const TALLEST_BAR: i32 = 60;
/// `NSStatusWindowLevel`.
const ICON_LAYER: i32 = 25;

/// Reading our own elements would run AppKit code on this thread, so the engine never does.
fn own_pid() -> i32 {
    std::process::id() as i32
}

struct ScreenWindow {
    id: isize,
    pid: i32,
    layer: i32,
    owner: String,
    title: String,
    rect: Rect,
}

impl ScreenWindow {
    fn covers(&self, x: i32, y: i32) -> bool {
        (self.rect.left..self.rect.right).contains(&x) && (self.rect.top..self.rect.bottom).contains(&y)
    }

    /// The app and its MCP server are separate processes, and neither may answer for the user.
    fn is_own(&self) -> bool {
        self.pid == own_pid() || super::is_self_process(&self.owner)
    }

    fn info(self, is_foreground: bool) -> WindowInfo {
        WindowInfo {
            hwnd: self.id,
            // Window titles need Screen Recording access. The app name is the best substitute.
            title: if self.title.is_empty() { self.owner.clone() } else { self.title },
            process_name: self.owner,
            class_name: String::new(),
            rect: self.rect,
            is_minimized: false,
            is_maximized: false,
            is_foreground,
        }
    }
}

/// Front to back.
fn screen_windows(option: CGWindowListOption, relative_to: u32) -> Vec<ScreenWindow> {
    let Some(list) = CGWindowListCopyWindowInfo(option, relative_to) else { return Vec::new() };
    let list = unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFType>>>(list) };
    list.iter().filter_map(|w| parse_window(&w)).collect()
}

fn parse_window(w: &CFDictionary<CFString, CFType>) -> Option<ScreenWindow> {
    let get = |key: &'static str| w.get(&CFString::from_static_str(key));
    let int = |key| get(key)?.downcast_ref::<CFNumber>()?.as_i64();
    let string = |key| get(key).and_then(|v| ax::as_text(&v)).unwrap_or_default();
    if get("kCGWindowAlpha")
        .and_then(|v| v.downcast_ref::<CFNumber>()?.as_f64())
        .is_some_and(|alpha| alpha <= 0.01)
    {
        return None;
    }
    let bounds = get("kCGWindowBounds")?.downcast::<CFDictionary>().ok()?;
    let bounds = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFNumber>>(bounds) };
    let side = |key| Some(bounds.get(&CFString::from_static_str(key))?.as_f64()?.round() as i32);
    let (x, y) = (side("X")?, side("Y")?);
    Some(ScreenWindow {
        id: int("kCGWindowNumber")? as isize,
        pid: int("kCGWindowOwnerPID")? as i32,
        layer: int("kCGWindowLayer").unwrap_or(0) as i32,
        owner: string("kCGWindowOwnerName"),
        title: string("kCGWindowName"),
        rect: Rect { left: x, top: y, right: x + side("Width")?, bottom: y + side("Height")? },
    })
}

fn on_screen() -> Vec<ScreenWindow> {
    screen_windows(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )
}

fn find_window(id: isize) -> Option<ScreenWindow> {
    let id = u32::try_from(id).ok().filter(|id| *id != 0)?;
    screen_windows(CGWindowListOption::OptionIncludingWindow, id)
        .into_iter()
        .find(|w| w.id == id as isize)
}

/// The windows that an app has on the screen now, whatever their layer.
pub fn windows_of(pid: i32) -> Vec<Rect> {
    on_screen().into_iter().filter(|w| w.pid == pid).map(|w| w.rect).collect()
}

/// How far an app's menus reach into the menu bar, counted from its left end. `None` if it does not
/// say in time.
pub fn menus_end(pid: i32) -> Option<i32> {
    if pid == own_pid() {
        return None;
    }
    let deadline = Instant::now() + MENU_BUDGET;
    let bar = ax::element(&ax::app(pid), "AXMenuBar")?;
    let start = frame(&bar)?.left;
    let mut end = None;
    for menu in ax::elements(&bar, "AXChildren") {
        if Instant::now() > deadline {
            return None;
        }
        end = end.max(Some(frame(&menu)?.right - start));
    }
    end
}

/// The icons in every menu bar. Since macOS 27 one process draws all of them in a single window.
/// Before that each had a window of its own.
pub fn menu_bar_icons() -> Vec<Rect> {
    let agent = NSString::from_str("com.apple.MenuBarAgent");
    let agent = NSRunningApplication::runningApplicationsWithBundleIdentifier(&agent).firstObject();
    let drawn = agent.map(|agent| ax::elements(&ax::app(agent.processIdentifier()), "AXWindows")).unwrap_or_default();
    let icons = drawn.iter().flat_map(|bar| ax::elements_capped(bar, "AXChildren", MAX_ICONS)).filter_map(|icon| frame(&icon));
    let windows = on_screen().into_iter()
        .filter(|w| w.layer == ICON_LAYER && w.owner == "Control Center").map(|w| w.rect);
    icons.chain(windows).filter(|icon| icon.width() > 0 && (1..=TALLEST_BAR).contains(&icon.height())).collect()
}

fn frame(el: &AXUIElement) -> Option<Rect> {
    let (at, size) = (ax::get(el, "AXPosition")?, ax::get(el, "AXSize")?);
    Some(ax::rect(ax::as_point(&at)?, ax::as_size(&size)?))
}

/// Normal, floating and modal windows. Excludes the Dock, menu bar and other system layers.
fn is_app_layer(layer: i32) -> bool {
    (0..=8).contains(&layer)
}

/// The window that receives keyboard input. `None` when the front app has no window.
pub fn foreground_window() -> Option<WindowInfo> {
    foreground().map(|(w, _)| w.info(true))
}

fn foreground() -> Option<(ScreenWindow, Option<Element>)> {
    let mut windows: Vec<_> = on_screen().into_iter().filter(|w| is_app_layer(w.layer)).collect();
    let pid = ax::focused_app_pid()
        .or_else(|| windows.iter().find(|w| w.layer == 0).map(|w| w.pid))?;
    let focused = (pid != own_pid()).then(|| ax::app(pid)).and_then(|app| {
        ax::element(&app, "AXFocusedWindow").or_else(|| ax::element(&app, "AXMainWindow"))
    });
    let id = focused.as_deref().and_then(ax::window_id);
    let at = id
        .and_then(|id| windows.iter().position(|w| w.id == id))
        .or_else(|| windows.iter().position(|w| w.pid == pid && w.rect.width() > 40))?;
    let mut win = windows.swap_remove(at);
    let focused = focused.filter(|_| id == Some(win.id));
    if let Some(title) = focused.as_deref().and_then(|el| ax::text(el, "AXTitle")) {
        win.title = title;
    }
    Some((win, focused))
}

fn front_app_name() -> Option<String> {
    let pid = ax::focused_app_pid().filter(|pid| *pid != own_pid())?;
    ax::text(&ax::app(pid), "AXTitle")
}

/// `None` is the foreground window.
fn target(hwnd: Option<isize>) -> Option<(ScreenWindow, Option<Element>)> {
    let win = match hwnd {
        Some(id) => find_window(id)?,
        // Typing a task into the companion focuses it, but the task is about the app behind it.
        None if ax::focused_app_pid() == Some(own_pid()) => on_screen()
            .into_iter()
            .find(|w| w.layer == 0 && w.pid != own_pid() && w.rect.width() > 40)?,
        None => return foreground(),
    };
    let el = element_of(&win);
    Some((win, el))
}

/// Accessibility element of a window, for focus, move and close actions.
pub fn window_element(hwnd: isize) -> Option<Element> {
    element_of(&find_window(hwnd)?)
}

fn element_of(win: &ScreenWindow) -> Option<Element> {
    if win.pid == own_pid() {
        return None;
    }
    let app = ax::app(win.pid);
    ax::elements(&app, "AXWindows").into_iter().find(|w| ax::window_id(w) == Some(win.id))
}

pub fn window_info(hwnd: isize) -> Option<WindowInfo> {
    find_window(hwnd).map(|w| w.info(false))
}

pub fn window_pid(hwnd: isize) -> Option<i32> {
    find_window(hwnd).map(|w| w.pid)
}

/// Where a press at a point lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// On no app window or open menu: the Desktop, the Dock or the menu bar.
    Outside,
    /// On a window of Titan, in this process or another one. It holds the answers to our questions.
    Own(isize),
    Window { id: isize, pid: i32 },
}

/// Reads the list of windows once for all points.
pub fn landings(points: &[(i32, i32)]) -> Vec<Landing> {
    let windows = on_screen();
    points
        .iter()
        .map(|&(x, y)| match landing(&windows, x, y, || clicked_window(x, y)) {
            Landing::Own(id) if is_practice_window(id) => {
                Landing::Window { id, pid: window_pid(id).unwrap_or_default() }
            }
            landing => landing,
        })
        .collect()
}

/// `clicked` names the window that the system would click, `0` when it can't tell.
fn landing(windows: &[ScreenWindow], x: i32, y: i32, clicked: impl Fn() -> isize) -> Landing {
    let (own, others): (Vec<_>, Vec<_>) = windows.iter().filter(|w| w.covers(x, y)).partition(|w| w.is_own());
    if !own.is_empty() {
        // Our pointer covers the point too, but lets clicks through to the app below.
        let hit = clicked();
        if hit == 0 || own.iter().any(|w| w.id == hit) {
            return Landing::Own(hit);
        }
    }
    topmost(others, clicked).map_or(Landing::Outside, |(id, pid)| Landing::Window { id, pid })
}

/// What a click at each of these points would reach.
pub fn under(points: &[(i32, i32)]) -> Vec<Under> {
    /// Reading controls takes a moment for each point, and a drawing can have hundreds.
    const READ: usize = 8;
    let landings = landings_without_card(points);
    let attributes = attributes();
    let read = || -> Vec<_> {
        let places = landings.iter().zip(points).take(READ);
        places
            .map(|(landing, &(x, y))| match landing {
                Landing::Window { pid, .. } => controls_at(*pid, x, y, &attributes),
                _ => Vec::new(),
            })
            .collect()
    };
    let mut controls = read();
    if controls.iter().any(|c| !c.is_empty()) {
        // Browsers answer from memory while they ask the page, so only the second answer is current.
        std::thread::sleep(Duration::from_millis(100));
        controls = read();
    }
    controls.resize(points.len(), Vec::new());
    let window = |landing: &Landing| match *landing {
        Landing::Outside => 0,
        Landing::Own(id) | Landing::Window { id, .. } => id,
    };
    landings.iter().zip(controls).map(|(l, controls)| Under { window: window(l), controls }).collect()
}

/// The card with the question may need a moment to leave the screen.
fn landings_without_card(points: &[(i32, i32)]) -> Vec<Landing> {
    let deadline = Instant::now() + Duration::from_millis(400);
    loop {
        let found = landings(points);
        if !found.iter().any(|l| matches!(l, Landing::Own(_))) || Instant::now() >= deadline {
            return found;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Role and name of the control at a point and of those around it, innermost first.
fn controls_at(pid: i32, x: i32, y: i32, attributes: &CFArray) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut next = ax::element_at(&ax::app(pid), x, y);
    while let Some(el) = next.filter(|_| found.len() < 12) {
        let Some(raw) = Raw::read(&el, attributes) else { break };
        // A page or window changes its title on its own, for example to count new messages.
        if matches!(raw.role.as_str(), "AXWebArea" | "AXWindow" | "AXApplication") {
            break;
        }
        let role = short_role(&raw.role, &raw.subrole);
        found.push((role.to_string(), node_name(&el, &raw, role)));
        next = ax::element(&el, "AXParent");
    }
    found
}

/// The window of `buadive sandbox-window`, which our own test presses. It has no say over anything.
fn is_practice_window(id: isize) -> bool {
    find_window(id)
        .and_then(|win| ax::text(&*element_of(&win)?, "AXTitle"))
        .is_some_and(|title| title == "BUADive Sandbox Target")
}

/// `(window, pid)` of the topmost app window or open menu at a point, ignoring our own overlays.
pub fn window_at(x: i32, y: i32) -> Option<(isize, i32)> {
    let windows = on_screen();
    let under = windows.iter().filter(|w| w.pid != own_pid() && w.covers(x, y)).collect();
    topmost(under, || clicked_window(x, y))
}

fn topmost(mut under: Vec<&ScreenWindow>, clicked: impl Fn() -> isize) -> Option<(isize, i32)> {
    const POPUP_MENU_LAYER: i32 = 101;
    under.retain(|w| is_app_layer(w.layer) || w.layer == POPUP_MENU_LAYER);
    let top = *under.first()?;
    if under.iter().all(|w| w.pid == top.pid) {
        return Some((top.id, top.pid));
    }
    // A screen dimmer or drawing tool may cover the point and still let clicks through.
    let hit = clicked();
    let window = under.into_iter().find(|w| w.id == hit).unwrap_or(top);
    Some((window.id, window.pid))
}

/// The window a click at a global point would land on, `0` when the system names none.
fn clicked_window(x: i32, y: i32) -> isize {
    // AppKit counts from the bottom of the main display. Aim for the middle of the point.
    let main_height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let point = NSPoint::new(x as f64 + 0.5, main_height - y as f64 - 0.5);
    // Only asks the window server. Waiting for the main thread here could deadlock a blocked caller.
    let mtm = unsafe { MainThreadMarker::new_unchecked() };
    NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(point, 0, mtm)
}

/// On-screen windows, front to back. Minimized windows are absent: launching their app restores them.
pub fn enumerate_visible_windows() -> Vec<WindowInfo> {
    let front = foreground().map(|(w, _)| w.id);
    let mut seen = HashSet::new();
    on_screen()
        .into_iter()
        .filter(|w| {
            w.pid != own_pid()
                && is_app_layer(w.layer)
                && w.rect.width() >= 60
                && w.rect.height() >= 40
                // Apps keep untitled helper windows. Show only the first window without a title.
                && (seen.insert(w.pid) || !w.title.is_empty())
        })
        .map(|w| {
            let is_front = front == Some(w.id);
            w.info(is_front)
        })
        .filter(|w| !super::is_self_window(w))
        .collect()
}

pub(super) struct Backend {
    elements: HashMap<String, (Element, Rect)>,
    woken: HashSet<i32>,
    attributes: CFRetained<CFArray>,
}

/// Order must match `Raw::read`.
const ATTRIBUTES: [&str; 13] = [
    "AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize",
    "AXEnabled", "AXFocused", "AXIdentifier", "AXSelected", "AXExpanded", "AXHelp",
];

fn attributes() -> CFRetained<CFArray> {
    let names = ATTRIBUTES.map(CFString::from_static_str);
    let names = CFArray::<CFString>::from_retained_objects(&names);
    unsafe { CFRetained::cast_unchecked(names) }
}

#[derive(Default)]
struct Raw {
    role: String,
    subrole: String,
    title: String,
    description: String,
    value: Option<CFRetained<CFType>>,
    rect: Option<Rect>,
    enabled: bool,
    focused: bool,
    identifier: String,
    selected: Option<bool>,
    expanded: Option<bool>,
    help: String,
    /// Read for text and combo boxes only.
    placeholder: String,
}

impl Raw {
    fn read(el: &AXUIElement, attributes: &CFArray) -> Option<Self> {
        let v = ax::get_many(el, attributes);
        if v.len() != ATTRIBUTES.len() {
            return None;
        }
        let string = |i: usize| ax::as_text(&v[i]).unwrap_or_default();
        let boolean = |i: usize| v[i].downcast_ref::<CFBoolean>().map(CFBoolean::as_bool);
        let mut raw = Self {
            role: string(0),
            subrole: string(1),
            title: string(2),
            description: string(3),
            rect: ax::as_point(&v[5]).zip(ax::as_size(&v[6])).map(|(p, s)| ax::rect(p, s)),
            enabled: boolean(7).unwrap_or(true),
            focused: boolean(8).unwrap_or(false),
            identifier: Some(string(9)).filter(|s| !s.starts_with("_NS:")).unwrap_or_default(),
            selected: boolean(10),
            expanded: boolean(11),
            help: string(12),
            placeholder: String::new(),
            value: Some(v[4].clone()),
        };
        if matches!(short_role(&raw.role, &raw.subrole), "edit" | "combo") {
            raw.placeholder = ax::text(el, "AXPlaceholderValue").unwrap_or_default();
        }
        Some(raw)
    }

    fn text(&self) -> Option<String> {
        self.value.as_deref().and_then(ax::as_text)
    }

    fn number(&self) -> Option<f64> {
        let v = self.value.as_ref()?;
        v.downcast_ref::<CFNumber>()
            .and_then(|n| n.as_f64())
            .or_else(|| v.downcast_ref::<CFBoolean>().map(|b| b.as_bool() as u8 as f64))
    }

    /// A sheet, or a dialog inside a web page.
    fn is_dialog(&self) -> bool {
        self.role == "AXSheet"
            || matches!(
                self.subrole.as_str(),
                "AXDialog" | "AXSystemDialog" | "AXApplicationDialog" | "AXApplicationAlertDialog"
            )
    }

    /// Goes by the label too, because a "show password" switch turns the box into a plain one.
    fn is_protected(&self, role: &str, name: &str) -> bool {
        self.subrole == "AXSecureTextField"
            || (role == "edit"
                && [name, self.identifier.as_str(), self.placeholder.as_str()]
                    .iter()
                    .any(|label| label.to_lowercase().contains("password")))
    }
}

fn short_role(role: &str, subrole: &str) -> &'static str {
    match (role, subrole) {
        (_, "AXTabButton") => "tab",
        (_, "AXSwitch" | "AXToggle") => "chk",
        ("AXButton" | "AXMenuButton" | "AXDisclosureTriangle" | "AXColorWell", _) => "btn",
        ("AXTextField" | "AXTextArea" | "AXSearchField", _) => "edit",
        ("AXComboBox" | "AXPopUpButton", _) => "combo",
        ("AXLink", _) => "link",
        ("AXCheckBox", _) => "chk",
        ("AXRadioButton", _) => "rad",
        ("AXTabGroup", _) => "tab",
        ("AXMenuBar" | "AXMenuBarItem" | "AXMenu" | "AXMenuItem", _) => "menu",
        ("AXList" | "AXTable" | "AXGrid", _) => "list",
        ("AXOutline", _) => "tree",
        ("AXRow" | "AXCell", _) => "item",
        ("AXStaticText" | "AXHeading", _) => "text",
        ("AXImage", _) => "img",
        ("AXWebArea", _) => "doc",
        ("AXSlider" | "AXIncrementor" | "AXScrollBar", _) => "slider",
        ("AXWindow" | "AXSheet" | "AXDrawer", _) => "win",
        ("AXScrollArea" | "AXSplitGroup" | "AXLayoutArea", _) => "pane",
        ("AXGroup" | "AXRadioGroup", _) => "group",
        ("AXToolbar", _) => "toolbar",
        _ => "custom",
    }
}

/// Short role for the names a targeted query may use.
fn query_role(role: &str) -> Option<&'static str> {
    Some(match role.trim().to_ascii_lowercase().as_str() {
        "btn" | "button" => "btn",
        "edit" | "input" | "composer" => "edit",
        "combo" | "combobox" => "combo",
        "link" | "hyperlink" => "link",
        "chk" | "checkbox" => "chk",
        "rad" | "radio" => "rad",
        "tab" | "tabitem" => "tab",
        "menu" | "menuitem" => "menu",
        "item" | "listitem" => "item",
        "doc" | "document" => "doc",
        "text" => "text",
        "slider" => "slider",
        _ => return None,
    })
}

fn intersect(a: Rect, b: Rect) -> Rect {
    Rect {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

fn clean_number(n: f64) -> String {
    if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.2}") }
}

/// Label of a row, link, button or dialog that only its text children carry. Table cells are text
/// fields, but in a dialog those hold what the user typed.
fn first_text(el: &AXUIElement, depth: usize, with_fields: bool) -> Option<String> {
    for child in ax::elements_capped(el, "AXChildren", 8) {
        let own = match ax::text(&child, "AXRole").as_deref() {
            Some("AXStaticText") => ax::text(&child, "AXValue"),
            Some("AXTextField") if with_fields => ax::text(&child, "AXValue"),
            Some("AXImage" | "AXHeading") => {
                ax::text(&child, "AXTitle").or_else(|| ax::text(&child, "AXDescription"))
            }
            _ => None,
        };
        let deeper = || (depth > 0).then(|| first_text(&child, depth - 1, with_fields)).flatten();
        if let Some(found) = own.or_else(deeper) {
            return Some(found);
        }
    }
    None
}

/// The snapshot and the check before a click both name controls here, so the two always agree.
fn node_name(el: &AXUIElement, raw: &Raw, role: &str) -> String {
    let label = if raw.title.is_empty() { &raw.description } else { &raw.title };
    if !label.is_empty() {
        return label.clone();
    }
    match role {
        "text" => raw.text(),
        "btn" | "link" | "item" | "menu" | "tab" | "chk" | "rad" => {
            first_text(el, 2, true).or_else(|| Some(raw.help.clone()))
        }
        "edit" | "combo" => Some(raw.placeholder.clone()).filter(|p| !p.is_empty()).or_else(|| {
            ax::element(el, "AXTitleUIElement").and_then(|label| ax::text(&label, "AXValue"))
        }),
        _ if raw.is_dialog() => first_text(el, 2, false),
        _ => None,
    }
    .unwrap_or_default()
}

/// Compares a freshly read element with the node the click was planned on.
fn verify(
    el: &AXUIElement,
    raw: &Raw,
    expected_role: &str,
    expected_name: &str,
    expected_rect: Rect,
) -> TargetVerification {
    let role = short_role(&raw.role, &raw.subrole);
    let name = node_name(el, raw, role);
    let rect = raw.rect.unwrap_or_default();
    verify_live_target(
        expected_role,
        expected_name,
        expected_rect,
        role,
        &name,
        rect,
        raw.enabled,
        rect.is_empty(),
        raw.is_protected(role, &name),
    )
}

fn describe(el: &AXUIElement, raw: &Raw, id: usize) -> (UiNode, bool) {
    let role = short_role(&raw.role, &raw.subrole);
    let name = node_name(el, raw, role);
    let secure = raw.is_protected(role, &name);
    let value = match role {
        "slider" => raw.number().map(clean_number),
        // Pages and links carry their address, as on Windows.
        "doc" | "link" => ax::get(el, "AXURL").and_then(|url| ax::as_url(&url)).or_else(|| raw.text()),
        "text" => raw.text().filter(|text| *text != name),
        _ if secure => None,
        _ => raw.text(),
    };

    let mut actions = match role {
        "btn" | "link" | "menu" | "combo" => vec![UiAction::Invoke],
        "chk" => vec![UiAction::Invoke, UiAction::Toggle],
        "rad" | "tab" if raw.role != "AXTabGroup" => vec![UiAction::Invoke, UiAction::Select],
        "item" => vec![UiAction::Select],
        "edit" => vec![UiAction::Value],
        // Web pages put click handlers on named groups, images and text.
        "group" | "img" | "custom" if !name.is_empty() && has_press(el) => vec![UiAction::Invoke],
        _ => Vec::new(),
    };
    if role == "combo" && raw.role == "AXComboBox" {
        actions.push(UiAction::Value);
    }
    if raw.expanded.is_some() || raw.role == "AXDisclosureTriangle" {
        actions.push(UiAction::Expand);
    }

    let mut states = Vec::new();
    if !raw.enabled {
        states.push("disabled");
    }
    if role == "chk" {
        states.push(if raw.number().is_some_and(|n| n >= 1.0) { "checked" } else { "unchecked" });
    }
    let is_on = matches!(role, "rad" | "tab") && raw.number().is_some_and(|n| n >= 1.0);
    if raw.selected == Some(true) || is_on {
        states.push("selected");
    }
    if let Some(open) = raw.expanded {
        states.push(if open { "expanded" } else { "collapsed" });
    }

    let layer = if matches!(raw.role.as_str(), "AXMenu" | "AXMenuItem") {
        Some(UiLayer::Menu)
    } else if raw.is_dialog() {
        Some(UiLayer::Dialog)
    } else {
        None
    };

    let node = UiNode {
        id: format!("e{id}"),
        role: role.to_string(),
        name,
        automation_id: raw.identifier.clone(),
        value,
        state: (!states.is_empty()).then(|| states.join(",")),
        rect: raw.rect.unwrap_or_default(),
        actions,
        has_focus: raw.focused,
        is_enabled: raw.enabled,
        layer,
        help: Some(raw.help.clone()).filter(|help| !help.is_empty()),
        is_protected: secure,
        runtime_id: Vec::new(),
        ..Default::default()
    };
    let named = !node.name.is_empty();
    (node, named)
}

fn has_press(el: &AXUIElement) -> bool {
    let mut out: *const CFArray = std::ptr::null();
    if unsafe { el.copy_action_names((&mut out).into()) } != AXError::Success {
        return false;
    }
    let Some(names) = std::ptr::NonNull::new(out.cast_mut()) else { return false };
    let names = unsafe { CFRetained::cast_unchecked::<CFArray<CFString>>(CFRetained::from_raw(names)) };
    names.iter().any(|n| n.to_string() == "AXPress")
}

struct Walk<'a> {
    attributes: &'a CFArray,
    elements: &'a mut HashMap<String, (Element, Rect)>,
    nodes: Vec<UiNode>,
    /// `None` keeps every node worth showing.
    filter: Option<NodeFilter>,
    /// Menus and popovers already listed. They are reachable in more than one way.
    overlays: Vec<Element>,
    max_nodes: usize,
    visited: usize,
    deadline: Instant,
}

impl Walk<'_> {
    fn exhausted(&self) -> bool {
        self.nodes.len() >= self.max_nodes
            || self.visited >= MAX_VISITED
            || Instant::now() >= self.deadline
    }

    fn admit(&mut self, node: &UiNode) -> bool {
        self.filter.as_mut().is_none_or(|f| f.admit(node, &self.nodes))
    }

    fn visit(&mut self, el: Element, clip: Rect, in_web: bool, depth: usize) {
        if depth > 60 || self.exhausted() {
            return;
        }
        self.visited += 1;
        let Some(raw) = Raw::read(&el, self.attributes) else { return };
        let mut clip = clip;
        match raw.role.as_str() {
            // Says how far a page is scrolled, and would use up the node budget.
            "AXScrollBar" => return,
            "AXMenu" | "AXPopover" if self.overlays.contains(&el) => return,
            "AXMenu" | "AXPopover" => {
                self.overlays.push(el.clone());
                // Both may extend past their window. A popover has contents that scroll.
                clip = raw.rect.filter(|_| raw.role == "AXPopover").unwrap_or_default();
            }
            _ => {}
        }
        let visible = raw.rect.filter(|r| r.width() >= 2 && r.height() >= 2);
        if visible.is_some_and(|r| !rect_intersects_viewport(&r, &clip)) {
            return;
        }

        let mut leaf = matches!(
            raw.role.as_str(),
            "AXStaticText" | "AXImage" | "AXSlider" | "AXValueIndicator"
        );
        if let Some(rect) = visible {
            let (node, named) = describe(&el, &raw, self.nodes.len() + 1);
            // Children of a labelled control only repeat its label. Web rows hold real controls.
            leaf |= named
                && match node.role.as_str() {
                    "btn" | "link" | "chk" | "rad" | "tab" => true,
                    "item" => !in_web,
                    _ => false,
                };
            leaf |= node.role == "edit";
            if is_worth_showing(&node) && self.admit(&node) {
                self.elements.insert(node.id.clone(), (el.clone(), rect));
                self.nodes.push(node);
            }
            if matches!(raw.role.as_str(), "AXScrollArea" | "AXWebArea") && !clip.is_empty() {
                clip = intersect(clip, rect);
            }
        }
        if leaf {
            return;
        }
        let in_web = in_web || raw.role == "AXWebArea";
        for child in children(&el, &raw.role) {
            self.visit(child, clip, in_web, depth + 1);
        }
    }

    fn visit_menu_bar(&mut self, app: &AXUIElement, open_only: bool) {
        let Some(bar) = ax::element(app, "AXMenuBar") else { return };
        // The first entry is the system-wide Apple menu.
        for item in ax::elements_capped(&bar, "AXChildren", 24).into_iter().skip(1) {
            let open = ax::flag(&item, "AXSelected") == Some(true);
            if open_only == open {
                if open {
                    self.visit(item, Rect::default(), false, 0);
                } else {
                    self.push_closed_menu(item);
                }
            }
        }
    }

    /// Lists a closed menu by title only. Its items exist but are not on screen.
    fn push_closed_menu(&mut self, item: Element) {
        if self.exhausted() {
            return;
        }
        let Some(raw) = Raw::read(&item, self.attributes) else { return };
        let Some(rect) = raw.rect.filter(|r| !r.is_empty()) else { return };
        let (node, _) = describe(&item, &raw, self.nodes.len() + 1);
        if !node.name.is_empty() && self.admit(&node) {
            self.elements.insert(node.id.clone(), (item, rect));
            self.nodes.push(node);
        }
    }

    /// On a long page the box being typed in may sit past the walk's limits.
    fn add_focused(&mut self, app: &AXUIElement, win: &ScreenWindow) {
        let front = ax::element(app, "AXFocusedWindow").and_then(|w| ax::window_id(&w));
        if front.is_some_and(|id| id != win.id) {
            return;
        }
        let Some(el) = ax::element(app, "AXFocusedUIElement") else { return };
        if self.elements.values().any(|(known, _)| *known == el) {
            return;
        }
        let Some(raw) = Raw::read(&el, self.attributes) else { return };
        let in_view = |r: &Rect| r.width() >= 2 && r.height() >= 2 && rect_intersects_viewport(r, &win.rect);
        let Some(rect) = raw.rect.filter(in_view) else { return };
        let (mut node, _) = describe(&el, &raw, 0);
        node.has_focus = true;
        if !node.is_interactive() || !is_worth_showing(&node) {
            return;
        }
        // It matters more than the last control of a full list.
        self.nodes.truncate(self.max_nodes.saturating_sub(1));
        node.id = format!("e{}", self.nodes.len() + 1);
        self.elements.insert(node.id.clone(), (el, rect));
        self.nodes.push(node);
    }
}

/// Open menus and popovers of an app. Each is a window of its own in front of the app's window, while
/// its place in the accessibility tree may be under a control the walk does not descend into.
fn open_overlays(app: &AXUIElement, win: &ScreenWindow) -> Vec<Element> {
    on_screen()
        .into_iter()
        .take_while(|w| w.id != win.id)
        .filter(|w| w.pid == win.pid)
        .take(6)
        .filter_map(|w| {
            let (x, y) = w.rect.center();
            enclosing_overlay(ax::element_at(app, x, y)?)
        })
        .collect()
}

/// The outermost menu or popover around an element.
fn enclosing_overlay(el: Element) -> Option<Element> {
    let mut found = None;
    let mut next = Some(el);
    for _ in 0..24 {
        let Some(el) = next else { break };
        next = ax::element(&el, "AXParent");
        match ax::text(&el, "AXRole").as_deref() {
            Some("AXMenu" | "AXPopover") => found = Some(el),
            // `visit_menu_bar` lists these.
            Some("AXMenuBar" | "AXMenuBarItem") => return None,
            Some("AXWindow" | "AXApplication") | None => break,
            _ => {}
        }
    }
    found
}

/// Whether a browser window already exposes the contents of its page.
fn has_page(el: &AXUIElement, depth: usize, deadline: Instant) -> bool {
    for child in ax::elements_capped(el, "AXChildren", 40) {
        if depth > 12 || Instant::now() >= deadline {
            return false;
        }
        let found = match ax::text(&child, "AXRole").as_deref() {
            Some("AXWebArea") => !ax::elements_capped(&child, "AXChildren", 1).is_empty(),
            Some("AXGroup" | "AXSplitGroup" | "AXScrollArea") => has_page(&child, depth + 1, deadline),
            _ => false,
        };
        if found {
            return true;
        }
    }
    false
}

fn children(el: &AXUIElement, role: &str) -> Vec<Element> {
    let visible = match role {
        "AXTable" | "AXOutline" => ax::elements(el, "AXVisibleRows"),
        "AXList" | "AXGrid" => ax::elements(el, "AXVisibleChildren"),
        _ => Vec::new(),
    };
    if visible.is_empty() { ax::elements_capped(el, "AXChildren", 400) } else { visible }
}

impl Backend {
    pub fn new() -> Result<Self> {
        Ok(Self { elements: HashMap::new(), woken: HashSet::new(), attributes: attributes() })
    }

    /// Chromium and Electron build their accessibility tree only after a client asks for it.
    fn wake(&mut self, app: &AXUIElement, pid: i32, process_name: &str, window: Option<&AXUIElement>) {
        if self.woken.len() > 64 {
            self.woken.clear();
        }
        if !self.woken.insert(pid) {
            return;
        }
        let electron = ax::set_flag(app, "AXManualAccessibility", true);
        let chromium = is_browser_process(process_name)
            && !matches!(process_name, "Safari" | "Firefox" | "Orion" | "Zen")
            && ax::set_flag(app, "AXEnhancedUserInterface", true);
        if electron || chromium {
            let deadline = Instant::now() + WAKE_BUDGET;
            std::thread::sleep(Duration::from_millis(250));
            // A large page takes longer. Without the wait, the first snapshot shows only toolbars.
            while window.is_some_and(|w| !has_page(w, 0, deadline)) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// `None` captures the foreground window. `observe_only` leaves the ID bindings untouched.
    pub fn snapshot(&mut self, hwnd: Option<isize>, max_nodes: usize, observe_only: bool) -> Result<UiSnapshot> {
        let start = Instant::now();
        if !ax::trusted() {
            bail!(ax::ACCESS_HELP);
        }
        let open_windows = enumerate_visible_windows();
        let target = target(hwnd);
        let done = |window, browser_tabs, nodes: Vec<UiNode>| UiSnapshot {
            window,
            open_windows,
            browser_tabs,
            is_sparse: nodes.iter().filter(|n| n.is_interactive()).count() < 3,
            nodes,
            captured_ms: start.elapsed().as_millis() as u64,
            ..Default::default()
        };
        let Some((mut win, element)) = target else {
            // The Desktop has no window, but what an action does there still depends on the app.
            let process_name = hwnd.is_none().then(front_app_name).flatten().unwrap_or_default();
            return Ok(done(WindowInfo { process_name, ..Default::default() }, Vec::new(), Vec::new()));
        };
        if is_zero_uia_gpu_process(&win.owner) || win.pid == own_pid() {
            return Ok(done(win.info(true), Vec::new(), Vec::new()));
        }

        let app = ax::app(win.pid);
        self.wake(&app, win.pid, &win.owner, element.as_deref());
        if let Some(title) = element.as_deref().and_then(|el| ax::text(el, "AXTitle")) {
            win.title = title;
        }

        let mut scratch = HashMap::new();
        let elements = if observe_only { &mut scratch } else { &mut self.elements };
        elements.clear();
        let mut walk = Walk {
            attributes: &self.attributes,
            elements,
            nodes: Vec::new(),
            filter: Some(NodeFilter::new(max_nodes)),
            overlays: Vec::new(),
            max_nodes,
            visited: 0,
            deadline: Instant::now() + WALK_BUDGET,
        };
        for overlay in open_overlays(&app, &win) {
            walk.visit(overlay, Rect::default(), false, 0);
        }
        walk.visit_menu_bar(&app, true);
        if let Some(el) = &element {
            for child in children(el, "AXWindow") {
                walk.visit(child, win.rect, false, 0);
            }
        }
        walk.visit_menu_bar(&app, false);
        walk.add_focused(&app, &win);
        let nodes = walk.nodes;

        let tabs = match &element {
            Some(el) if is_browser_process(&win.owner) => {
                browser_tabs(el, win.id, &win.owner).into_iter().map(|(tab, _)| tab).collect()
            }
            _ => Vec::new(),
        };
        Ok(done(win.info(true), tabs, nodes))
    }

    pub fn query_focused(&mut self) -> Result<Option<UiNode>> {
        if !ax::trusted() {
            bail!(ax::ACCESS_HELP);
        }
        let focused = ax::focused_app_pid()
            .filter(|pid| *pid != own_pid())
            .and_then(|pid| ax::element(&ax::app(pid), "AXFocusedUIElement"));
        let Some(el) = focused else { return Ok(None) };
        let Some(raw) = Raw::read(&el, &self.attributes) else { return Ok(None) };
        let (mut node, _) = describe(&el, &raw, 0);
        if node.rect.is_empty() {
            return Ok(None);
        }
        node.id = "qf0".into();
        self.elements.insert(node.id.clone(), (el, node.rect));
        Ok(Some(node))
    }

    /// Visible controls of a window (`0` is the foreground one), without the snapshot's node budget.
    fn controls_of(&self, hwnd: isize) -> Result<Vec<(UiNode, Element)>> {
        if !ax::trusted() {
            bail!(ax::ACCESS_HELP);
        }
        Ok(match target(Some(hwnd).filter(|id| *id != 0)) {
            Some((win, Some(el))) if !is_zero_uia_gpu_process(&win.owner) => {
                self.collect(children(&el, "AXWindow"), win.rect)
            }
            _ => Vec::new(),
        })
    }

    fn collect(&self, roots: Vec<Element>, clip: Rect) -> Vec<(UiNode, Element)> {
        let mut elements = HashMap::new();
        let mut walk = Walk {
            attributes: &self.attributes,
            elements: &mut elements,
            nodes: Vec::new(),
            filter: None,
            overlays: Vec::new(),
            max_nodes: MAX_VISITED,
            visited: 0,
            deadline: Instant::now() + WALK_BUDGET,
        };
        for root in roots {
            walk.visit(root, clip, false, 0);
        }
        let nodes = walk.nodes;
        nodes
            .into_iter()
            .filter_map(|node| {
                let (el, _) = elements.remove(&node.id)?;
                Some((node, el))
            })
            .collect()
    }

    /// Gives query results their own IDs, so they never replace the snapshot's.
    fn bind(&mut self, prefix: &str, found: Vec<(UiNode, Element)>, limit: usize) -> Vec<UiNode> {
        let mut out = Vec::new();
        for (mut node, el) in found.into_iter().take(limit.max(1)) {
            node.id = format!("{prefix}{}", out.len() + 1);
            self.elements.insert(node.id.clone(), (el, node.rect));
            out.push(node);
        }
        out
    }

    pub fn query_controls(&mut self, hwnd: isize, roles: &[String], name_hint: Option<&str>, limit: usize) -> Result<Vec<UiNode>> {
        let roles: Vec<_> = roles.iter().filter_map(|r| query_role(r)).collect();
        let hint = name_hint.map(|h| h.trim().to_lowercase()).filter(|h| !h.is_empty());
        let mut found = self.controls_of(hwnd)?;
        found.retain(|(node, _)| {
            (roles.is_empty() || roles.contains(&node.role.as_str()))
                && hint.as_ref().is_none_or(|hint| {
                    node.has_focus
                        || [Some(&node.name), Some(&node.automation_id), node.value.as_ref()]
                            .into_iter()
                            .flatten()
                            .any(|text| text.to_lowercase().contains(hint))
                })
        });
        Ok(self.bind("q", found, limit))
    }

    pub fn query_region(&mut self, hwnd: isize, region: Rect, limit: usize) -> Result<Vec<UiNode>> {
        if region.is_empty() {
            return Ok(Vec::new());
        }
        let mut found = self.controls_of(hwnd)?;
        found.retain(|(node, _)| node.rect.intersects(&region));
        // The innermost control under the point comes first.
        found.sort_by_key(|(node, _)| (!node.is_interactive(), node.rect.area()));
        Ok(self.bind("l", found, limit))
    }

    pub fn expand_subtree(&mut self, id: &str, limit: usize) -> Result<Vec<UiNode>> {
        let (el, _) = self.elements.get(id).ok_or_else(|| anyhow!("element '{id}' not in latest UI snapshot"))?;
        let role = ax::text(el, "AXRole").unwrap_or_default();
        let found = self.collect(children(el, &role), Rect::default());
        Ok(self.bind("s", found, limit))
    }

    fn cached(&self, id: &str) -> Result<(&Element, (i32, i32))> {
        self.elements
            .get(id)
            .map(|(el, rect)| (el, rect.center()))
            .ok_or_else(|| anyhow!("element '{id}' not in latest UI snapshot"))
    }

    pub fn read_text_rows(&self, id: &str) -> Result<Vec<String>> {
        let (root, _) = self.elements.get(id)
            .ok_or_else(|| anyhow!("Text container is no longer available"))?;
        let deadline = Instant::now() + WALK_BUDGET;
        let mut rows = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(el) = stack.pop() {
            if rows.len() >= 640 || Instant::now() >= deadline {
                break;
            }
            if ax::text(&el, "AXRole").as_deref() == Some("AXStaticText") {
                rows.extend(ax::text(&el, "AXValue").filter(|t| t.len() <= 96));
            } else {
                stack.extend(ax::elements_capped(&el, "AXChildren", 640).into_iter().rev());
            }
        }
        Ok(rows)
    }

    pub fn list_browser_tabs(&self, hwnd: isize) -> Result<Vec<BrowserTab>> {
        Ok(self.tabs_of(hwnd)?.into_iter().map(|(tab, _)| tab).collect())
    }

    fn tabs_of(&self, hwnd: isize) -> Result<Vec<(BrowserTab, Element)>> {
        if !ax::trusted() {
            bail!(ax::ACCESS_HELP);
        }
        let Some(win) = find_window(hwnd) else { return Ok(Vec::new()) };
        Ok(element_of(&win).map(|el| browser_tabs(&el, hwnd, &win.owner)).unwrap_or_default())
    }

    pub fn activate_browser_tab(&self, hwnd: isize, queries: &[String]) -> Result<Option<BrowserTab>> {
        let mut best: Option<(usize, BrowserTab, Element)> = None;
        for (tab, el) in self.tabs_of(hwnd)? {
            let score = score_browser_tab_match(&tab.title, queries);
            if score > best.as_ref().map_or(0, |b| b.0) {
                best = Some((score, tab, el));
            }
        }
        let Some((_, tab, el)) = best else { return Ok(None) };
        if tab.is_selected || pressed(&el) {
            return Ok(Some(tab));
        }
        Err(anyhow!("Matched browser tab '{}' but could not activate it", tab.title))
    }

    pub fn invoke(&self, id: &str) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        Ok(match ax::perform(el, "AXPress") {
            AXError::Success => done(true, format!("Invoked {id} via AXPress"), center),
            // A press that opens a modal dialog does not return before the call times out.
            AXError::CannotComplete => done(true, format!("Dispatched {id} via AXPress (dialog/async)"), center),
            _ if ax::set_flag(el, "AXSelected", true) => done(true, format!("Selected {id}"), center),
            _ => done(false, format!("Element {id} has no press action; use coordinate click"), center),
        })
    }

    pub fn set_value(&self, id: &str, value: &str) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        ax::set_flag(el, "AXFocused", true);
        // Some fields accept the call and ignore it, so read the value back.
        let set = ax::set(el, "AXValue", &CFString::from_str(value))
            && ax::text(el, "AXValue").unwrap_or_default() == value.trim();
        Ok(if set {
            done(true, format!("Set value on {id} via AXValue"), center)
        } else {
            done(false, format!("Focused {id} (AXValue unavailable; use keyboard typing)"), center)
        })
    }

    pub fn toggle(&self, id: &str) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        Ok(match pressed(el) {
            true => done(true, format!("Toggled {id}"), center),
            false => done(false, format!("Toggle unavailable on {id}"), center),
        })
    }

    pub fn select(&self, id: &str) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        Ok(match ax::set_flag(el, "AXSelected", true) || pressed(el) {
            true => done(true, format!("Selected {id}"), center),
            false => done(false, format!("Selection unavailable on {id}"), center),
        })
    }

    pub fn expand(&self, id: &str, expand: bool) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        let open = ax::flag(el, "AXExpanded").or_else(|| {
            let value = ax::get(el, "AXValue")?;
            Some(value.downcast_ref::<CFNumber>()?.as_i64()? != 0)
        });
        let ok = open == Some(expand) || ax::set_flag(el, "AXExpanded", expand) || pressed(el);
        let verb = if expand { "Expanded" } else { "Collapsed" };
        Ok(match ok {
            true => done(true, format!("{verb} {id}"), center),
            false => done(false, format!("Expand unavailable on {id}"), center),
        })
    }

    pub fn focus(&self, id: &str) -> Result<UiaActionResult> {
        let (el, center) = self.cached(id)?;
        if !ax::set_flag(el, "AXFocused", true) {
            bail!("Could not focus typing target");
        }
        Ok(done(true, format!("Focused {id}"), center))
    }

    /// Accessibility has no page scroll. The caller falls back to the wheel.
    pub fn scroll(&self, id: &str, _direction: &str) -> Result<UiaActionResult> {
        let (_, center) = self.cached(id)?;
        Ok(done(false, format!("Direct scroll unavailable on {id}"), center))
    }

    pub fn verify_target(
        &self,
        id: &str,
        expected_role: &str,
        expected_name: &str,
        expected_rect: Rect,
    ) -> Result<TargetVerification> {
        let Some((el, _)) = self.elements.get(id) else {
            return Ok(TargetVerification::NotCached);
        };
        let Some(raw) = Raw::read(el, &self.attributes) else {
            return Ok(TargetVerification::StaleTarget {
                reason: format!("element '{id}' is no longer alive in Accessibility"),
            });
        };
        Ok(verify(el, &raw, expected_role, expected_name, expected_rect))
    }

    pub fn foreground_window_info(&self) -> Result<WindowInfo> {
        Ok(foreground_window().unwrap_or_default())
    }
}

fn done(used_pattern: bool, message: String, center: (i32, i32)) -> UiaActionResult {
    UiaActionResult { used_pattern, message, center: Some(center) }
}

fn pressed(el: &AXUIElement) -> bool {
    matches!(ax::perform(el, "AXPress"), AXError::Success | AXError::CannotComplete)
}

/// Tab strip only: page content is skipped, so this stays fast on large pages.
fn browser_tabs(window: &AXUIElement, hwnd: isize, process_name: &str) -> Vec<(BrowserTab, Element)> {
    fn walk(el: &AXUIElement, depth: usize, visited: &mut usize, out: &mut Vec<Element>) {
        if depth > 10 || *visited > 220 || out.len() >= 48 {
            return;
        }
        *visited += 1;
        for child in ax::elements_capped(el, "AXChildren", 80) {
            let role = ax::text(&child, "AXRole").unwrap_or_default();
            if ax::text(&child, "AXSubrole").as_deref() == Some("AXTabButton") {
                out.push(child);
            } else if matches!(
                role.as_str(),
                "AXGroup" | "AXTabGroup" | "AXToolbar" | "AXSplitGroup" | "AXScrollArea" | "AXList" | "AXOutline"
            ) {
                walk(&child, depth + 1, visited, out);
            }
        }
    }
    let mut found = Vec::new();
    walk(window, 0, &mut 0, &mut found);
    found
        .into_iter()
        .filter_map(|el| {
            let title = ax::text(&el, "AXTitle").or_else(|| ax::text(&el, "AXDescription"))?;
            if title.eq_ignore_ascii_case("New Tab") {
                return None;
            }
            let on = ax::get(&el, "AXValue").is_some_and(|v| {
                v.downcast_ref::<CFNumber>().and_then(|n| n.as_i64()) == Some(1)
                    || v.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool)
            });
            let is_selected = on || ax::flag(&el, "AXSelected") == Some(true);
            Some((BrowserTab { title, is_selected, hwnd, process_name: process_name.to_string() }, el))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::CFURL;

    #[test]
    fn roles_map_to_the_names_the_agent_already_knows() {
        for (role, subrole, short) in [
            ("AXButton", "", "btn"),
            ("AXCheckBox", "AXSwitch", "chk"),
            ("AXRadioButton", "AXTabButton", "tab"),
            ("AXTextField", "AXSecureTextField", "edit"),
            ("AXPopUpButton", "", "combo"),
            ("AXWebArea", "", "doc"),
            ("AXSomethingNew", "", "custom"),
        ] {
            assert_eq!(short_role(role, subrole), short, "{role}/{subrole}");
        }
    }

    #[test]
    fn clipping_keeps_negative_coordinates_from_a_display_on_the_left() {
        let window = Rect { left: -1440, top: -200, right: -40, bottom: 700 };
        let scroll = Rect { left: -1300, top: 0, right: 100, bottom: 5000 };
        let clip = intersect(window, scroll);
        assert_eq!(clip, Rect { left: -1300, top: 0, right: -40, bottom: 700 });
        assert!(!rect_intersects_viewport(&Rect { left: 200, top: 10, right: 260, bottom: 40 }, &clip));
    }

    #[test]
    fn exact_browser_names_only() {
        assert!(is_browser_process("Google Chrome") && is_browser_process("Safari"));
        assert!(!is_browser_process("Obsidian") && !is_browser_process("Finder"));
    }

    /// Belongs to no process, so every attribute it is asked for is missing.
    fn no_element() -> Element {
        ax::app(-1)
    }

    fn raw(role: &str, subrole: &str) -> Raw {
        Raw {
            role: role.into(),
            subrole: subrole.into(),
            rect: Some(Rect { left: 10, top: 20, right: 110, bottom: 50 }),
            enabled: true,
            ..Default::default()
        }
    }

    fn value(text: &str) -> Option<CFRetained<CFType>> {
        Some(CFString::from_str(text).into())
    }

    fn verified(raw: &Raw, node: &UiNode) -> TargetVerification {
        verify(&no_element(), raw, &node.role, &node.name, node.rect)
    }

    #[test]
    fn a_control_without_a_title_passes_the_check_before_a_click() {
        let row = Raw { value: value("General"), ..raw("AXStaticText", "") };
        let search = Raw { placeholder: "Search".into(), ..raw("AXTextField", "") };
        let icon = Raw { help: "Bold".into(), ..raw("AXButton", "") };
        for (raw, name) in [(row, "General"), (search, "Search"), (icon, "Bold")] {
            let (node, _) = describe(&no_element(), &raw, 1);
            assert_eq!(node.name, name);
            assert!(matches!(verified(&raw, &node), TargetVerification::Matched { .. }), "{name}");
            let renamed = Raw { title: "Delete".into(), ..raw };
            assert!(matches!(verified(&renamed, &node), TargetVerification::StaleTarget { .. }), "{name}");
        }
    }

    #[test]
    fn a_revealed_password_stays_hidden_however_the_box_is_labelled() {
        let boxes = [
            Raw { title: "Password".into(), ..raw("AXTextField", "") },
            Raw { title: "Secret".into(), placeholder: "Your password".into(), ..raw("AXTextField", "") },
            Raw { identifier: "loginPasswordField".into(), ..raw("AXTextField", "") },
            raw("AXTextField", "AXSecureTextField"),
        ];
        for field in boxes {
            let field = Raw { value: value("hunter2"), ..field };
            let (node, _) = describe(&no_element(), &field, 1);
            assert!(node.is_protected && node.value.is_none(), "{node:?}");
            assert!(matches!(verified(&field, &node), TargetVerification::ProtectedField { .. }));
        }
        let email = Raw { title: "Email".into(), value: value("a@example.com"), ..raw("AXTextField", "") };
        let (node, _) = describe(&no_element(), &email, 1);
        assert_eq!((node.is_protected, node.value.as_deref()), (false, Some("a@example.com")));
    }

    #[test]
    fn a_tooltip_is_kept_next_to_a_real_name() {
        let button = Raw { title: "B".into(), help: "Bold".into(), ..raw("AXButton", "") };
        let (node, _) = describe(&no_element(), &button, 1);
        assert_eq!((node.name.as_str(), node.help.as_deref()), ("B", Some("Bold")));
    }

    #[test]
    fn sheets_and_web_dialogs_are_dialogs() {
        for (role, subrole, dialog) in [
            ("AXSheet", "", true),
            ("AXGroup", "AXApplicationDialog", true),
            ("AXGroup", "AXApplicationAlertDialog", true),
            ("AXGroup", "", false),
        ] {
            let (node, _) = describe(&no_element(), &raw(role, subrole), 1);
            assert_eq!(node.layer == Some(UiLayer::Dialog), dialog, "{role}/{subrole}");
            assert_eq!(is_worth_showing(&node), dialog, "{role}/{subrole}");
        }
    }

    #[test]
    fn an_address_is_read_from_a_url_and_nothing_else() {
        let page = "https://www.youtube.com/watch?v=1";
        let url = CFURL::from_string(None, &CFString::from_str(page), None).unwrap();
        assert_eq!(ax::as_url(&url).as_deref(), Some(page));
        assert_eq!(ax::as_url(&CFString::from_str(page)), None);
    }

    fn window(id: isize, pid: i32, layer: i32, owner: &str) -> ScreenWindow {
        let rect = Rect { left: 0, top: 0, right: 800, bottom: 600 };
        ScreenWindow { id, pid, layer, owner: owner.into(), title: String::new(), rect }
    }

    #[test]
    fn a_press_on_any_window_of_bua_dive_is_noticed() {
        let app = window(1, 70_001, 0, "Finder");
        let below = Landing::Window { id: 1, pid: 70_001 };
        // Its main window and its question, notch or pointer, seen from the app and from the MCP server.
        for own in [
            window(9, 70_009, 0, "Titan"), window(9, 70_009, 1000, "buadive"),
            window(9, own_pid(), 0, "test"), window(9, own_pid(), 1000, "test"),
        ] {
            let windows = [own, window(1, 70_001, 0, "Finder")];
            assert_eq!(landing(&windows, 40, 40, || 9), Landing::Own(9));
            // Clicks go through the pointer, and through the empty parts of the notch.
            assert_eq!(landing(&windows, 40, 40, || 1), below);
            // Nobody knows, so nothing is pressed.
            assert_eq!(landing(&windows, 40, 40, || 0), Landing::Own(0));
            assert_eq!(landing(&windows, 900, 40, || 9), Landing::Outside);
        }
        let ask_nobody = || -> isize { panic!("an ordinary click needs no second lookup") };
        assert_eq!(landing(&[app], 40, 40, ask_nobody), below);
        assert_eq!(landing(&[window(2, 70_002, 20, "Dock")], 40, 40, ask_nobody), Landing::Outside);
    }

    #[test]
    fn a_press_lands_in_the_window_that_takes_it() {
        let windows = [window(3, 70_003, 5, "Dimmer"), window(2, 70_001, 101, "Finder"), window(1, 70_001, 0, "Finder")];
        assert_eq!(landing(&windows, 40, 40, || 2), Landing::Window { id: 2, pid: 70_001 });
        assert_eq!(landing(&windows, 40, 40, || 0), Landing::Window { id: 3, pid: 70_003 });
        assert_eq!(landing(&windows[1..], 40, 40, || 0), Landing::Window { id: 2, pid: 70_001 });
    }

    #[test]
    fn missing_permission_is_an_error_not_an_empty_screen() {
        if !ax::trusted() {
            let err = Backend::new().unwrap().snapshot(None, 50, false).unwrap_err();
            assert!(err.to_string().contains("Accessibility"));
        }
    }
}
