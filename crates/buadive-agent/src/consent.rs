//! Which actions need the user's approval, judged by the control they will really hit.
//!
//! The planner prefers short IDs (`{"id":"e5"}`) and may also send coordinates or a badge number,
//! so its arguments often say nothing about the button behind them. This looks the target up the
//! same way `ToolExecutor` does and checks the label on screen instead.

use crate::executor::{drag_drop_source, extract_hotkey_string, parse_drag_request, parse_draw_strokes_args};
use crate::harness::is_canvas_app_snap;
use buadive_cursor::{is_refused_link, AppCatalog, SomCandidate};
use buadive_providers::{is_consequential_label, is_message_field};
use buadive_uia::{UiNode, UiSnapshot};
use serde_json::Value;
use std::path::Path;

/// Shown when the control has no readable label, so nobody can tell what the click does.
const UNLABELED: &str = "unlabeled control";

/// Apps where Enter runs what was typed.
const TERMINALS: &[&str] = &[
    "terminal", "iterm", "iterm2", "ghostty", "warp", "kitty", "alacritty", "wezterm", "wezterm-gui", "hyper",
    "windowsterminal", "cmd", "powershell", "pwsh",
];

/// File types that run or install something as soon as they are opened.
const RUNNABLE: &[&str] = &[
    "command", "tool", "sh", "bash", "zsh", "scpt", "scptd", "applescript", "workflow", "terminal", "jar",
    "pkg", "mpkg", "dmg",
];

/// Searches and documents stay far below this. A longer address can carry private text to its site.
const LONG_URL: usize = 300;

/// The label to show in the approval dialog, or `None` when the action may run without asking.
/// `number` is the badge that `args["number"]` points to, if it is still active.
pub(crate) fn approval_label(
    tool: &str,
    args: &Value,
    snap: Option<&UiSnapshot>,
    number: Option<&SomCandidate>,
) -> Option<String> {
    let arg = |keys: &[&str]| keys.iter().find_map(|k| args[*k].as_str()).map(str::trim).filter(|v| !v.is_empty());
    // An address that is refused anyway needs no answer.
    let address = |keys: &[&str]| arg(keys).filter(|url| !is_refused_link(url)).and_then(risky_url);
    match tool {
        // An expired badge is an error in the executor, so there is nothing to approve.
        "click_number" => finder_click(args, snap, number)
            .or_else(|| number.and_then(|c| risk(&c.role, &[&c.name], false).or_else(|| posts_draft(&c.name, snap)))),
        // The last three fall back to a plain click when the control lacks the pattern.
        "click" | "select" | "toggle" | "expand" => {
            finder_click(args, snap, number).or_else(|| click_label(args, snap, number))
        }
        "drag" => drag_start(tool, args, snap).or_else(|| finder_drag(args, snap)).or_else(|| unobserved(snap)),
        "drag_drop" => drag_start(tool, args, snap).or_else(|| risky_drop(args, snap)).or_else(|| unobserved(snap)),
        "draw_strokes" => drag_start(tool, args, snap).or_else(|| finder_strokes(args, snap)).or_else(|| unobserved(snap)),
        "type_text" => {
            // A line break is typed as Enter.
            let enters = args["press_enter"] == true || has_line_break(args);
            enters.then(|| message_field(args, snap).or_else(|| shell(args, snap))).flatten()
        }
        "clipboard_write" => (args["paste"] == true && has_line_break(args)).then(|| shell(args, snap)).flatten(),
        "open_path" => arg(&["path"]).filter(|p| runs_on_open(p) || holds_secrets(p)).map(str::to_string),
        "clipboard_copy_files" => copied_files(args).into_iter().find(|p| holds_secrets(p)).map(str::to_string),
        "open_url" => address(&["url"]),
        "switch_tab" => address(&["fallback_url", "url"])
            .or_else(|| arg(&["fallback_app", "app"]).and_then(risky_app)),
        "open_app" => {
            let app = arg(&["app"])?;
            match arg(&["args"]) {
                // Opening a web page in a chosen browser is the same as `open_url`.
                Some(extra) if !extra.contains("://") || extra.contains(' ') || risky_url(extra).is_some() => {
                    Some(format!("{app} {extra}"))
                }
                _ => risky_app(app),
            }
        }
        "hotkey" | "press" | "press_key" | "keypress" | "key" | "hold_key" => {
            let keys = extract_hotkey_string(args).to_ascii_lowercase();
            let parts: Vec<&str> = keys.split('+').map(str::trim).filter(|k| !k.is_empty()).collect();
            // The keys go down one after the other, so "enter+shift" presses Enter alone first.
            (0..parts.len()).find_map(|i| key_label(parts[i], &parts[..i], &keys, args, snap))
        }
        _ => None,
    }
}

/// Judges one key of the shortcut `keys`, pressed while the keys in `before` are down.
fn key_label(key: &str, before: &[&str], keys: &str, args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let held = |names: &[&str]| before.iter().any(|p| names.contains(p));
    let cmd = held(&["cmd", "command", "win", "super", "meta", "lwin"]);
    let alt = held(&["alt", "option", "opt", "menu"]);
    let ctrl = held(&["ctrl", "control"]);
    let shift = held(&["shift"]);
    // Other keys, such as Fn, do not change what Enter does.
    let plain = !(cmd || alt || ctrl || shift);
    let front = |app: &str| snap.is_some_and(|s| s.window.process_name.eq_ignore_ascii_case(app));
    let label = match key {
        "enter" | "return" if cmd || ctrl => Some(keys.to_string()),
        "enter" | "return" if plain => message_field(args, snap).or_else(|| focused_button(snap)),
        "space" if plain => focused_button(snap),
        "delete" | "del" if shift => Some(keys.to_string()),
        // On a Mac both names mean the same key. With Shift it empties the Trash, and in Finder
        // Cmd alone moves the selected files there.
        "delete" | "del" | "backspace" | "bksp" if cmd && (alt || shift || front("Finder")) => Some(keys.to_string()),
        // Sends the open message.
        "d" if cmd && shift && front("Mail") => Some(keys.to_string()),
        // Opens the selected files.
        "o" | "down" if cmd && !shift => finder_opens_selection(snap),
        _ => None,
    };
    let presses = matches!(key, "enter" | "return" | "space");
    // Tab and the arrows move on to a control that is not known yet, or to "Open" in a menu.
    let moved = held(&["tab", "up", "down", "left", "right"]);
    let label = label
        .or_else(|| (presses && moved).then(|| snap?.nodes.iter().find_map(|n| node_risk(n, false))).flatten())
        .or_else(|| presses.then(|| finder_opens(snap, is_selected_file)).flatten());
    // Ctrl+J and Ctrl+M are Enter in a terminal, and a paste may contain line breaks.
    let runs = match key {
        "enter" | "return" => true,
        "v" => cmd || ctrl,
        "j" | "m" => ctrl,
        _ => false,
    };
    label.or_else(|| runs.then(|| shell(args, snap)).flatten())
}

