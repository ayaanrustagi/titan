//! Dive 3 built-in MCP server (`buadive mcp` stdio AND `buadive mcp --http 127.0.0.1:8787`
//! Streamable HTTP transport — implements GitHub Issue #5!).
//!
//! Exposes Titan's pure-Rust Windows UIA observation, execution, Dive Lens, status,
//! and emergency-stop controls to Claude Code, Codex, Antigravity, Cursor, OpenCode,
//! and T3 Code over standard JSON-RPC 2.0 `stdio` or localhost Streamable HTTP —
//! enforcing `excluded_apps`, `stale_target` re-verification, `confirm_dialog_enabled`,
//! and emergency cancellation on every call!
//!
//! HTTP answers only programs on this computer that send the token from the settings folder.

use anyhow::{Context, Result};
use buadive_agent::harness::with_drag_source;
use buadive_agent::ToolExecutor;
use buadive_core::{AppConfig, SteeringHub};
use buadive_cursor::{emergency_release_all_inputs, AppCatalog, DiveLensStore};
use buadive_uia::{UiaEngine, WindowInfo};
use serde_json::{json, Value};
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::SystemTime;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

pub fn mcp_tool_catalog() -> Value {
    json!([
        {
            "name": "desktop_observe",
            "description": "Observe the active Windows foreground window via UI Automation (UIA) DOM (respects excluded_apps and redacts password fields).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "max_nodes": { "type": "integer", "default": 90, "minimum": 10, "maximum": 200 }
                }
            }
        },
        {
            "name": "desktop_act",
            "description": "Execute a single Titan desktop tool (click, type_text, open_url, open_app, switch_tab, hotkey, scroll, screenshot, show_numbers, click_number, etc.) with live UIA stale_target and privacy guards.",
            "inputSchema": {
                "type": "object",
                "required": ["tool"],
                "properties": {
                    "tool": { "type": "string" },
                    "args": { "type": "object", "default": {} }
                }
            }
        },
        {
            "name": "desktop_lens",
            "description": "Inspect the current Dive Lens visual region selection of this server, if active. Selections made in the Titan app are not shared.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "desktop_status",
            "description": "Return Titan version, foreground window metadata, and active privacy/safety settings.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "desktop_stop",
            "description": "Immediately cancel active automation and release all held synthetic mouse/keyboard inputs.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

fn tool_text_result(text: impl Into<String>, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": is_error
    })
}

/// Handles protocol-level JSON-RPC messages (`initialize`, `ping`, `tools/list`, notifications)
/// purely deterministically without touching the OS desktop. Returns `None` for notifications
/// or `Some(Err(tool_call))` when the request requires live `tools/call` dispatch.
pub fn handle_protocol_message(msg: &Value) -> Result<Option<Value>, (Value, String, Value)> {
    let method = msg.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = msg.get("id").cloned();

    // Notifications (no `id`) never get a response per JSON-RPC 2.0
    if id.is_none() || method.starts_with("notifications/") {
        return Ok(None);
    }
    let id = id.unwrap();

    match method {
        "initialize" => Ok(Some(jsonrpc_ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": {
                    "name": "buadive",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        ))),
        "ping" => Ok(Some(jsonrpc_ok(id, json!({})))),
        "tools/list" => Ok(Some(jsonrpc_ok(id, json!({ "tools": mcp_tool_catalog() })))),
        "tools/call" => {
            let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            Err((id, name, args))
        }
        other => Ok(Some(jsonrpc_err(
            id,
            -32601,
            format!("Method not found: {other}"),
        ))),
    }
}

/// One desktop, shared by all calls and connections.
struct Desktop {
    executor: ToolExecutor,
    hub: SteeringHub,
    lens: DiveLensStore,
    cfg: parking_lot::Mutex<AppConfig>,
    /// When the settings read last were saved.
    saved: parking_lot::Mutex<Option<SystemTime>>,
    /// Two actions at once would fight over the pointer and the keyboard.
    acting: tokio::sync::Mutex<()>,
}

impl Desktop {
    fn start() -> Result<Self> {
        Ok(Self {
            executor: ToolExecutor::new(UiaEngine::start()?, None, AppCatalog::new_indexed()),
            hub: SteeringHub::new(),
            lens: DiveLensStore::new(),
            cfg: parking_lot::Mutex::new(AppConfig::load()),
            saved: parking_lot::Mutex::new(last_saved()),
            acting: tokio::sync::Mutex::new(()),
        })
    }

