//! What the Mac window shows, as JSON. Field names match macos/WindowState.swift.
use super::native::Switch;
use super::*;
use serde_json::{json, Map, Value};

/// The list shows this many tasks, the newest first.
const LISTED_RUNS: usize = 24;
/// A picture of a busy screen is long. "Copy" still copies all of it.
const SHOWN_CHARS: usize = 6_000;

pub(super) fn screen(s: &CompanionState) -> Value {
    let live = &s.live_status;
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "setup": s.setup_page,
        "running": live.running,
        "status": live.status_text,
        "thinking": live.thinking_text,
        "hearing": s.voice_ui.partial_transcript,
        "toast": s.said.as_ref().map(|(id, text)| json!({ "id": id, "text": text })),
        "starting": s.cli_startup,
        "network": live.network_prompt.as_ref().map(|text| json!({
            "title": live.network_badge.as_deref().unwrap_or("Network"),
            "text": text,
        })),
        "lens": s.active_lens_label,
        "runs": visible_runs(s).into_iter().map(run_row).collect::<Vec<_>>(),
        "run": shown_run(s).map(|run| run_page(run, s.details)),
        "details": s.details,
        "shortcut": {
            "keys": s.cfg_snapshot.hotkeys.toggle_notch.split('+').map(str::trim).collect::<Vec<_>>(),
            "recording": s.recording_hotkey,
            "error": s.hotkey_error,
            "taken": s.deps.is_some() && !crate::notch::registered(),
        },
        "model": model(s),
        "claude": claude(s),
        "accounts": accounts(s),
        "voice": voice(s),
        "permissions": s.permissions.list().map(|(name, purpose, page, allowed)| json!({
            "name": name, "purpose": purpose, "page": page, "allowed": allowed,
        })),
        "switches": switches(s),
        "detailedNotch": s.cfg_snapshot.notch_mode == NotchMode::Detailed,
        "networkHealth": {
            "checking": s.network_checking,
            "text": s.network_summary.clone().or_else(|| live.network_badge.clone()),
        },
    })
}

fn switches(s: &CompanionState) -> Map<String, Value> {
    Switch::ALL
        .into_iter()
        .filter_map(|switch| Some((json!(switch).as_str()?.to_owned(), switch.is_on(s).into())))
        .collect()
}

pub(super) fn visible_runs(s: &CompanionState) -> Vec<&RunTrace> {
    s.runs.iter().rev().take(LISTED_RUNS).collect()
}

fn shown_run(s: &CompanionState) -> Option<&RunTrace> {
    if s.composing {
        return None;
    }
    s.selected_run_id
        .as_deref()
        .and_then(|id| s.runs.iter().find(|r| r.run_id == id))
        .or_else(|| s.runs.last())
}

fn run_row(run: &RunTrace) -> Value {
    json!({
        "id": run.run_id,
        "goal": run.goal,
        "started": run.started_at.timestamp_millis(),
        "ms": run.total_ms,
        "success": run.success,
        "commands": run.events.iter().filter(|e| e.kind == TraceEventKind::RunStarted).count(),
        "model": model_name(&run.model),
    })
}

fn run_page(run: &RunTrace, details: bool) -> Value {
    // Only the call names its tool and arguments. The summary shows the result right after it.
    let mut call = None;
    let events: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| {
            call = event.tool_name.as_deref().map(|tool| (tool, event.tool_args.as_ref().unwrap_or(&Value::Null))).or(call);
            if details { Some(detail(event)) } else { summary(event, call) }
        })
        .collect();
    let mut page = run_row(run);
    page["events"] = events.into();
    page
}