/// The control that a click names by its ID, its name or its badge.
fn named_target<'a>(
    args: &Value, snap: Option<&'a UiSnapshot>, number: Option<&SomCandidate>,
) -> Option<&'a UiNode> {
    let find = |id, name| snap.and_then(|s| s.find_node(id, name));
    find(args["id"].as_str(), args["name"].as_str()).or_else(|| find(Some(&number?.element_id), None))
}

/// Everything at a point that a click could reach.
fn nodes_at(snap: Option<&UiSnapshot>, (x, y): (i32, i32)) -> Vec<&UiNode> {
    snap.map(|s| s.nodes.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|n| (n.is_interactive() || n.role == "text") && n.rect.contains_point(x, y))
        .collect()
}

fn smallest<'a>(nodes: &[&'a UiNode]) -> Option<&'a UiNode> {
    nodes.iter().copied().min_by_key(|n| i64::from(n.rect.width()) * i64::from(n.rect.height()))
}

/// Where this action presses the mouse button, unless it clicks a control that it names.
pub(crate) fn press_points(
    tool: &str, args: &Value, snap: Option<&UiSnapshot>, number: Option<&SomCandidate>,
) -> Vec<(i32, i32)> {
    let point = |x: &str, y: &str| Some((args[x].as_i64()? as i32, args[y].as_i64()? as i32));
    match tool {
        "click" if named_target(args, snap, number).is_none() => {
            point("x", "y").or_else(|| number.map(SomCandidate::center)).into_iter().collect()
        }
        "drag" => parse_drag_request(args, snap).map(|d| (d.fx, d.fy)).into_iter().collect(),
        "drag_drop" => drag_drop_source(args, snap)
            .map(UiNode::center)
            .or_else(|| point("from_x", "from_y"))
            .into_iter()
            .collect(),
        "draw_strokes" => parse_draw_strokes_args(args)
            .map(|strokes| strokes.iter().filter_map(|s| s.first().copied()).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Every place a yes is about: where the button goes down, the control that is clicked by name, and
/// where an approved drop ends.
pub(crate) fn asked_points(
    tool: &str, args: &Value, snap: Option<&UiSnapshot>, number: Option<&SomCandidate>,
) -> Vec<(i32, i32)> {
    let mut points = press_points(tool, args, snap, number);
    match tool {
        "click" | "click_number" | "select" | "toggle" | "expand" if points.is_empty() => {
            let named = named_target(args, snap, number).map(UiNode::center);
            points.extend(named.or_else(|| number.map(SomCandidate::center)));
        }
        "drag_drop" if risky_drop(args, snap).is_some() => {
            points.extend(args["to_x"].as_i64().zip(args["to_y"].as_i64()).map(|(x, y)| (x as i32, y as i32)));
        }
        _ => {}
    }
    points
}

/// The control that a press at this point is judged by.
pub(crate) fn control_at(snap: &UiSnapshot, point: (i32, i32)) -> Option<&UiNode> {
    let under = nodes_at(Some(snap), point);
    let asks = |n: &&UiNode| !is_text_box(n) && node_risk(n, true).or_else(|| posts_draft(&n.name, Some(snap))).is_some();
    under.iter().copied().find(asks).or_else(|| smallest(&under))
}

/// What a press at this point would have to ask about in `now` but did not in `before`.
pub(crate) fn new_question(before: &UiSnapshot, now: &UiSnapshot, point: (i32, i32)) -> Option<String> {
    let question = |snap: &UiSnapshot| {
        let node = control_at(snap, point).filter(|n| !is_text_box(n))?;
        node_risk(node, is_freeform(snap)).or_else(|| posts_draft(&node.name, Some(snap)))
    };
    question(now).filter(|label| question(before).as_ref() != Some(label))
}

/// Pressing and letting go on a button clicks it, wherever the pointer went in between.
fn drag_start(tool: &str, args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    press_points(tool, args, snap, None)
        .into_iter()
        .flat_map(|point| nodes_at(snap, point))
        .filter(|n| is_button_like(&n.role))
        .find_map(|n| node_risk(n, true).or_else(|| posts_draft(&n.name, snap)))
}

fn in_finder(snap: Option<&UiSnapshot>) -> Option<&UiSnapshot> {
    snap.filter(|s| s.window.process_name.eq_ignore_ascii_case("Finder"))
}

/// The Trash is called Bin in British English.
pub(crate) fn is_trash(name: &str) -> bool {
    ["trash", "bin"].iter().any(|n| name.trim().eq_ignore_ascii_case(n))
}

/// Dropping a file outside its window can throw it away or hand it to another app.
pub(crate) fn risky_drop(args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let snap = in_finder(snap)?;
    let window = args["to_window"].as_str().map(str::trim).filter(|w| !w.is_empty());
    let (id, name) = (args["to_id"].as_str(), args["to_name"].as_str());
    let target = snap.find_node(id, name).map(|n| n.name.as_str());
    if let Some(trash) = [window, name, target].into_iter().flatten().find(|n| is_trash(n)) {
        return Some(trash.trim().to_string());
    }
    let (x, y) = (args["to_x"].as_i64()? as i32, args["to_y"].as_i64()? as i32);
    (window.is_none() && !snap.window.rect.contains_point(x, y)).then(|| outside_finder(x, y))
}

/// The same for a plain drag. A relative one is not checked against the window when it ends.
fn finder_drag(args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let front = in_finder(snap)?;
    let drag = parse_drag_request(args, snap).ok()?;
    let stays = !drag.relative && front.window.rect.contains_point(drag.tx, drag.ty);
    (!stays).then(|| outside_finder(drag.tx, drag.ty))
}

/// A stroke holds the button down like a drag, so it can carry a file away too.
fn finder_strokes(args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let window = in_finder(snap)?.window.rect;
    let mut points = parse_draw_strokes_args(args).ok()?.into_iter().flatten();
    points.find(|&(x, y)| !window.contains_point(x, y)).map(|(x, y)| outside_finder(x, y))
}

/// Without a window in front nothing was read, so nobody knows what the button goes down on.
fn unobserved(snap: Option<&UiSnapshot>) -> Option<String> {
    snap.is_none_or(|s| s.window.hwnd == 0).then(|| UNLABELED.into())
}

fn outside_finder(x: i32, y: i32) -> String {
    format!("drop at ({x},{y}), outside the Finder window")
}

/// A double click or the "Open" menu item opens files in Finder, and some of them run.
fn finder_click(args: &Value, snap: Option<&UiSnapshot>, number: Option<&SomCandidate>) -> Option<String> {
    in_finder(snap)?;
    let node = named_target(args, snap, number);
    let point = node.map(UiNode::center).or_else(|| press_points("click", args, snap, number).first().copied());
    if args["double"] == true && args["right"] != true {
        let is_file = |n: &UiNode| matches!(n.role.as_str(), "item" | "edit" | "text" | "img");
        return point.and_then(|(x, y)| finder_opens(snap, |n| is_file(n) && n.rect.contains_point(x, y)));
    }
    // "Open With" lists apps, so any item of a menu can open the file.
    let clicked = node.or_else(|| snap.and_then(|s| control_at(s, point?))).filter(|n| n.role == "menu")?;
    let name = clicked.name.to_lowercase();
    if ["open", "otwórz"].iter().any(|open| name.starts_with(open)) {
        return finder_opens_selection(snap);
    }
    finder_opens(snap, is_selected_file)
}

/// Files on the Desktop can be selected without being in the snapshot.
fn finder_opens_selection(snap: Option<&UiSnapshot>) -> Option<String> {
    if !in_finder(snap)?.nodes.iter().any(is_selected_file) {
        return Some("the selected files, which could not be read".into());
    }
    finder_opens(snap, is_selected_file)
}

fn is_selected_file(node: &UiNode) -> bool {
    node.state.as_deref().is_some_and(|s| s.contains("selected")) || (node.has_focus && node.role == "item")
}

/// The first of these files in Finder that runs or installs something when it is opened.
fn finder_opens(snap: Option<&UiSnapshot>, is_opened: impl Fn(&UiNode) -> bool) -> Option<String> {
    let nodes = &in_finder(snap)?.nodes;
    let opened: Vec<&UiNode> = nodes.iter().filter(|n| is_opened(n)).collect();
    // The name can be in a cell of the selected row.
    let belongs = |n: &UiNode| {
        let (x, y) = n.center();
        opened.iter().any(|file| file.rect.contains_point(x, y))
    };
    nodes
        .iter()
        .filter(|n| belongs(n))
        .flat_map(|n| [Some(n.name.as_str()), n.value.as_deref()])
        .flatten()
        .map(str::trim)
        .find(|name| is_program_name(name))
        .map(str::to_string)
}

fn is_program_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        let extension = extension.to_ascii_lowercase();
        extension == "app" || RUNNABLE.contains(&extension.as_str())
    })
}

