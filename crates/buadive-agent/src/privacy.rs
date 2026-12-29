//! Keeps apps on the user's `excluded_apps` list out of everything the model receives.

use crate::executor::extract_hotkey_string;
use buadive_core::{AppConfig, SteerEvent};
use buadive_uia::{Rect, UiSnapshot, WindowInfo};
use serde_json::Value;

pub(crate) fn is_private(cfg: &AppConfig, snap: &UiSnapshot) -> bool {
    snap.is_excluded_window || cfg.is_app_excluded(&snap.window.process_name, &snap.window.title)
}

/// Removes excluded apps from a snapshot. When one is in front, only its app name is left.
pub(crate) fn withhold(cfg: &AppConfig, mut snap: UiSnapshot) -> UiSnapshot {
    let front_is_private = is_private(cfg, &snap);
    snap.open_windows.retain(|w| !cfg.is_app_excluded(&w.process_name, &w.title));
    snap.browser_tabs.retain(|t| !cfg.is_app_excluded(&t.process_name, &t.title));
    if front_is_private {
        snap.is_excluded_window = true;
        snap.is_sparse = false;
        snap.window.title.clear();
        snap.browser_tabs.clear();
        snap.nodes.clear();
    }
    snap
}

/// Leaves only the app name of excluded windows, so they can be switched to but not read.
pub(crate) fn hide_titles(cfg: &AppConfig, windows: &mut [WindowInfo]) {
    for w in windows {
        if cfg.is_app_excluded(&w.process_name, &w.title) {
            w.title.clone_from(&w.process_name);
        }
    }
}

/// Tells the model why it gets nothing, so that it can tell the user.
pub(crate) fn note(app: &str) -> String {
    format!("Blocked: this window of '{app}' is on the user's excluded_apps privacy list, so it can't be read, captured, clicked or typed in. Tell the user that, or use another app if the goal allows it.")
}

/// Whether an action would work inside the window in front. Opening and switching apps, waiting,
/// and the system's volume and playback keys stay available.
pub(crate) fn acts_in_front_window(tool: &str, args: &Value) -> bool {
    match tool {
        "click" | "click_number" | "type_text" | "toggle" | "select" | "expand" | "scroll" | "drag"
        | "drag_drop" | "draw_strokes" | "relative_move" | "hold_key" | "escape" => true,
        "hotkey" | "press" | "press_key" | "keypress" | "key" => {
            let keys = extract_hotkey_string(args).to_ascii_lowercase();
            !["volume_", "media_", "cmd+tab", "cmd+space", "alt+tab"].iter().any(|k| keys.starts_with(k))
        }
        "clipboard_write" | "clipboard_copy_files" => args["paste"].as_bool() == Some(true),
        _ => false,
    }
}

/// The excluded window that a picture of `area`, or of the whole screen, would show. Nothing is
/// visible of a window that lies fully behind the front one.
pub(crate) fn exposed<'a>(cfg: &AppConfig, windows: &'a [WindowInfo], area: Option<Rect>) -> Option<&'a WindowInfo> {
    let front = windows.iter().find(|w| w.is_foreground).map(|w| w.rect);
    windows.iter().find(|w| {
        if w.is_minimized || !cfg.is_app_excluded(&w.process_name, &w.title) {
            return false;
        }
        let shown = area.map_or(w.rect, |a| Rect {
            left: a.left.max(w.rect.left),
            top: a.top.max(w.rect.top),
            right: a.right.min(w.rect.right),
            bottom: a.bottom.min(w.rect.bottom),
        });
        let covered = !w.is_foreground
            && front.is_some_and(|f| {
                f.contains_point(shown.left, shown.top) && f.contains_point(shown.right, shown.bottom)
            });
        !shown.is_empty() && !covered
    })
}

/// The app and title in the first line of `UiSnapshot::diff_from`, there only when the window changed.
fn changed_window(change: &str) -> Option<(&str, &str)> {
    let line = change.lines().next()?.strip_prefix("~ window changed: \"")?;
    let (title, app) = line.rsplit_once("\" (")?;
    Some((app.strip_suffix(')')?, title))
}