    /// The settings as they are now. The person can change them while a client stays connected.
    fn settings(&self) -> AppConfig {
        let mut cfg = self.cfg.lock();
        // Read before the settings, so a save in between counts next time.
        let saved = last_saved();
        let now = reloaded(&cfg, AppConfig::load_from(&AppConfig::config_path()));
        if asks_again(&now, std::mem::replace(&mut *self.saved.lock(), saved), saved) {
            crate::confirm::BYPASS.store(false, Ordering::Relaxed);
        }
        *cfg = now.clone();
        now
    }
}

fn last_saved() -> Option<SystemTime> {
    std::fs::metadata(AppConfig::config_path()).and_then(|file| file.modified()).ok()
}

/// "Allow All" ends with the next save that leaves asking on. The person may have switched asking off
/// and on again between two calls, which the settings themselves do not show.
fn asks_again(now: &AppConfig, seen: Option<SystemTime>, saved: Option<SystemTime>) -> bool {
    now.confirm_dialog_enabled && seen != saved
}

/// A settings file that is missing or damaged changes nothing. The defaults would forget the apps
/// that the person excluded.
fn reloaded(current: &AppConfig, saved: Result<Option<AppConfig>>) -> AppConfig {
    match saved {
        Ok(Some(saved)) => saved,
        Ok(None) => current.clone(),
        Err(err) => {
            tracing::warn!("Keeping the last settings: {err:#}");
            current.clone()
        }
    }
}

/// Titan's own window holds the switches that decide what a client may do.
fn is_own_window(window: &WindowInfo) -> bool {
    buadive_uia::is_self_process(&window.process_name)
}

const OWN_WINDOW: &str = "Blocked: Titan's own window is in front, and clients may not read or use it. Open another app first.";

/// The window in front, with only the app name when the person excluded it.
fn foreground_status(cfg: &AppConfig, window: &WindowInfo) -> Value {
    if cfg.is_app_excluded(&window.process_name, &window.title) {
        return json!({ "process_name": window.process_name, "excluded": true });
    }
    json!({
        "title": window.title,
        "process_name": window.process_name,
        "hwnd": window.hwnd,
        "excluded": false
    })
}

/// The tools a model may plan with, plus the number badges, which only MCP clients call by name.
fn is_desktop_tool(tool: &str) -> bool {
    buadive_providers::is_allowed_tool(tool) || matches!(tool, "show_numbers" | "hide_numbers" | "click_number")
}

/// Tools that neither read nor touch a window can run when the front one is unknown.
fn needs_window(tool: &str) -> bool {
    !matches!(
        tool,
        "open_url" | "open_app" | "open_path" | "list_apps" | "list_files" | "list_windows" | "read_file"
            | "memory_save" | "memory_search" | "memory_read" | "clear_annotations" | "hide_numbers"
    )
}

