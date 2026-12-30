//! The steps of a task in words for people. What the agent wrote down for itself stays in the details.
use serde_json::Value;

/// "Opening docs.example.org… (355ms)" becomes "Opened docs.example.org". `call` is the tool with its arguments.
pub(super) fn step(title: &str, call: Option<(&str, &Value)>) -> String {
    let said = without_notes(title);
    let (tool, args) = call.unwrap_or(("", &Value::Null));
    match tool {
        "screenshot" | "inspect" => "Looked at the screen".into(),
        "wait" | "watch_dom" => "Waited".into(),
        "snippet" => "Took a picture".into(),
        "draw_strokes" => "Drew".into(),
        "relative_move" => "Moved the pointer".into(),
        "clipboard_read" => "Read the clipboard".into(),
        "memory_save" => "Made a note".into(),
        "memory_search" | "memory_read" => "Checked his notes".into(),
        "show_numbers" => "Numbered the buttons".into(),
        "hide_numbers" => "Hid the numbers".into(),
        "open_url" if said.starts_with("Opening") => args["url"].as_str().and_then(visited).unwrap_or_else(|| done(said)),
        _ => done(said),
    }
}

/// Without where it came from and how long it took.
fn without_notes(title: &str) -> &str {
    let said = title.trim_start_matches("Stream · ").trim_start_matches("local · ").trim();
    said.rsplit_once(" (")
        .filter(|(_, time)| time.strip_suffix("ms)").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        .map_or(said, |(rest, _)| rest)
}

/// A step is over by the time it is listed, so "Clicking" becomes "Clicked".
fn done(said: &str) -> String {
    let (verb, rest) = said.split_once(' ').unwrap_or((said, ""));
    let verb = match verb {
        "Opening" | "Expanding" => "Opened",
        "Focused" | "Focusing" | "focus" => "Switched to",
        "Switching" => "Switched",
        "Clicking" => "Clicked",
        "Typing" => "Typed",
        "Pressing" => "Pressed",
        "Holding" => "Held",
        "Scrolling" => "Scrolled",
        "Selecting" => "Chose",
        "Toggling" => "Switched",
        "Collapsing" | "Closing" | "close" => "Closed",
        "Dragging" => "Dragged",
        "Dropping" => "Dropped",
        "Reading" => "Read",
        "Copying" => "Copied",
        "Pasting" => "Pasted",
        "Minimizing" | "minimize" => "Minimized",
        "Maximizing" | "maximize" => "Maximized",
        "Restoring" | "restore" => "Restored",
        "Finding" => "Found",
        verb => verb,
    };
    // `Clicking #3 "Send"` came from a numbered picture that the person never saw.
    let rest = rest.split_once(' ').filter(|(n, _)| n.starts_with('#')).map_or(rest, |(_, name)| name);
    curly(format!("{verb} {rest}").trim())
}

fn curly(text: &str) -> String {
    let mut is_open = false;
    text.chars().map(|c| {
        if c != '"' { return c; }
        is_open = !is_open;
        if is_open { '“' } else { '”' }
    }).collect()
}

/// The site, or the words that were searched for. `None` for something that is not a web page.
fn visited(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(Some(url), |(scheme, rest)| scheme.starts_with("http").then_some(rest))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = host.trim_start_matches("www.");
    if !host.contains(['.', ':']) || host.contains([' ', '@']) {
        return None;
    }
    let is_search = ["/search", "/results", "/?"].iter().any(|start| path.starts_with(start));
    let words = path.split_once('?').filter(|_| is_search).and_then(|(_, query)| {
        query.split('#').next()?.split('&').filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| ["q", "query", "search_query"].contains(key))
            .map(|(_, words)| decoded(words))
    });
    Some(match words.as_deref().map(str::trim).filter(|words| !words.is_empty()) {
        Some(words) => format!("Searched for “{words}”"),
        None => format!("Opened {host}"),
    })
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let hex = bytes.get(at + 1..at + 3).filter(|_| byte == b'%')
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        out.push(match hex {
            Some(value) => value,
            None if byte == b'+' => b' ',
            None => byte,
        });
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn on(tool: &str, args: Value, title: &str) -> String {
        step(title, Some((tool, &args)))
    }

    #[test]
    fn a_page_is_named_by_its_site() {
        let open = |url: &str| on("open_url", json!({ "url": url }), "Stream · Opening https://docs.example.org/sta…");
        assert_eq!(open("https://docs.example.org/start"), "Opened docs.example.org");
        assert_eq!(open("https://www.youtube.com/@MrBeast/videos"), "Opened youtube.com");
        assert_eq!(open("github.com"), "Opened github.com");
        assert_eq!(open("http://localhost:3000/"), "Opened localhost:3000");
    }

    #[test]
    fn a_search_is_named_by_its_words() {
        let open = |url: &str| on("open_url", json!({ "url": url }), "Opening x");
        assert_eq!(open("https://www.google.com/search?q=weather+in+Paris"), "Searched for “weather in Paris”");
        assert_eq!(open("https://www.youtube.com/results?a=1&search_query=caf%C3%A9%20100%25#x"), "Searched for “café 100%”");
        assert_eq!(open("https://www.google.com/search?q="), "Opened google.com");
        assert_eq!(open("https://shop.com/item?q=token"), "Opened shop.com");
        assert_eq!(decoded("50%+%zz%é"), "50% %zz%é");
    }

    #[test]
    fn what_is_no_web_page_keeps_its_title() {
        assert_eq!(on("open_url", json!({ "url": "mailto:a@b.c" }), "Opening mailto:a@b.c (12ms)"), "Opened mailto:a@b.c");
        assert_eq!(on("open_url", json!({}), "Opening default browser"), "Opened default browser");
        assert_eq!(on("open_url", json!({ "url": "https://x.com" }), "Switched to Home / X"), "Switched to Home / X");
    }

    #[test]
    fn steps_lose_the_notes_and_are_in_the_past() {
        for (tool, title, plain) in [
            ("click", "Clicking \"Dark\" (212ms)", "Clicked “Dark”"),
            ("click_number", "Clicking #3 \"Send\" (90ms)", "Clicked “Send”"),
            ("type_text", "local · Typing \"hi\"", "Typed “hi”"),
            ("open_app", "Stream · Focused hi - Google Search", "Switched to hi - Google Search"),
            ("open_app", "Opening Music (40ms)", "Opened Music"),
            ("hotkey", "Pressing Cmd+T", "Pressed Cmd+T"),
            ("screenshot", "Captured 480p window (70KB) (49ms)", "Looked at the screen"),
            ("inspect", "Inspecting UIA DOM (120ms)", "Looked at the screen"),
            ("open_path", "Opening Report (final) (8ms)", "Opened Report (final)"),
            ("window_control", "minimize \"Inbox\" (24ms)", "Minimized “Inbox”"),
            ("window_control", "focus \"Notes\"", "Switched to “Notes”"),
            ("something_new", "Did a thing", "Did a thing"),
        ] {
            assert_eq!(on(tool, Value::Null, title), plain, "{title}");
        }
        assert_eq!(step("Clicking \"OK\"", None), "Clicked “OK”");
    }
}