fn click_label(args: &Value, snap: Option<&UiSnapshot>, number: Option<&SomCandidate>) -> Option<String> {
    let name = args["name"].as_str();
    let freeform = snap.is_some_and(is_freeform);
    if let Some(node) = named_target(args, snap, number) {
        // A text box called "Send a message" only takes focus.
        if is_text_box(node) {
            return None;
        }
        // The ID wins over a name that doesn't match it, so either one is reason enough to ask.
        return node_risk(node, freeform)
            .or_else(|| consequential(name))
            .or_else(|| posts_draft(&node.name, snap));
    }
    let (Some(x), Some(y)) = (args["x"].as_i64(), args["y"].as_i64()) else {
        if let Some(badge) = number {
            return risk(&badge.role, &[&badge.name], freeform);
        }
        // Without a control or a point the executor refuses to click.
        return consequential(name);
    };
    let under = nodes_at(snap, (x as i32, y as i32));
    let named = under
        .iter()
        .filter(|n| !is_text_box(n))
        .find_map(|n| node_risk(n, true).or_else(|| posts_draft(&n.name, snap)))
        .or_else(|| consequential(name));
    // A right click only opens a menu, and drawing is made of clicks on blank canvas.
    if named.is_some() || freeform || args["right"] == true {
        return named;
    }
    match smallest(&under) {
        Some(node) => node_risk(node, false),
        None => Some(UNLABELED.into()),
    }
}

fn node_risk(node: &UiNode, allow_unlabeled: bool) -> Option<String> {
    risk(&node.role, &[&node.name, node.help.as_deref().unwrap_or("")], allow_unlabeled)
}

/// Asks for a label that sends, buys or deletes, and for a button that has no label at all.
fn risk(role: &str, labels: &[&str], allow_unlabeled: bool) -> Option<String> {
    if let Some(label) = labels.iter().find(|l| is_consequential_label(l)) {
        return Some(label.trim().to_string());
    }
    // Icon fonts put their glyphs in the private use area.
    let readable = |c: char| !c.is_whitespace() && !('\u{e000}'..='\u{f8ff}').contains(&c);
    let unlabeled = !labels.iter().any(|l| l.chars().any(readable));
    (unlabeled && is_button_like(role) && !allow_unlabeled).then(|| UNLABELED.into())
}

fn is_button_like(role: &str) -> bool {
    matches!(role, "btn" | "link" | "menu" | "img" | "group" | "custom")
}

fn consequential(name: Option<&str>) -> Option<String> {
    name.filter(|n| is_consequential_label(n)).map(str::to_string)
}

/// "Reply" and "Share" usually only open a box. They publish once the box the user is in has text.
fn posts_draft(label: &str, snap: Option<&UiSnapshot>) -> Option<String> {
    let label = label.trim();
    if !["reply", "share"].iter().any(|l| label.eq_ignore_ascii_case(l)) {
        return None;
    }
    let written = |n: &UiNode| n.value.as_deref().is_some_and(|v| !v.trim().is_empty());
    snap?.nodes.iter().any(|n| n.has_focus && is_text_box(n) && written(n)).then(|| label.to_string())
}