/// The part of an event a person wants to read, or `None` for one that is only worth seeing in the details.
fn summary(event: &buadive_core::TraceEvent, call: Option<(&str, &Value)>) -> Option<Value> {
    let content = event.content.as_str();
    let step;
    let (role, text) = match event.kind {
        TraceEventKind::RunStarted => ("you", content.trim_start_matches("Goal: ")),
        // Another model goes on. Shortening his own memory happens under this name as well.
        TraceEventKind::ContextHandoff if event.title.starts_with("Handoff") => ("handoff", content),
        TraceEventKind::WordSteer => ("update", content.split(" | New:").next().unwrap_or_default()
            .trim_start_matches("Full: ").trim_matches('"')),
        // The user pressed Escape before it happened.
        TraceEventKind::ToolResult if content.starts_with("Aborted by") => return None,
        TraceEventKind::ToolResult => {
            step = match content.split_once(" is already in the requested state") {
                Some((control, _)) => format!("{control} was already set"),
                None => super::plain::step(&event.title, call),
            };
            ("action", step.as_str())
        }
        // He goes on after these. How the task ended is always an event of its own.
        TraceEventKind::Error if event.title == "Parse Recovery" => return None,
        TraceEventKind::Error if ["Tool Error", "Stream action failed", "Local action failed"].contains(&event.title.as_str()) =>
            ("action", "That try didn’t work"),
        TraceEventKind::Error => ("error", content),
        // Something else that was asked while he was busy, and what he went back to after it.
        TraceEventKind::StatusUpdate if ["New active task", "Resuming task"].contains(&event.title.as_str()) => ("you", content),
        TraceEventKind::RunCompleted => ("done", content),
        TraceEventKind::RunCancelled => ("stopped", content),
        _ => return None,
    };
    Some(json!({
        "id": event.id, "role": role, "text": truncate(text.trim(), SHOWN_CHARS),
        "tool": call.map(|(tool, _)| tool).filter(|_| role == "action"), "ms": event.duration_ms,
    }))
}

fn detail(event: &buadive_core::TraceEvent) -> Value {
    let (role, code) = match event.kind {
        TraceEventKind::RunStarted => ("Task", false),
        TraceEventKind::ContextHandoff => ("Handoff", false),
        TraceEventKind::ReadinessCheck => ("Ready", false),
        TraceEventKind::LocalDecision => ("Local", false),
        TraceEventKind::WordSteer | TraceEventKind::UserUtterance => ("Heard", false),
        TraceEventKind::DomChangeSteer => ("Change", true),
        TraceEventKind::DomSnapshot => ("Screen", true),
        TraceEventKind::ModelThought => ("Thought", false),
        TraceEventKind::StreamAction => ("Stream", false),
        TraceEventKind::ToolCall => ("Action", false),
        TraceEventKind::ToolResult => ("Result", false),
        TraceEventKind::Verification => ("Check", false),
        TraceEventKind::LensSelection => ("Lens", false),
        TraceEventKind::Error => ("Error", false),
        TraceEventKind::RunCompleted => ("Done", false),
        TraceEventKind::RunCancelled => ("Stopped", false),
        TraceEventKind::StatusUpdate => ("Info", false),
    };
    let arguments = event.tool_args.as_ref().and_then(|args| serde_json::to_string_pretty(args).ok());
    json!({
        "id": event.id, "role": role, "code": code, "step": event.step, "title": event.title,
        "text": truncate(event.content.trim(), SHOWN_CHARS), "arguments": arguments,
        "tool": event.tool_name, "ms": event.duration_ms, "at": event.timestamp.timestamp_millis(),
    })
}

/// "Claude Sonnet 5.6" for a model the app knows, else the id as it is.
fn model_name(id: &str) -> String {
    fallback_models(&ProviderKind::Claude)
        .into_iter()
        .find(|m| m.id == id)
        .map_or_else(|| id.to_owned(), |m| m.name)
}

fn model(s: &CompanionState) -> Value {
    let models: Vec<_> = provider_models(s)
        .iter()
        .map(|m| json!({ "id": m.id, "name": m.name, "about": m.description }))
        .collect();
    let efforts: Vec<_> = supported_efforts(s)
        .iter()
        .map(|e| json!({ "id": e.as_str(), "name": if *e == ReasoningEffort::XHigh { "Extra High" } else { e.label() } }))
        .collect();
    json!({
        "id": s.cfg_snapshot.model,
        "name": s.cfg_snapshot.model_display_name(),
        "effort": s.cfg_snapshot.reasoning_effort.as_str(),
        "models": models,
        "efforts": efforts,
        "refreshing": s.discovering_providers,
    })
}