/// `epoch` is the hub's `cancel_epoch` when the call arrived, so a stop also reaches calls that
/// still wait for their turn.
async fn dispatch_tool_call(desktop: &Desktop, name: &str, args: &Value, epoch: u64) -> Value {
    let Desktop { executor, hub, lens, acting, .. } = desktop;
    match name {
        "desktop_stop" => {
            hub.request_cancel();
            let (keys, buttons) = emergency_release_all_inputs();
            tool_text_result(
                format!(
                    "Stopped active automation and released {keys} key(s), {buttons} mouse button(s)."
                ),
                false,
            )
        }
        "desktop_status" => {
            let cfg = desktop.settings();
            let fg = executor.uia.foreground_window_info().await.ok();
            let payload = json!({
                "version": env!("CARGO_PKG_VERSION"),
                "set_of_mark_enabled": cfg.set_of_mark_enabled,
                "confirm_dialog_enabled": cfg.confirm_dialog_enabled,
                "excluded_apps_count": cfg.excluded_apps.len(),
                "foreground": fg.map(|w| foreground_status(&cfg, &w))
            });
            tool_text_result(serde_json::to_string_pretty(&payload).unwrap_or_default(), false)
        }
        "desktop_lens" => match lens.current() {
            Some(sel) => tool_text_result(
                format!(
                    "Active Dive Lens selection: mode={:?}, bounds={:?}",
                    sel.mode,
                    sel.gesture.physical_bounds()
                ),
                false,
            ),
            None => tool_text_result("No active Dive Lens selection in this server.", false),
        },
        "desktop_observe" => {
            let max_nodes = args
                .get("max_nodes")
                .and_then(|v| v.as_u64())
                .unwrap_or(90)
                .clamp(10, 200) as usize;
            match executor.snapshot(&desktop.settings(), max_nodes).await {
                Ok(snap) if is_own_window(&snap.window) => tool_text_result(OWN_WINDOW, true),
                Ok(snap) => {
                    if snap.is_excluded_window {
                        tool_text_result(
                            format!(
                                "Blocked: '{}' is in privacy excluded_apps.",
                                snap.window.process_name
                            ),
                            true,
                        )
                    } else {
                        tool_text_result(snap.to_compact_prompt(max_nodes), false)
                    }
                }
                Err(e) => tool_text_result(format!("Observation failed: {e:#}"), true),
            }
        }
        "desktop_act" => {
            let Some(tool) = args.get("tool").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                return tool_text_result("Missing required string field 'tool'.", true);
            };
            if !is_desktop_tool(tool) {
                return tool_text_result(format!("Unknown desktop tool '{tool}'."), true);
            }
            let tool_args = args.get("args").cloned().unwrap_or_else(|| json!({}));
            let stopped = || tool_text_result(format!("Stopped '{tool}'."), true);
            let _acting = acting.lock().await;
            hub.reset_for_run();
            if hub.cancel_epoch() != epoch {
                return stopped();
            }
            let cfg = desktop.settings();
            let snap = match executor.snapshot(&cfg, 90).await {
                Ok(snap) => Some(snap),
                Err(_) if !needs_window(tool) => None,
                Err(e) => {
                    return tool_text_result(
                        format!("Blocked: the active window could not be checked against excluded_apps. {e:#}"),
                        true,
                    );
                }
            };
            if let Some(ref s) = snap {
                if needs_window(tool) && is_own_window(&s.window) {
                    return tool_text_result(OWN_WINDOW, true);
                }
                if s.is_excluded_window {
                    return tool_text_result(
                        format!(
                            "Blocked: '{}' is in privacy excluded_apps.",
                            s.window.process_name
                        ),
                        true,
                    );
                }
            }
            let approval = if cfg.confirm_dialog_enabled {
                executor.approval_label(tool, &tool_args, snap.as_ref())
            } else {
                None
            };
            let was_asked = approval.is_some();
            if let Some(label) = approval {
                let req = crate::confirm::ConfirmRequest {
                    action: format!("MCP · {tool} \"{label}\""),
                    target: snap
                        .as_ref()
                        .map(|s| s.window.title.clone())
                        .unwrap_or_else(|| "Active window".into()),
                    detail: with_drag_source(tool, tool_args.clone(), snap.as_ref()).to_string(),
                };
                let asking = hub.clone();
                let approved = tokio::task::spawn_blocking(move || {
                    crate::confirm::approved(&req, None, Some(asking))
                })
                .await
                .unwrap_or(false);
                if !approved {
                    return tool_text_result(
                        format!("Blocked: consequential MCP action '{tool}' denied by user."),
                        true,
                    );
                }
            }
            let run = async {
                if was_asked {
                    executor.check_approved_points(tool, &tool_args, snap.as_ref()).await?;
                }
                executor.execute_observed(tool, &tool_args, snap.as_ref(), &cfg, true, Some(hub.clone())).await
            };
            let result = tokio::select! {
                biased;
                _ = hub.cancelled() => {
                    emergency_release_all_inputs();
                    return stopped();
                }
                result = run => result,
            };
            match result {
                Ok(exec) => tool_text_result(
                    format!("{} ({}ms)\n{}", exec.summary, exec.duration_ms, exec.output),
                    false,
                ),
                Err(e) => tool_text_result(format!("Action failed: {e:#}"), true),
            }
        }
        other => tool_text_result(format!("Unknown MCP tool '{other}'"), true),
    }
}

fn write_message(message: &Value) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", serde_json::to_string(message)?)?;
    stdout.flush()?;
    Ok(())
}

/// Runs the newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout until EOF.
pub async fn run_stdio_server() -> Result<()> {
    let desktop = Arc::new(Desktop::start()?);
    // Calls run in order on a task of their own, so `desktop_stop` is read while one is running.
    let (queue, mut calls) = tokio::sync::mpsc::unbounded_channel::<(Value, String, Value, u64)>();
    let worker = tokio::spawn({
        let desktop = Arc::clone(&desktop);
        async move {
            while let Some((id, name, args, epoch)) = calls.recv().await {
                let result = dispatch_tool_call(&desktop, &name, &args, epoch).await;
                write_message(&jsonrpc_ok(id, result))?;
            }
            anyhow::Ok(())
        }
    });

    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                write_message(&jsonrpc_err(Value::Null, -32700, format!("Parse error: {e}")))?;
                continue;
            }
        };
        let epoch = desktop.hub.cancel_epoch();
        match handle_protocol_message(&msg) {
            Ok(Some(reply)) => write_message(&reply)?,
            Ok(None) => {}
            Err((id, name, args)) if name == "desktop_stop" => {
                let result = dispatch_tool_call(&desktop, &name, &args, epoch).await;
                write_message(&jsonrpc_ok(id, result))?;
            }
            Err((id, name, args)) => {
                let _ = queue.send((id, name, args, epoch));
            }
        }
    }
    drop(queue);
    worker.await?
}