/// Keeps the screen changes that are about the current window, and none when that is excluded.
/// The ones before the last switch may come from an excluded window, because they don't name it.
pub(crate) fn public_changes(cfg: &AppConfig, front: Option<&UiSnapshot>, changes: Vec<SteerEvent>) -> Vec<SteerEvent> {
    let latest = changes.iter().rposition(|c| changed_window(&c.text).is_some()).unwrap_or(0);
    let entered = changes.get(latest).and_then(|c| changed_window(&c.text));
    if front.is_some_and(|s| is_private(cfg, s)) || entered.is_some_and(|(app, title)| cfg.is_app_excluded(app, title)) {
        return Vec::new();
    }
    changes.into_iter().skip(latest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use buadive_uia::{BrowserTab, UiNode};
    use serde_json::json;

    fn window(process: &str, title: &str, (left, top, right, bottom): (i32, i32, i32, i32)) -> WindowInfo {
        WindowInfo {
            hwnd: 7,
            process_name: process.into(),
            title: title.into(),
            rect: Rect { left, top, right, bottom },
            ..Default::default()
        }
    }

    fn snapshot(process: &str, title: &str) -> UiSnapshot {
        let tab = |title: &str| BrowserTab {
            title: title.into(),
            is_selected: false,
            hwnd: 7,
            process_name: "Safari".into(),
        };
        UiSnapshot {
            window: window(process, title, (0, 0, 800, 600)),
            open_windows: vec![
                window("1Password", "Family vault", (0, 0, 400, 300)),
                window("Notes", "Groceries", (0, 0, 400, 300)),
            ],
            browser_tabs: vec![tab("Bitwarden Web Vault"), tab("News")],
            nodes: vec![UiNode { id: "e1".into(), name: "Bank login".into(), ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn an_excluded_front_app_leaves_only_its_name() {
        let cfg = AppConfig::default();
        let snap = withhold(&cfg, snapshot("1Password", "Family vault"));
        assert!(snap.is_excluded_window && snap.nodes.is_empty() && snap.browser_tabs.is_empty());
        assert_eq!((snap.window.process_name.as_str(), snap.window.title.as_str()), ("1Password", ""));
        assert_eq!(snap.window.hwnd, 7);
        assert!(!snap.to_compact_prompt(90).contains("Bank login"));

        // The title alone can exclude a window, and must stay excluded once it is gone.
        let page = withhold(&cfg, snapshot("Safari", "Bitwarden Web Vault"));
        assert!(page.is_excluded_window && is_private(&cfg, &page));
    }

    #[test]
    fn excluded_apps_behind_another_window_are_not_listed() {
        let snap = withhold(&AppConfig::default(), snapshot("Safari", "News"));
        assert!(!snap.is_excluded_window && snap.nodes.len() == 1);
        assert_eq!(snap.window.title, "News");
        assert_eq!(snap.open_windows.iter().map(|w| w.title.as_str()).collect::<Vec<_>>(), ["Groceries"]);
        assert_eq!(snap.browser_tabs.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["News"]);
    }

    #[test]
    fn screen_changes_from_an_excluded_window_are_dropped() {
        let cfg = AppConfig::default();
        let safari = snapshot("Safari", "News");
        // Real change texts, so this also notices when their format changes.
        let to = |to: &UiSnapshot, from: &UiSnapshot| SteerEvent::dom_change(to.diff_from(from).unwrap());
        let vault = UiSnapshot { window: WindowInfo { hwnd: 8, ..window("1Password", "Family vault", (0, 0, 9, 9)) }, ..Default::default() };
        let (enter, leave) = (to(&vault, &safari), to(&safari, &vault));
        let inside = SteerEvent::dom_change("+ e9 text \"Bank login\"");
        let texts = |front: &UiSnapshot, changes: &[&SteerEvent]| -> Vec<String> {
            let changes = changes.iter().map(|&c| c.clone()).collect();
            public_changes(&cfg, Some(front), changes).into_iter().map(|c| c.text).collect()
        };

        assert!(texts(&safari, &[&enter, &inside]).is_empty());
        assert!(texts(&vault, &[&inside]).is_empty());
        assert_eq!(texts(&safari, &[&inside, &leave, &inside]), [leave.text.clone(), inside.text.clone()]);
        assert_eq!(texts(&safari, &[&inside, &inside]).len(), 2);
    }

    #[test]
    fn window_lists_name_an_excluded_app_without_its_title() {
        let mut windows = snapshot("Safari", "News").open_windows;
        hide_titles(&AppConfig::default(), &mut windows);
        assert_eq!(windows.iter().map(|w| w.title.as_str()).collect::<Vec<_>>(), ["1Password", "Groceries"]);
    }

    #[test]
    fn only_actions_inside_the_window_are_refused() {
        for (tool, args) in [
            ("click", json!({"id": "e1"})),
            ("type_text", json!({"text": "hi"})),
            ("hotkey", json!({"keys": "cmd+c"})),
            ("clipboard_write", json!({"text": "hi", "paste": true})),
        ] {
            assert!(acts_in_front_window(tool, &args), "{tool} {args}");
        }
        for (tool, args) in [
            ("hotkey", json!({"keys": "volume_up"})),
            ("hotkey", json!({"keys": ["cmd", "tab"]})),
            ("clipboard_write", json!({"text": "hi"})),
            ("open_app", json!({"app": "Notes"})),
            ("switch_tab", json!({"target": "news"})),
            ("wait", json!({"ms": 200})),
        ] {
            assert!(!acts_in_front_window(tool, &args), "{tool} {args}");
        }
    }

    #[test]
    fn a_picture_is_refused_only_when_an_excluded_window_would_show() {
        let cfg = AppConfig::default();
        let front = WindowInfo { is_foreground: true, ..window("Safari", "News", (0, 0, 800, 600)) };
        let beside = [front.clone(), window("1Password", "Family vault", (700, 100, 1200, 500))];
        let behind = [front, window("1Password", "Family vault", (100, 100, 500, 500))];
        let area = |left, right| Some(Rect { left, top: 0, right, bottom: 600 });

        assert!(exposed(&cfg, &beside, None).is_some());
        assert!(exposed(&cfg, &beside, area(600, 1000)).is_some());
        assert!(exposed(&cfg, &beside, area(0, 800)).is_none(), "the front window covers it there");
        assert!(exposed(&cfg, &beside, area(1300, 1500)).is_none());
        assert!(exposed(&cfg, &behind, None).is_none());
    }
}