fn claude(s: &CompanionState) -> Value {
    let claude = s.providers.iter().find(|p| p.kind == ProviderKind::Claude);
    let (_, help) = claude_status(claude);
    let help = match &s.connecting {
        Some(_) if s.logging_out => help,
        Some(_) if claude.is_some_and(|p| p.installed) => "Finish in Terminal and your browser.",
        Some(_) => "Terminal is getting it. This can take a few minutes.",
        None => help,
    };
    let busy = s.connecting.is_some() || s.live_status.running || s.test_running || s.discovering_providers;
    let shared = crate::dependencies::shared_login(&ProviderKind::Claude, s.cfg_snapshot.account_id(&ProviderKind::Claude));
    let signed_in = claude.and_then(|p| p.signed_in);
    let installed = claude.is_some_and(|p| p.installed);
    let status = match (installed, signed_in) {
        _ if claude.is_none() => "Looking for Claude Code",
        (false, _) => "Claude Code is not installed",
        (true, Some(true)) => "Signed in with Claude Code",
        (true, Some(false)) => "Not signed in",
        (true, None) => "Checking Claude Code",
    };
    json!({
        "status": status,
        "help": s.connection_note.as_deref().unwrap_or(help),
        "installed": installed,
        "signedIn": signed_in,
        "email": claude.and_then(|p| p.account_email.as_deref()),
        "planUse": s.plan_use.as_deref().map(|line| line.trim_start_matches("Plan use  ·  ").replace("  ·  ", ", ")),
        "connect": claude.filter(|_| signed_in != Some(true)).map(|p| match connect_verb(s, p) {
            "Sign in" => "Sign In",
            "Setup guide" => "Setup Guide",
            verb => verb,
        }),
        "connecting": s.connecting.is_some(),
        "busy": busy,
        // The default sign-in belongs to Claude Code, which other apps share.
        "canSignOut": installed && !shared && signed_in != Some(false),
    })
}

fn accounts(s: &CompanionState) -> Vec<Value> {
    let current = s.cfg_snapshot.account_id(&ProviderKind::Claude);
    std::iter::once((None, "Claude Code"))
        .chain(s.cfg_snapshot.accounts.iter().filter(|a| a.kind == ProviderKind::Claude).map(|a| (Some(a.id), a.name.as_str())))
        .map(|(id, name)| json!({ "id": id, "name": name, "selected": id == current }))
        .collect()
}

fn voice(s: &CompanionState) -> Value {
    let ui = &s.voice_ui;
    let size = |model| crate::install::download_mb(model, s.runtime_ready(model));
    // On a Mac Moonshine is the default, so Cohere is offered for its languages.
    let more_languages = ui.ready && s.speech_installed && s.speech_model == SpeechModel::Moonshine
        && SpeechModel::Cohere2Nano.installed_path().is_none();
    json!({
        "ready": ui.ready,
        "listening": ui.listening,
        "microphone": ui.mic_name,
        // Without a speech model there is nothing to repair yet, only the install.
        "error": ui.last_error.as_ref().filter(|_| s.speech_installed),
        "engine": ui.backend_label,
        "checking": ui.last_error.is_none()
            && (ui.backend_label.starts_with("Initializing") || ui.backend_label.starts_with("Loading")),
        "model": SpeechModel::ALL.iter().position(|m| *m == s.speech_model),
        "models": SpeechModel::ALL.map(|m| json!({ "name": m.label(), "languages": languages(m) })),
        "installed": s.speech_installed,
        "installing": s.installing,
        "installError": s.setup_error,
        "size": size(s.speech_model),
        "moreLanguages": more_languages.then(|| size(SpeechModel::Cohere2Nano)),
        "inputs": s.input_devices,
        "input": s.cfg_snapshot.voice.input_device.as_deref().map(str::trim).filter(|name| !name.is_empty()),
        "idleSeconds": s.cfg_snapshot.voice.idle_unload_secs,
        "choosesVietnamese": s.speech_model == SpeechModel::Cohere2Nano,
    })
}