/// The request line and headers of an HTTP/1.1 request, and where its body starts.
fn split_head(raw: &[u8]) -> Option<(&str, usize)> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    Some((std::str::from_utf8(&raw[..split]).ok()?, split + 4))
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

fn content_length(head: &str) -> usize {
    header(head, "content-length").and_then(|v| v.parse().ok()).unwrap_or(0)
}

fn is_local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|local| name.eq_ignore_ascii_case(local))
}

/// Why a request may not be answered. A web page can reach a loopback port too, but it sends its
/// own `Origin` or host name, and other accounts can't read the token.
fn refusal(raw: &[u8], token: &str) -> Option<(&'static str, &'static str)> {
    let (head, _) = split_head(raw)?;
    if header(head, "origin").is_some() || !header(head, "host").is_some_and(is_local_host) {
        return Some(("403 Forbidden", "Only programs on this computer may connect"));
    }
    let sent = header(head, "authorization").and_then(|v| v.strip_prefix("Bearer "));
    if !head.starts_with("GET ") && sent.map(str::trim) != Some(token) {
        return Some(("401 Unauthorized", "Send the header 'Authorization: Bearer <token>'"));
    }
    None
}

/// The token HTTP clients must send. It is kept, so that a client needs setting up only once.
fn http_token(file: &Path) -> Result<String> {
    let saved = std::fs::read_to_string(file).unwrap_or_default();
    if saved.trim().len() >= 32 {
        return Ok(saved.trim().to_string());
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let token = buadive_core::Uuid::new_v4().simple().to_string();
    let _ = std::fs::remove_file(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(file)
        .and_then(|mut f| f.write_all(token.as_bytes()))
        .with_context(|| format!("Could not write {}", file.display()))?;
    Ok(token)
}

async fn loopback_address(bind_addr: &str) -> Result<SocketAddr> {
    tokio::net::lookup_host(bind_addr)
        .await
        .with_context(|| format!("'{bind_addr}' is not an address and port"))?
        .find(|addr| addr.ip().is_loopback())
        .with_context(|| format!("The MCP server only listens on this computer, not on '{bind_addr}'. Use 127.0.0.1"))
}

/// Parses a single HTTP/1.1 request buffer into `(method, path, body_bytes)`.
pub fn parse_http_request(raw: &[u8]) -> Option<(String, String, Vec<u8>)> {
    let (head, body_start) = split_head(raw)?;
    let req_line = head.lines().next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let content_len = content_length(head);
    let body = if content_len > 0 && raw.len() >= body_start {
        raw[body_start..raw.len().min(body_start.saturating_add(content_len))].to_vec()
    } else if raw.len() > body_start {
        raw[body_start..].to_vec()
    } else {
        Vec::new()
    };
    Some((method, path, body))
}

/// Runs the Streamable HTTP MCP transport (`POST /mcp`, `GET /health`) bound to `bind_addr`
/// (loopback only, `127.0.0.1:8787` by default).
pub async fn run_http_server(bind_addr: String) -> Result<()> {
    let address = loopback_address(&bind_addr).await?;
    let token_file = AppConfig::config_path().with_file_name("mcp-token");
    let token: Arc<str> = http_token(&token_file)?.into();
    let desktop = Arc::new(Desktop::start()?);

    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("Failed to bind MCP Streamable HTTP server on {bind_addr}"))?;
    tracing::info!("Titan MCP Streamable HTTP listening on http://{bind_addr}/mcp");
    eprintln!("Titan MCP Streamable HTTP listening on http://{bind_addr}/mcp");
    eprintln!("Clients must send 'Authorization: Bearer <token>'. The token is in {}", token_file.display());

    loop {
        let (mut stream, _) = listener.accept().await?;
        let desktop = Arc::clone(&desktop);
        let token = Arc::clone(&token);
        tokio::spawn(async move {
            let mut buf = Vec::with_capacity(4096);
            let mut tmp = [0u8; 4096];
            let mut expected_total: Option<usize> = None;
            loop {
                let n = match tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    stream.read(&mut tmp),
                )
                .await
                {
                    Ok(Ok(0)) | Err(_) | Ok(Err(_)) => break,
                    Ok(Ok(n)) => n,
                };
                buf.extend_from_slice(&tmp[..n]);
                if expected_total.is_none() {
                    expected_total = split_head(&buf)
                        .map(|(head, body_start)| body_start.saturating_add(content_length(head)));
                }
                if let Some(tot) = expected_total {
                    if buf.len() >= tot {
                        break;
                    }
                }
                if buf.len() > 2 * 1024 * 1024 {
                    break;
                }
            }

            let (status, body) = match (refusal(&buf, &token), parse_http_request(&buf)) {
                (Some((status, reason)), _) => (status, json!({ "error": reason }).to_string()),
                (None, Some((method, path, _))) if method == "GET" && (path == "/health" || path == "/") => (
                    "200 OK",
                    json!({"ok": true, "server": "buadive", "version": env!("CARGO_PKG_VERSION"), "endpoint": "/mcp"}).to_string(),
                ),
                (None, Some((method, path, raw_body))) if method == "POST" && (path == "/mcp" || path == "/") => {
                    match serde_json::from_slice::<Value>(&raw_body) {
                        Ok(msg) => {
                            let reply = match handle_protocol_message(&msg) {
                                Ok(Some(v)) => Some(v),
                                Ok(None) => None,
                                Err((id, name, args)) => {
                                    let epoch = desktop.hub.cancel_epoch();
                                    let res = dispatch_tool_call(&desktop, &name, &args, epoch).await;
                                    Some(jsonrpc_ok(id, res))
                                }
                            };
                            match reply {
                                Some(v) => ("200 OK", serde_json::to_string(&v).unwrap_or_default()),
                                None => ("202 Accepted", String::new()),
                            }
                        }
                        Err(e) => (
                            "400 Bad Request",
                            serde_json::to_string(&jsonrpc_err(Value::Null, -32700, format!("Parse error: {e}")))
                                .unwrap_or_default(),
                        ),
                    }
                }
                _ => ("404 Not Found", r#"{"error":"Use POST /mcp or GET /health"}"#.into()),
            };

            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes()).await;
            let _ = stream.shutdown().await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_protocol_handles_initialize_tools_list_notifications_and_tool_call() {
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}});
        let resp = handle_protocol_message(&init).unwrap().unwrap();
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["serverInfo"]["name"], "buadive");
        assert_eq!(resp["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        let notif = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        assert!(handle_protocol_message(&notif).unwrap().is_none());

        let list = json!({"jsonrpc":"2.0","id":2,"method":"tools/list"});
        let list_resp = handle_protocol_message(&list).unwrap().unwrap();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(
            names,
            vec![
                "desktop_observe",
                "desktop_act",
                "desktop_lens",
                "desktop_status",
                "desktop_stop"
            ]
        );

        let call = json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{"name":"desktop_stop","arguments":{}}
        });
        let (id, name, _args) = handle_protocol_message(&call).unwrap_err();
        assert_eq!(id, 3);
        assert_eq!(name, "desktop_stop");

        let raw_http = b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:8787\r\nContent-Length: 42\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}  ";
        let (method, path, body) = parse_http_request(raw_http).unwrap();
        assert_eq!(method, "POST");
        assert_eq!(path, "/mcp");
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["method"], "ping");
    }

    fn request(method: &str, headers: &str) -> Vec<u8> {
        format!("{method} /mcp HTTP/1.1\r\n{headers}\r\n").into_bytes()
    }

    #[test]
    fn http_answers_only_local_programs_with_the_token() {
        let status = |method: &str, headers: &str| refusal(&request(method, headers), "secret").map(|(s, _)| &s[..3]);
        let auth = "Authorization: Bearer secret\r\n";
        for host in ["127.0.0.1:8787", "localhost:8787", "LOCALHOST", "[::1]:8787", "[::1]"] {
            assert_eq!(status("POST", &format!("Host: {host}\r\n{auth}")), None, "{host}");
        }
        // DNS rebinding keeps the name of the attacker's site.
        for host in ["evil.example:8787", "127.0.0.1.evil.example", "localhost:8787:evil", ""] {
            assert_eq!(status("POST", &format!("Host: {host}\r\n{auth}")), Some("403"), "{host}");
        }
        assert_eq!(status("POST", auth), Some("403"));
        for origin in ["https://evil.example", "null", "http://localhost:3000"] {
            assert_eq!(status("POST", &format!("Host: localhost\r\nOrigin: {origin}\r\n{auth}")), Some("403"));
        }
        for wrong in ["", "Authorization: Bearer other\r\n", "Authorization: secret\r\n"] {
            assert_eq!(status("POST", &format!("Host: localhost\r\n{wrong}")), Some("401"), "{wrong}");
        }
        assert_eq!(status("GET", "Host: localhost\r\n"), None);
    }

    #[test]
    fn the_http_token_is_private_and_survives_a_restart() -> Result<()> {
        let folder = std::env::temp_dir().join(format!("bua-mcp-token-{}", std::process::id()));
        let file = folder.join("mcp-token");
        let token = http_token(&file)?;
        assert!(token.len() >= 32);
        assert_eq!(http_token(&file)?, token);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
        }
        std::fs::write(&file, "")?;
        assert!(http_token(&file)?.len() >= 32, "an empty file must not turn the check off");
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }

    #[tokio::test]
    async fn http_listens_only_on_loopback() {
        for local in ["127.0.0.1:8787", "[::1]:8787"] {
            assert!(loopback_address(local).await.is_ok(), "{local}");
        }
        for open in ["0.0.0.0:8787", "[::]:8787", "192.168.1.5:8787", "8787"] {
            assert!(loopback_address(open).await.is_err(), "{open}");
        }
    }

    #[test]
    fn allow_all_ends_when_the_settings_are_saved_with_asking_on() {
        let mut cfg = AppConfig::default();
        let before = SystemTime::UNIX_EPOCH;
        let after = before + std::time::Duration::from_secs(1);
        assert!(!asks_again(&cfg, Some(before), Some(before)), "nothing was saved");
        // Switched off and on again between two calls: the settings look the same as before.
        assert!(asks_again(&cfg, Some(before), Some(after)));
        assert!(asks_again(&cfg, None, Some(after)), "the first save");
        cfg.confirm_dialog_enabled = false;
        assert!(!asks_again(&cfg, Some(before), Some(after)));
    }

    #[test]
    fn a_failed_reload_keeps_the_apps_that_were_excluded() {
        let mut current = AppConfig::default();
        current.excluded_apps = vec!["Diary".into()];
        let mut saved = AppConfig::default();
        saved.excluded_apps = vec!["Diary".into(), "Bank".into()];
        assert_eq!(reloaded(&current, Ok(Some(saved))).excluded_apps, ["Diary", "Bank"]);
        assert_eq!(reloaded(&current, Ok(None)).excluded_apps, ["Diary"]);
        assert_eq!(reloaded(&current, Err(anyhow::anyhow!("half a file"))).excluded_apps, ["Diary"]);
    }

    #[test]
    fn the_title_of_an_excluded_window_is_not_reported() {
        let mut cfg = AppConfig::default();
        cfg.excluded_apps = vec!["Diary".into()];
        let window = |app: &str| WindowInfo { process_name: app.into(), title: "My secret".into(), hwnd: 7, ..Default::default() };
        assert_eq!(foreground_status(&cfg, &window("Diary")), json!({"process_name": "Diary", "excluded": true}));
        let shown = foreground_status(&cfg, &window("Notes"));
        assert_eq!((&shown["title"], &shown["hwnd"], &shown["excluded"]), (&json!("My secret"), &json!(7), &json!(false)));
    }

    #[test]
    fn only_the_apps_own_process_counts_as_its_window() {
        let window = |app: &str, title: &str| WindowInfo { process_name: app.into(), title: title.into(), ..Default::default() };
        assert!(is_own_window(&window("Titan", "Settings")));
        assert!(is_own_window(&window("buadive", "")));
        assert!(!is_own_window(&window("Safari", "Titan")));
    }

    #[test]
    fn desktop_act_takes_known_tools_and_knows_which_need_a_window() {
        for tool in ["click", "type_text", "open_url", "show_numbers", "click_number"] {
            assert!(is_desktop_tool(tool), "{tool}");
        }
        for tool in ["run_shell", "desktop_act", ""] {
            assert!(!is_desktop_tool(tool), "{tool}");
        }
        for tool in ["click", "type_text", "hotkey", "screenshot", "clipboard_read", "click_number"] {
            assert!(needs_window(tool), "{tool}");
        }
        assert!(!needs_window("open_app"));
    }
}