fn has_line_break(args: &Value) -> bool {
    args["text"].as_str().is_some_and(|t| t.contains(['\n', '\r']))
}

/// Where Enter runs a command: a terminal app, or the terminal panel of a code editor.
fn shell(args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let snap = snap?;
    let app = snap.window.process_name.to_ascii_lowercase();
    if TERMINALS.contains(&app.trim_end_matches(".exe")) {
        return Some(snap.window.process_name.clone());
    }
    // VS Code and its relatives call the panel "Terminal 1, zsh".
    snap.find_node(args["id"].as_str(), args["name"].as_str())
        .into_iter()
        .chain(snap.nodes.iter().filter(|n| n.has_focus))
        .map(|n| n.name.trim())
        .find(|name| name.to_ascii_lowercase().starts_with("terminal"))
        .map(str::to_string)
}

/// Anything but a normal web address can start another app or a script.
fn risky_url(url: &str) -> Option<String> {
    let web = url
        .split_once("://")
        .is_none_or(|(scheme, _)| matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https"));
    (!web || url.len() > LONG_URL).then(|| url.chars().take(80).collect())
}

/// `open_app` also takes a path or an address instead of a name.
fn risky_app(app: &str) -> Option<String> {
    if Path::new(app).exists() {
        (runs_on_open(app) || holds_secrets(app)).then(|| app.to_string())
    } else {
        risky_url(app)
    }
}

fn copied_files(args: &Value) -> Vec<&str> {
    match args["paths"].as_array() {
        Some(paths) => paths.iter().filter_map(Value::as_str).collect(),
        None => args["path"].as_str().into_iter().collect(),
    }
}

/// Keys, passwords and sign-ins. Once open or on the clipboard they can be read or sent on.
fn holds_secrets(raw: &str) -> bool {
    buadive_cursor::is_secret_file(&AppCatalog::resolve_known_path(raw))
}

fn runs_on_open(raw: &str) -> bool {
    let path = AppCatalog::resolve_known_path(raw);
    // "notes.txt" may be a link to a script.
    let path = std::fs::canonicalize(&path).unwrap_or(path);
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        // Installed apps are fine. Anywhere else, such as Downloads, it is a program nobody installed yet.
        Some("app") => {
            !["/Applications", "/System"].iter().any(|dir| path.starts_with(dir))
                && !path.starts_with(AppCatalog::resolve_known_path("~/Applications"))
        }
        Some(ext) => RUNNABLE.contains(&ext),
        None => is_program(&path),
    }
}

/// A file without an extension that may be executed. The Mac opens it in Terminal.
#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(_: &Path) -> bool {
    false
}

/// The message or comment box that Enter would send. Without a target, focus may have moved since
/// the snapshot, so any such box in the window counts.
fn message_field(args: &Value, snap: Option<&UiSnapshot>) -> Option<String> {
    let label = |n: &UiNode| is_message_field(&n.name).then(|| n.name.trim().to_string());
    let (id, name) = (args["id"].as_str(), args["name"].as_str());
    if id.is_some() || name.is_some() {
        return match snap.and_then(|s| s.find_node(id, name)) {
            Some(node) => label(node),
            None => name.filter(|n| is_message_field(n)).map(str::to_string),
        };
    }
    snap?.nodes.iter().filter(|n| is_text_box(n) || n.has_focus).find_map(label)
}

/// Enter and Space press the button that has keyboard focus.
fn focused_button(snap: Option<&UiSnapshot>) -> Option<String> {
    snap?.nodes.iter().filter(|n| n.has_focus && !is_text_box(n)).find_map(|n| node_risk(n, true))
}

fn is_text_box(node: &UiNode) -> bool {
    matches!(node.role.as_str(), "edit" | "combo")
}