fn languages(model: SpeechModel) -> &'static str {
    match model {
        SpeechModel::Cohere2Nano => "14 languages",
        SpeechModel::Moonshine => "English",
        SpeechModel::GigaAm => "Russian and English",
        SpeechModel::Qwen3Asr => "Indonesian and English",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_keeps_what_was_said_and_done() {
        let page = screen(&CompanionState::preview_demo());
        let roles: Vec<_> = page["run"]["events"].as_array().unwrap().iter().map(|e| e["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["update", "action", "done"]);
        assert_eq!(page["run"]["events"][0]["text"], "open youtube and go to mrbeast");
        assert_eq!(page["run"]["events"][1]["tool"], "open_url");
        assert_eq!(page["run"]["events"][1]["text"], "Opened youtube.com");
    }

    #[test]
    fn the_summary_says_only_what_really_happened() {
        use buadive_core::TraceEvent;
        let on = |kind, title: &str, content: &str| {
            summary(&TraceEvent::new(1, kind, title, content), Some(("click", &Value::Null)))
                .map(|e| (e["role"].as_str().unwrap().to_owned(), e["text"].as_str().unwrap().to_owned()))
        };
        let is = |role: &str, text: &str| Some((role.to_owned(), text.to_owned()));
        let result = || TraceEventKind::ToolResult;
        assert_eq!(on(result(), "Clicking \"Send\" (9ms)", "Clicked at 1,2"), is("action", "Clicked “Send”"));
        assert_eq!(on(result(), "Clicking \"Send\" (9ms)", "Aborted by user override."), None);
        assert_eq!(on(result(), "Toggling \"Dark\"", "Dark is already in the requested state"), is("action", "Dark was already set"));
        assert_eq!(on(TraceEventKind::Error, "Tool Error", "click: no such node 0x3f"), is("action", "That try didn’t work"));
        assert_eq!(on(TraceEventKind::Error, "Parse Recovery", "Raw output: {"), None);
        assert_eq!(on(TraceEventKind::Error, "Provider limit", "Limit reached."), is("error", "Limit reached."));
        assert_eq!(on(TraceEventKind::RunCompleted, "Needs Input", "Which Sam?"), is("done", "Which Sam?"));
        assert_eq!(on(TraceEventKind::StatusUpdate, "New active task", "open Mail"), is("you", "open Mail"));
        assert_eq!(on(TraceEventKind::StatusUpdate, "Ready", ""), None);
        assert_eq!(on(TraceEventKind::ContextHandoff, "Pre-compacted context swapped (0ms stall)", "Swapped"), None);
        assert_eq!(on(TraceEventKind::ContextHandoff, "Handoff · Sonnet → Opus", "Opus goes on"), is("handoff", "Opus goes on"));
    }

    #[test]
    fn the_details_show_every_event_with_its_arguments() {
        let mut s = CompanionState::preview_demo();
        s.details = true;
        let page = screen(&s);
        let events = page["run"]["events"].as_array().unwrap();
        assert_eq!(events.len(), s.runs[0].events.len());
        assert!(events.iter().any(|e| e["arguments"].as_str().is_some_and(|a| a.contains("@MrBeast"))));
    }

    #[test]
    fn a_long_event_is_cut_for_the_window_only() {
        let mut s = CompanionState::preview_demo();
        s.details = true;
        s.runs[0].events[0].content = "é".repeat(SHOWN_CHARS * 2);
        let text = screen(&s)["run"]["events"][0]["text"].as_str().unwrap().chars().count();
        assert_eq!(text, SHOWN_CHARS);
    }

    #[test]
    fn the_shared_sign_in_is_never_offered_for_sign_out() {
        let mut s = CompanionState::preview_demo();
        assert_eq!(screen(&s)["claude"]["canSignOut"], false);
        s.cfg_snapshot.add_account(ProviderKind::Claude, "Work", "claude-opus-5-6").unwrap();
        assert_eq!(screen(&s)["claude"]["canSignOut"], true);
        assert_eq!(screen(&s)["accounts"][1]["selected"], true);
    }

    #[test]
    fn nothing_is_said_about_claude_code_before_the_first_look() {
        let mut s = CompanionState::preview_demo();
        s.providers.clear();
        assert_eq!(screen(&s)["claude"]["status"], "Looking for Claude Code");
        assert!(screen(&s)["claude"]["signedIn"].is_null());
    }

    #[test]
    fn a_missing_claude_code_is_offered_for_install_then_for_sign_in() {
        let mut s = CompanionState::preview_demo();
        s.providers[0].installed = false;
        s.providers[0].signed_in = None;
        let claude = |s: &CompanionState| screen(s)["claude"].clone();
        assert_eq!(claude(&s)["connect"], "Install");
        assert_eq!(claude(&s)["installed"], false);
        s.connecting = Some(ProviderKind::Claude);
        assert_eq!((&claude(&s)["connect"], &claude(&s)["busy"]), (&json!("Installing…"), &json!(true)));
        s.connecting = None;
        s.providers[0].installed = true;
        s.providers[0].signed_in = Some(false);
        assert_eq!(claude(&s)["connect"], "Sign In");
        s.providers[0].signed_in = Some(true);
        assert!(claude(&s)["connect"].is_null());
    }

    #[test]
    fn a_failed_install_says_so_until_the_next_try() {
        let mut s = CompanionState::preview_demo();
        s.connection_note = Some("The install did not finish.".into());
        assert_eq!(screen(&s)["claude"]["help"], "The install did not finish.");
    }

    #[test]
    fn every_switch_is_sent() {
        assert_eq!(screen(&CompanionState::preview_demo())["switches"].as_object().unwrap().len(), Switch::ALL.len());
    }
}