/// Apps where clicking a spot that has no control is normal: drawing, board games, Google Docs.
fn is_freeform(snap: &UiSnapshot) -> bool {
    is_canvas_app_snap(snap)
        || snap.nodes.iter().any(|n| {
            n.role == "doc" && n.value.as_deref().is_some_and(|url| url.starts_with("https://docs.google.com/"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use buadive_uia::{Rect, WindowInfo};
    use serde_json::json;

    fn node(id: &str, role: &str, name: &str, left: i32) -> UiNode {
        UiNode {
            id: id.into(),
            role: role.into(),
            name: name.into(),
            rect: Rect { left, top: 0, right: left + 90, bottom: 40 },
            is_enabled: true,
            ..Default::default()
        }
    }

    fn snap(title: &str, nodes: Vec<UiNode>) -> UiSnapshot {
        UiSnapshot {
            window: WindowInfo { hwnd: 1, title: title.into(), ..Default::default() },
            nodes,
            ..Default::default()
        }
    }

    fn ask(tool: &str, args: Value, snap: &UiSnapshot) -> Option<String> {
        approval_label(tool, &args, Some(snap), None)
    }

    #[test]
    fn a_click_is_judged_by_the_control_it_hits() {
        for name in ["Send", "Delete…", "Buy now", "Wyślij", "USUŃ", "Kup teraz", "Zamawiam i płacę"] {
            let s = snap("Shop", vec![node("e1", "btn", "Cancel", 0), node("e2", "btn", name, 100)]);
            for args in [json!({"id": "e2"}), json!({"x": 140, "y": 20}), json!({"id": "e2", "name": "OK"})] {
                assert_eq!(ask("click", args.clone(), &s).as_deref(), Some(name), "{args}");
            }
            // These click the control when it doesn't support the pattern.
            for tool in ["select", "toggle", "expand"] {
                assert_eq!(ask(tool, json!({"id": "e2"}), &s).as_deref(), Some(name), "{tool}");
            }
            assert_eq!(ask("click", json!({"id": "e1"}), &s), None);
            assert_eq!(ask("click", json!({"x": 40, "y": 20}), &s), None);
        }
    }

    #[test]
    fn a_numbered_badge_is_judged_by_its_label() {
        let badge = |name: &str| SomCandidate {
            index: 3, element_id: "e9".into(), name: name.into(), role: "btn".into(), rect: (0, 0, 90, 40),
        };
        let args = json!({"number": 3});
        let s = snap("Shop", vec![]);
        for tool in ["click", "click_number"] {
            assert_eq!(approval_label(tool, &args, Some(&s), Some(&badge("Usuń"))).as_deref(), Some("Usuń"));
            assert_eq!(approval_label(tool, &args, Some(&s), Some(&badge("Cancel"))), None);
        }
        // Coordinates win over the badge in the executor.
        let s = snap("Shop", vec![node("e1", "btn", "Buy now", 500)]);
        let args = json!({"number": 3, "x": 540, "y": 20});
        assert_eq!(approval_label("click", &args, Some(&s), Some(&badge("Cancel"))).as_deref(), Some("Buy now"));
    }

    #[test]
    fn a_target_nobody_can_name_needs_approval() {
        let mut help = node("e3", "btn", "", 200);
        help.help = Some("Bold".into());
        let s = snap("Shop", vec![
            node("e1", "btn", "", 0), node("e2", "btn", "\u{e74d}", 100), help, node("e4", "item", "", 300),
        ]);
        for args in [json!({"id": "e1"}), json!({"id": "e2"}), json!({"x": 40, "y": 20}), json!({"x": 900, "y": 900})] {
            assert_eq!(ask("click", args.clone(), &s).as_deref(), Some(UNLABELED), "{args}");
        }
        assert_eq!(approval_label("click", &json!({"x": 1, "y": 1}), None, None).as_deref(), Some(UNLABELED));
        // A tooltip names the control, a list row only gets selected and a right click opens a menu.
        for args in [json!({"id": "e3"}), json!({"id": "e4"}), json!({"x": 900, "y": 900, "right": true})] {
            assert_eq!(ask("click", args.clone(), &s), None, "{args}");
        }
    }

    #[test]
    fn drawing_does_not_ask_for_every_click() {
        let s = snap("Untitled - Paint", vec![node("e1", "btn", "", 0), node("e2", "btn", "Delete", 100)]);
        assert_eq!(ask("click", json!({"x": 900, "y": 900}), &s), None);
        assert_eq!(ask("click", json!({"id": "e1"}), &s), None);
        assert_eq!(ask("click", json!({"x": 140, "y": 20}), &s).as_deref(), Some("Delete"));
        let shapes = snap("Excalidraw", vec![node("e1", "btn", "Send to back", 0)]);
        assert_eq!(ask("click", json!({"id": "e1"}), &shapes), None);
    }

    #[test]
    fn enter_asks_only_when_it_can_send_a_message() {
        let chat = snap("Chat", vec![
            node("e1", "edit", "Search messages", 0), node("e2", "edit", "Napisz wiadomość", 100),
        ]);
        for (tool, args) in [
            ("type_text", json!({"id": "e2", "text": "hej", "press_enter": true})),
            ("type_text", json!({"id": "e2", "text": "hej\n"})),
            ("type_text", json!({"text": "hej", "press_enter": true})),
            ("hotkey", json!({"keys": "enter"})),
            ("hotkey", json!({"keys": "Return"})),
            ("hold_key", json!({"key": "enter"})),
        ] {
            assert_eq!(ask(tool, args.clone(), &chat).as_deref(), Some("Napisz wiadomość"), "{tool} {args}");
        }
        for (tool, args) in [
            ("click", json!({"id": "e2"})),
            ("type_text", json!({"id": "e2", "text": "hej"})),
            ("type_text", json!({"id": "e1", "text": "hej", "press_enter": true})),
            ("hotkey", json!({"keys": "shift+enter"})),
        ] {
            assert_eq!(ask(tool, args.clone(), &chat), None, "{tool} {args}");
        }
        let calculator = snap("Calculator", vec![node("e1", "edit", "Display", 0)]);
        assert_eq!(ask("hotkey", json!({"keys": "enter"}), &calculator), None);
    }

    #[test]
    fn enter_and_space_press_the_focused_button() {
        let mut button = node("e1", "btn", "Delete", 0);
        let resting = snap("Files", vec![button.clone()]);
        button.has_focus = true;
        let focused = snap("Files", vec![button]);
        for keys in ["enter", "space"] {
            assert_eq!(ask("hotkey", json!({"keys": keys}), &focused).as_deref(), Some("Delete"));
            assert_eq!(ask("hotkey", json!({"keys": keys}), &resting), None);
        }
    }

    #[test]
    fn shortcuts_are_recognized_however_they_are_written() {
        let s = snap("Mail", vec![]);
        for args in [
            json!({"keys": "Ctrl + Enter"}), json!({"combo": "command+return"}), json!({"keys": ["cmd", "enter"]}),
            json!({"keys": "shift+del"}), json!({"keys": "option+cmd+backspace"}),
        ] {
            assert!(ask("hotkey", args.clone(), &s).is_some(), "{args}");
        }
        for keys in ["cmd+c", "delete", "cmd+backspace", "+"] {
            assert_eq!(ask("hotkey", json!({"keys": keys}), &s), None, "{keys}");
        }
    }

    fn front(app: &str, nodes: Vec<UiNode>) -> UiSnapshot {
        let mut s = snap("Window", nodes);
        s.window.process_name = app.into();
        s.window.rect = Rect { left: 0, top: 0, right: 1000, bottom: 600 };
        s
    }

    #[test]
    fn every_key_of_a_shortcut_is_judged() {
        let chat = snap("Chat", vec![node("e1", "edit", "Message", 0)]);
        for keys in ["enter+shift", "enter+enter", "fn+enter", "a+enter", "enter+fn", "cmd+enter+a"] {
            assert!(ask("hotkey", json!({"keys": keys}), &chat).is_some(), "{keys}");
        }
        for keys in ["shift+enter", "option+enter", "shift+fn+enter", "w+a", "cmd+a"] {
            assert_eq!(ask("hotkey", json!({"keys": keys}), &chat), None, "{keys}");
        }
        assert!(ask("hotkey", json!({"keys": "cmd+delete+a"}), &front("Finder", vec![])).is_some());
        assert!(ask("hotkey", json!({"keys": "ctrl+j+a"}), &front("Terminal", vec![])).is_some());
        // Both names of the argument are judged the way they are pressed.
        assert!(ask("hold_key", json!({"key": "a", "keys": "enter"}), &chat).is_some());
    }

    #[test]
    fn a_drag_that_starts_on_a_risky_button_asks() {
        let mut card = node("e6", "group", "Pay rent", 500);
        card.actions = vec![buadive_uia::UiAction::Invoke];
        let s = snap("Shop", vec![
            node("e1", "btn", "Send", 0), node("e2", "btn", "", 100), node("e3", "slider", "Send level", 200),
            node("e4", "item", "Delete old files", 300), node("e5", "text", "Send us a letter", 400), card,
        ]);
        let starts = |x: i32| [
            ("drag", json!({"from_x": x, "from_y": 20, "to_x": x + 5, "to_y": 20})),
            ("drag", json!({"start_x": x, "start_y": 20, "end_x": 900, "end_y": 90})),
            ("drag_drop", json!({"from_x": x, "from_y": 20, "to_x": 900, "to_y": 90})),
            ("draw_strokes", json!({"strokes": [[[900, 90], [950, 90]], [[x, 20], [x + 5, 20]]]})),
        ];
        for (tool, args) in starts(40) {
            assert_eq!(ask(tool, args.clone(), &s).as_deref(), Some("Send"), "{tool} {args}");
        }
        assert_eq!(ask("drag", json!({"from_x": 540, "from_y": 20, "dx": 5}), &s).as_deref(), Some("Pay rent"));
        for source in [json!({"from_id": "e1", "to_x": 1, "to_y": 1}), json!({"from_name": "Send", "to_window": "Mail"})] {
            assert_eq!(ask("drag_drop", source, &s).as_deref(), Some("Send"));
        }
        // Unlabeled controls, sliders, rows, text and blank canvas stay free.
        for x in [140, 240, 340, 440, 700] {
            for (tool, args) in starts(x) {
                assert_eq!(ask(tool, args.clone(), &s), None, "{tool} {args}");
            }
        }
    }

    #[test]
    fn dropping_a_file_outside_its_finder_window_asks() {
        let files = vec![node("e1", "item", "report.pdf", 0), node("e2", "item", "Archive", 100)];
        let s = front("Finder", files.clone());
        for (args, label) in [
            (json!({"from_id": "e1", "to_name": "Trash"}), "Trash"),
            (json!({"from_id": "e1", "to_window": "Bin"}), "Bin"),
            (json!({"from_id": "e1", "to_x": 1400, "to_y": 880}), "drop at (1400,880), outside the Finder window"),
        ] {
            assert_eq!(ask("drag_drop", args, &s).as_deref(), Some(label));
        }
        for args in [
            json!({"from_id": "e1", "to_id": "e2"}),
            json!({"from_id": "e1", "to_x": 140, "to_y": 20}),
            json!({"from_id": "e1", "to_window": "Google Drive"}),
            json!({"from_id": "e1", "to_window": "Google Drive", "to_x": 1400, "to_y": 880}),
        ] {
            assert_eq!(ask("drag_drop", args.clone(), &s), None, "{args}");
        }
        let drag = |x: i32| json!({"from_x": 40, "from_y": 20, "to_x": x, "to_y": 300});
        assert!(ask("drag", drag(1400), &s).is_some());
        assert_eq!(ask("drag", drag(300), &s), None);
        let relative = json!({"from_x": 40, "from_y": 20, "to_x": 300, "to_y": 300, "relative": true});
        assert!(ask("drag", relative.clone(), &s).is_some());
        // Other apps draw and pan the way they like.
        assert_eq!(ask("drag", drag(1400), &front("Maps", files.clone())), None);
        assert_eq!(ask("drag", relative, &front("Blender", files)), None);
    }

    #[test]
    fn a_press_into_a_window_nobody_observed_asks() {
        let presses = |x: i32| [
            ("click", json!({"x": x, "y": 20})),
            ("drag", json!({"from_x": x, "from_y": 20, "to_x": x + 5, "to_y": 20})),
            ("drag_drop", json!({"from_x": x, "from_y": 20, "to_x": x + 5, "to_y": 20})),
            ("draw_strokes", json!({"strokes": [[[x, 20], [x + 5, 20]], [[x, 20], [x + 5, 20]]]})),
        ];
        // Its last window is closed, and another app's window lies behind it.
        let mut s = front("TextEdit", vec![]);
        s.window = WindowInfo { process_name: "TextEdit".into(), ..Default::default() };
        for (tool, args) in presses(40) {
            assert_eq!(ask(tool, args.clone(), &s).as_deref(), Some(UNLABELED), "{tool} {args}");
            assert!(approval_label(tool, &args, None, None).is_some(), "{tool} {args}");
        }
        for (tool, args) in &presses(40)[1..] {
            assert_eq!(ask(tool, args.clone(), &front("TextEdit", vec![])), None, "{tool} {args}");
        }
    }

    #[test]
    fn a_stroke_that_leaves_the_finder_window_asks() {
        let strokes = |points: Value| json!({"strokes": [[[40, 300], [60, 300]], points]});
        let s = front("Finder", vec![node("e1", "item", "report.pdf", 0)]);
        for points in [json!([[40, 20], [1400, 880]]), json!([[40, 20], [1400, 880], [60, 20]])] {
            let label = ask("draw_strokes", strokes(points.clone()), &s);
            assert_eq!(label.as_deref(), Some("drop at (1400,880), outside the Finder window"), "{points}");
        }
        assert_eq!(ask("draw_strokes", strokes(json!([[40, 20], [900, 500]])), &s), None);
        assert_eq!(ask("draw_strokes", strokes(json!([[40, 20], [1400, 880]])), &front("Preview", vec![])), None);
    }

    #[test]
    fn opening_a_file_that_runs_from_finder_asks() {
        let row = |id: &str, file: &str, top: i32| {
            let mut row = node(id, "item", "", 0);
            row.rect = Rect { left: 0, top, right: 600, bottom: top + 20 };
            let mut cell = node(&format!("{id}n"), "edit", "", 0);
            cell.rect = Rect { left: 20, top, right: 200, bottom: top + 20 };
            cell.value = Some(file.into());
            [row, cell]
        };
        let mut nodes: Vec<UiNode> = [row("e1", "run.command", 0), row("e2", "report.pdf", 20), row("e3", "Games", 40)].concat();
        nodes.push(node("e9", "menu", "Open", 700));
        let s = front("Finder", nodes.clone());
        for args in [json!({"id": "e1"}), json!({"id": "e1n"}), json!({"x": 500, "y": 10}), json!({"x": 40, "y": 10})] {
            let double = |mut args: Value| { args["double"] = true.into(); args };
            assert_eq!(ask("click", double(args.clone()), &s).as_deref(), Some("run.command"), "{args}");
            assert_eq!(ask("click", args.clone(), &s), None, "one click only selects: {args}");
        }
        for args in [json!({"id": "e2", "double": true}), json!({"x": 40, "y": 50, "double": true})] {
            assert_eq!(ask("click", args.clone(), &s), None, "{args}");
        }
        let opens = [
            ("hotkey", json!({"keys": "cmd+o"})), ("hotkey", json!({"keys": "cmd+down"})),
            ("hotkey", json!({"keys": "cmd+option+o"})), ("click", json!({"id": "e9"})),
            ("click", json!({"name": "Open"})), ("click", json!({"x": 740, "y": 20})),
        ];
        for (selected, asks) in [(0, true), (2, false), (4, false)] {
            let mut nodes = nodes.clone();
            nodes[selected].state = Some("selected".into());
            for (tool, args) in &opens {
                assert_eq!(ask(tool, args.clone(), &front("Finder", nodes.clone())).is_some(), asks, "{selected} {tool} {args}");
                assert_eq!(ask(tool, args.clone(), &front("Preview", nodes.clone())), None, "{tool} {args}");
            }
        }
        let app = front("Finder", vec![node("e1", "item", "Free Game.app", 0)]);
        assert!(ask("click", json!({"id": "e1", "double": true}), &app).is_some());
        // The badge may be older than the snapshot, so its place counts.
        nodes[0].state = Some("selected".into());
        let badge = SomCandidate {
            index: 3, element_id: "old".into(), name: "Open".into(), role: "menu".into(), rect: (700, 0, 790, 40),
        };
        let asked = approval_label("click_number", &json!({"number": 3}), Some(&front("Finder", nodes)), Some(&badge));
        assert_eq!(asked.as_deref(), Some("run.command"));
    }

    #[test]
    fn a_file_that_runs_cannot_be_opened_around_the_question() {
        let mut file = node("e1", "item", "run.command", 0);
        file.state = Some("selected".into());
        let menu = [node("e2", "menu", "Open", 100), node("e3", "menu", "Terminal (default)", 200)];
        let s = front("Finder", [vec![file], menu.to_vec()].concat());
        for (tool, args) in [
            ("click", json!({"id": "e3"})), ("hotkey", json!({"keys": "enter"})), ("hotkey", json!({"keys": "down+enter"})),
        ] {
            assert_eq!(ask(tool, args.clone(), &s).as_deref(), Some("run.command"), "{args}");
        }
        // Selected on the Desktop, where the snapshot does not reach.
        let unseen = front("Finder", menu.to_vec());
        for (tool, args) in [("hotkey", json!({"keys": "cmd+o"})), ("click", json!({"id": "e2"}))] {
            assert!(ask(tool, args.clone(), &unseen).is_some(), "{args}");
        }
        assert_eq!(ask("click", json!({"id": "e3"}), &unseen), None);
    }

    #[test]
    fn moving_to_an_unknown_control_and_pressing_it_asks() {
        let risky = snap("Shop", vec![node("e1", "btn", "Cancel", 0), node("e2", "btn", "Delete", 100)]);
        let harmless = snap("Shop", vec![node("e1", "btn", "Cancel", 0)]);
        for keys in ["tab+space", "tab+enter", "shift+tab+space", "right+enter"] {
            assert!(ask("hotkey", json!({"keys": keys}), &risky).is_some(), "{keys}");
            assert_eq!(ask("hotkey", json!({"keys": keys}), &harmless), None, "{keys}");
        }
        assert_eq!(ask("hotkey", json!({"keys": "tab"}), &risky), None);
    }

    #[test]
    fn an_approved_point_is_compared_with_what_is_there_now() {
        let shop = |name: &str| snap("Shop", vec![node("e1", "btn", name, 0)]);
        let point = (40, 20);
        assert_eq!(control_at(&shop("Send"), point).map(|n| n.id.as_str()), Some("e1"));
        assert_eq!(new_question(&shop("Send"), &shop("Send"), point), None);
        assert_eq!(new_question(&shop("Send"), &shop("Delete"), point).as_deref(), Some("Delete"));
        assert_eq!(new_question(&snap("Shop", vec![]), &shop(""), point).as_deref(), Some(UNLABELED));
        assert_eq!(new_question(&snap("Shop", vec![]), &shop("Cancel"), point), None);
        assert_eq!(new_question(&snap("Shop", vec![]), &snap("Shop", vec![]), point), None);

        // A click by ID is checked when it runs, so only bare points are listed.
        let points = |tool: &str, args: Value| press_points(tool, &args, Some(&shop("Send")), None);
        assert_eq!(points("click", json!({"x": 40, "y": 20})), [point]);
        assert!(points("click", json!({"id": "e1", "x": 40, "y": 20})).is_empty());
        assert_eq!(points("drag_drop", json!({"from_id": "e1", "to_x": 1, "to_y": 1})), [(45, 20)]);
        assert!(points("hotkey", json!({"keys": "enter"})).is_empty());

        // The pointer may still have to press a control that is clicked by its ID.
        let asked = |tool: &str, args: Value| asked_points(tool, &args, Some(&shop("Send")), None);
        assert_eq!(asked("click", json!({"id": "e1"})), [(45, 20)]);
        assert_eq!(asked("click", json!({"x": 40, "y": 20})), [point]);
        assert!(asked("hotkey", json!({"keys": "enter"})).is_empty());
        let drop = json!({"from_id": "e1", "to_x": 1400, "to_y": 880});
        let files = front("Finder", vec![node("e1", "item", "a.txt", 0)]);
        assert_eq!(asked_points("drag_drop", &drop, Some(&files), None), [(45, 20), (1400, 880)]);
    }

    #[test]
    fn mac_shortcuts_that_send_mail_or_delete_files_ask() {
        for (app, keys) in [
            ("Mail", "cmd+shift+d"), ("Finder", "cmd+delete"), ("Finder", "cmd+backspace"),
            ("Finder", "cmd+shift+backspace"), ("Safari", "cmd+shift+bksp"),
        ] {
            assert_eq!(ask("hotkey", json!({"keys": keys}), &front(app, vec![])).as_deref(), Some(keys), "{app}");
        }
        // Elsewhere these bookmark tabs and delete to the start of the line.
        for (app, keys) in [("Safari", "cmd+shift+d"), ("Mail", "cmd+d"), ("Notes", "cmd+backspace"), ("Notes", "shift+backspace")] {
            assert_eq!(ask("hotkey", json!({"keys": keys}), &front(app, vec![])), None, "{app} {keys}");
        }
    }

    #[test]
    fn running_a_command_in_a_terminal_asks() {
        let mut panel = node("e1", "edit", "Terminal 1, zsh", 0);
        panel.has_focus = true;
        let runs = [
            ("type_text", json!({"text": "ls", "press_enter": true})),
            ("type_text", json!({"text": "ls\n"})),
            ("clipboard_write", json!({"text": "ls\n", "paste": true})),
            ("hotkey", json!({"keys": "enter"})),
            ("hotkey", json!({"keys": "shift+enter"})),
            ("hotkey", json!({"keys": "cmd+v"})),
            ("hotkey", json!({"keys": "ctrl+j"})),
        ];
        for s in [front("Terminal", vec![]), front("iTerm2", vec![]), front("Ghostty", vec![]), front("Code", vec![panel])] {
            for (tool, args) in &runs {
                assert!(ask(tool, args.clone(), &s).is_some(), "{} {tool} {args}", s.window.process_name);
            }
            for (tool, args) in [
                ("type_text", json!({"text": "ls"})),
                ("clipboard_write", json!({"text": "ls\n"})),
                ("hotkey", json!({"keys": "cmd+c"})),
            ] {
                assert_eq!(ask(tool, args.clone(), &s), None, "{tool} {args}");
            }
        }
        // The same steps are ordinary work in an editor or a browser.
        for s in [front("TextEdit", vec![]), front("Code", vec![node("e1", "edit", "main.rs", 0)])] {
            for (tool, args) in &runs {
                assert_eq!(ask(tool, args.clone(), &s), None, "{tool} {args}");
            }
        }
    }

    #[test]
    fn opening_something_that_runs_asks() {
        let s = snap("Finder", vec![]);
        for path in [
            "~/Downloads/run.command", "~/Downloads/Setup.PKG", "Downloads/image.dmg", "/tmp/a.sh",
            "~/Downloads/Free Game.app", "/Volumes/Free Game/Free Game.app",
        ] {
            assert_eq!(ask("open_path", json!({"path": path}), &s).as_deref(), Some(path));
        }
        for path in ["Downloads", "~/Downloads/report.pdf", "/Applications/Notes.app", "~/Applications/Tool.app"] {
            assert_eq!(ask("open_path", json!({"path": path}), &s), None, "{path}");
        }
        for args in [json!({"app": "Terminal", "args": "~/Downloads/run.command"}), json!({"app": "Safari", "args": "file:///tmp/a"})] {
            assert!(ask("open_app", args.clone(), &s).is_some(), "{args}");
        }
        for args in [json!({"app": "Notes"}), json!({"app": "Notes", "args": ""}), json!({"app": "Safari", "args": "https://example.com/"})] {
            assert_eq!(ask("open_app", args.clone(), &s), None, "{args}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_without_an_extension_asks_and_a_folder_does_not() {
        let s = snap("Finder", vec![]);
        assert!(ask("open_path", json!({"path": "/bin/sh"}), &s).is_some());
        assert!(ask("open_app", json!({"app": "/bin/sh"}), &s).is_some());
        assert_eq!(ask("open_path", json!({"path": "/tmp"}), &s), None);
        // Keys and sign-ins may not be opened or handed on without a yes.
        for key in ["~/.ssh/id_ed25519", "~/.aws/credentials"] {
            assert_eq!(ask("open_path", json!({"path": key}), &s).as_deref(), Some(key));
            assert_eq!(ask("clipboard_copy_files", json!({"paths": ["~/a.txt", key]}), &s).as_deref(), Some(key));
            assert_eq!(ask("clipboard_copy_files", json!({"path": key}), &s).as_deref(), Some(key));
        }
        assert_eq!(ask("clipboard_copy_files", json!({"paths": ["~/a.txt"]}), &s), None);
    }

    #[test]
    fn unusual_addresses_ask() {
        let s = snap("Browser", vec![]);
        let long = format!("https://example.com/?d={}", "a".repeat(LONG_URL));
        for url in ["spotify://track/1", "zoommtg://zoom.us/join", "vscode://file/tmp/a.rs", long.as_str()] {
            assert!(ask("open_url", json!({"url": url}), &s).is_some(), "{url}");
            assert!(ask("switch_tab", json!({"target": "x", "fallback_url": url}), &s).is_some(), "{url}");
        }
        // These are refused, so there is nothing to approve. An app name that is one still asks.
        for url in ["file:///tmp/run.command", "ssh://example.com", "smb://host/share", "javascript://x"] {
            assert_eq!(ask("open_url", json!({"url": url}), &s), None, "{url}");
            assert_eq!(ask("switch_tab", json!({"target": "x", "fallback_url": url}), &s), None, "{url}");
            assert!(ask("open_app", json!({"app": url}), &s).is_some(), "{url}");
            assert!(ask("open_app", json!({"app": "Safari", "args": url}), &s).is_some(), "{url}");
        }
        for url in ["https://www.google.com/search?q=weather+tomorrow", "HTTP://example.com", "youtube.com", "mailto:a@example.com"] {
            assert_eq!(ask("open_url", json!({"url": url}), &s), None, "{url}");
        }
        assert_eq!(ask("switch_tab", json!({"target": "spotify", "fallback_app": "spotify"}), &s), None);
    }

    #[test]
    fn reply_and_share_ask_only_when_something_is_written() {
        let mut draft = node("e2", "edit", "Post text", 200);
        draft.has_focus = true;
        for name in ["Reply", "Share"] {
            let mut s = snap("Feed", vec![node("e1", "btn", name, 0), draft.clone()]);
            assert_eq!(ask("click", json!({"id": "e1"}), &s), None);
            s.nodes[1].value = Some("Nice work!".into());
            for args in [json!({"id": "e1"}), json!({"x": 40, "y": 20})] {
                assert_eq!(ask("click", args, &s).as_deref(), Some(name));
            }
        }
    }
}
