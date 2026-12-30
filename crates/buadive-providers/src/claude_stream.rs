use crate::discovery::{account_env, command_for_provider, resolve_executable, signed_in, spawn_cli_command};
use crate::types::{ChatImage, TurnDelta, TurnRequest, TurnResponse};
use anyhow::{anyhow, Context, Result};
use buadive_core::{ProviderKind, ReasoningEffort};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::{mpsc, oneshot, watch, Mutex};

/// Replaces Claude Code's own coding prompt. The agent's instructions follow it.
pub(crate) fn compact_base_prompt() -> String {
    format!("You are Titan, a fast {} desktop automation planner. Reply only with one raw JSON object. Never call built-in CLI tools.", buadive_core::paths::OS)
}

/// Matches the harness, which starts a new session after this many turns.
const MAX_CLAUDE_HISTORY_TURNS: usize = 10;

/// How long Claude may print nothing at all before a turn is abandoned.
const MAX_CLAUDE_SILENCE: Duration = Duration::from_secs(45);

/// The CLI normally confirms an interrupt within 40 ms.
const MAX_INTERRUPT_WAIT: Duration = Duration::from_millis(1500);

/// Plan usage the CLI reports with its replies.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeLimits {
    pub rejected: bool,
    /// Unix seconds at which the limit that applies now resets.
    pub resets_at: i64,
    /// Share of the five-hour and weekly limits used so far, from 0 to 1.
    pub five_hour: Option<f64>,
    pub seven_day: Option<f64>,
}

impl ClaudeLimits {
    fn parse(evt: &Value) -> Option<Self> {
        let info = evt.get("rate_limit_info")?;
        let used = |window: &str| info.pointer(&format!("/unifiedWindows/{window}/utilization")).and_then(Value::as_f64);
        Some(Self {
            rejected: info.get("status").and_then(Value::as_str) == Some("rejected"),
            resets_at: info.get("resetsAt").and_then(Value::as_i64).unwrap_or_default(),
            five_hour: used("five_hour"),
            seven_day: used("seven_day"),
        })
    }

    /// Worded for `detect_quota_or_rate_limit`, which shows the delay to the user.
    fn rejection(&self, now: i64) -> String {
        let minutes = (self.resets_at - now).max(1).unsigned_abs().div_ceil(60);
        match (minutes / 60, minutes % 60) {
            (0, m) => format!("Claude usage limit reached. Resets in {m}m."),
            (h, 0) => format!("Claude usage limit reached. Resets in {h}h."),
            (h, m) => format!("Claude usage limit reached. Resets in {h}h{m}m."),
        }
    }
}

/// A request and its reply. The reply is `None` when the turn was cancelled or failed.
type PastTurn = (String, Option<String>);

#[derive(Debug)]
struct ClaudeTurnDone {
    is_error: bool,
    result_text: String,
    fallback_text: String,
}

struct ActiveClaudeTurn {
    delta_tx: mpsc::UnboundedSender<TurnDelta>,
    fallback_text: String,
    done_tx: Option<oneshot::Sender<ClaudeTurnDone>>,
}

struct LiveClaudeProcess {
    model: String,
    effort: ReasoningEffort,
    stdin: Arc<Mutex<ChildStdin>>,
    active_turn: Arc<Mutex<Option<ActiveClaudeTurn>>>,
    child: Mutex<Option<Child>>,
    /// Messages the process has read in full, answered or interrupted.
    turns_sent: AtomicUsize,
    /// Tells this conversation apart from the one a replacement process starts.
    session: uuid::Uuid,
    /// True from the moment a message is written until its result line arrives.
    busy: watch::Sender<bool>,
    /// A dropped turn may leave half a line in stdin. Nothing can follow it.
    half_written: AtomicBool,
    /// Its output has ended, even if the system has not collected the process yet.
    ended: Arc<AtomicBool>,
    /// Given to the CLI at launch, so it is cached across processes. A chat message is not:
    /// each new session would pay for the whole prompt again.
    system_prompt: String,
    /// Bumped on every line Claude prints, so only a silent turn times out.
    last_line: Arc<parking_lot::Mutex<Instant>>,
}

impl LiveClaudeProcess {
    async fn spawn(
        exe: &Path,
        account: Option<uuid::Uuid>,
        model: &str,
        effort: ReasoningEffort,
        system_prompt: &str,
        use_env: bool,
        limits: Arc<parking_lot::RwLock<Option<ClaudeLimits>>>,
    ) -> Result<Self> {
        let cwd = std::env::temp_dir().join("buadive-claude-cwd");
        let _ = std::fs::create_dir_all(&cwd);

        let args = build_claude_stream_args(model, effort, system_prompt);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut cmd = spawn_cli_command(exe, &arg_refs);
        cmd.current_dir(&cwd)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if use_env {
            cmd.env_clear()
                .envs(account_env(&ProviderKind::Claude, account)?);
        }
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn {} stream-json", exe.display()))?;
        let stdin = Arc::new(Mutex::new(child.stdin.take().unwrap()));
        let stdout = child.stdout.take().unwrap();
        let active_turn: Arc<Mutex<Option<ActiveClaudeTurn>>> = Arc::new(Mutex::new(None));
        let active_bg = Arc::clone(&active_turn);
        let (busy, _) = watch::channel(false);
        let busy_bg = busy.clone();
        let ended = Arc::new(AtomicBool::new(false));
        let ended_bg = Arc::clone(&ended);
        let complaint = Arc::new(parking_lot::Mutex::new(String::new()));
        let complaint_bg = Arc::clone(&complaint);
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() && !line.starts_with("[claude-code:") {
                        *complaint_bg.lock() = line.chars().take(300).collect();
                    }
                }
            });
        }
        let last_line = Arc::new(parking_lot::Mutex::new(Instant::now()));
        let last_line_bg = Arc::clone(&last_line);

        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                *last_line_bg.lock() = Instant::now();
                let trimmed = line.trim();
                if !trimmed.starts_with('{') {
                    continue;
                }
                let Ok(evt) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                match parse_claude_stream_line(&evt) {
                    ClaudeStreamEvent::ThinkingDelta(th) => {
                        let guard = active_bg.lock().await;
                        if let Some(active) = guard.as_ref() {
                            let _ = active.delta_tx.send(TurnDelta::Thought(th));
                        }
                    }
                    ClaudeStreamEvent::TextDelta(tx) => {
                        let guard = active_bg.lock().await;
                        if let Some(active) = guard.as_ref() {
                            let _ = active.delta_tx.send(TurnDelta::Text(tx));
                        }
                    }
                    ClaudeStreamEvent::AssistantFallback(txt) => {
                        let mut guard = active_bg.lock().await;
                        if let Some(active) = guard.as_mut() {
                            if !txt.is_empty() {
                                active.fallback_text = txt;
                            }
                        }
                    }
                    ClaudeStreamEvent::Result { is_error, text } => {
                        let finished = active_bg.lock().await.take();
                        busy_bg.send_replace(false);
                        if let Some(mut active) = finished {
                            if let Some(done_tx) = active.done_tx.take() {
                                let _ = done_tx.send(ClaudeTurnDone {
                                    is_error,
                                    result_text: text,
                                    fallback_text: active.fallback_text,
                                });
                            }
                        }
                    }
                    ClaudeStreamEvent::Limits(seen) => *limits.write() = Some(seen),
                    ClaudeStreamEvent::Other => {}
                }
            }

            ended_bg.store(true, Ordering::SeqCst);
            let finished = active_bg.lock().await.take();
            busy_bg.send_replace(false);
            if let Some(mut active) = finished {
                if let Some(done_tx) = active.done_tx.take() {
                    let why = complaint.lock().clone();
                    let _ = done_tx.send(ClaudeTurnDone {
                        is_error: true,
                        result_text: format!("Claude stream-json process exited before result {why}").trim_end().into(),
                        fallback_text: active.fallback_text,
                    });
                }
            }
        });

        Ok(Self {
            model: model.to_string(),
            effort,
            stdin,
            active_turn,
            child: Mutex::new(Some(child)),
            turns_sent: AtomicUsize::new(0),
            session: uuid::Uuid::new_v4(),
            busy,
            half_written: AtomicBool::new(false),
            ended,
            system_prompt: system_prompt.to_string(),
            last_line,
        })
    }

    fn matches(&self, model: &str, effort: ReasoningEffort, system_prompt: &str) -> bool {
        self.model == model && self.effort == effort && self.system_prompt == system_prompt
    }

    /// Sends one message and waits for the whole reply. The process is still usable only on `Ok`.
    async fn exchange(
        &self,
        payload: &Value,
        delta_tx: Option<mpsc::UnboundedSender<TurnDelta>>,
    ) -> Result<(String, String)> {
        let (local_tx, mut local_rx) = mpsc::unbounded_channel::<TurnDelta>();
        let (done_tx, done_rx) = oneshot::channel::<ClaudeTurnDone>();
        *self.active_turn.lock().await = Some(ActiveClaudeTurn {
            delta_tx: local_tx,
            fallback_text: String::new(),
            done_tx: Some(done_tx),
        });
        *self.last_line.lock() = Instant::now();

        let collector = tokio::spawn(async move {
            let mut text = String::new();
            let mut thoughts = String::new();
            while let Some(d) = local_rx.recv().await {
                match &d {
                    TurnDelta::Thought(t) => thoughts.push_str(t),
                    TurnDelta::Text(t) => text.push_str(t),
                }
                if let Some(ref ext) = delta_tx {
                    let _ = ext.send(d);
                }
            }
            (text, thoughts)
        });

        let done = async {
            self.busy.send_replace(true);
            self.write_line(payload).await?;
            self.turns_sent.fetch_add(1, Ordering::SeqCst);
            self.wait_for_result(done_rx).await
        }
        .await;
        // Closes the delta channel, so the collector always finishes.
        self.active_turn.lock().await.take();
        let (mut text, thoughts) = collector.await.unwrap_or_default();
        let done = done?;

        if text.trim().is_empty() {
            text = if done.result_text.trim().is_empty() { done.fallback_text } else { done.result_text.clone() };
        }
        if done.is_error {
            let msg = if done.result_text.trim().is_empty() { "Claude returned an error result".into() } else { done.result_text };
            return Err(anyhow!("Claude error: {msg}"));
        }
        Ok((text, thoughts))
    }

    async fn write_line(&self, message: &Value) -> Result<()> {
        let line = format!("{message}\n");
        tokio::time::timeout(Duration::from_secs(10), async {
            let mut stdin = self.stdin.lock().await;
            self.half_written.store(true, Ordering::SeqCst);
            stdin.write_all(line.as_bytes()).await?;
            stdin.flush().await?;
            self.half_written.store(false, Ordering::SeqCst);
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|_| anyhow!("Claude stdin write timed out"))??;
        Ok(())
    }

    /// Stops an unfinished turn and keeps the process, its conversation and its cache.
    /// Returns false when the process can no longer be used.
    async fn interrupt(&self) -> bool {
        if self.half_written.load(Ordering::SeqCst) {
            return false;
        }
        let mut busy = self.busy.subscribe();
        if *busy.borrow() {
            let stop = json!({
                "type": "control_request",
                "request_id": uuid::Uuid::new_v4().to_string(),
                "request": { "subtype": "interrupt" }
            });
            if self.write_line(&stop).await.is_err()
                || !matches!(tokio::time::timeout(MAX_INTERRUPT_WAIT, busy.wait_for(|busy| !busy)).await, Ok(Ok(_)))
            {
                return false;
            }
        }
        self.is_alive().await
    }

    /// Long answers at a high effort may take minutes. Give up only when Claude goes quiet.
    async fn wait_for_result(&self, mut done_rx: oneshot::Receiver<ClaudeTurnDone>) -> Result<ClaudeTurnDone> {
        loop {
            let quiet = self.last_line.lock().elapsed();
            let Some(left) = MAX_CLAUDE_SILENCE.checked_sub(quiet) else {
                return Err(anyhow!("Claude timed out after {} seconds without a reply", MAX_CLAUDE_SILENCE.as_secs()));
            };
            match tokio::time::timeout(left, &mut done_rx).await {
                Ok(done) => return done.map_err(|_| anyhow!("Claude stream-json turn channel closed")),
                Err(_) => continue,
            }
        }
    }

    async fn is_alive(&self) -> bool {
        if self.ended.load(Ordering::SeqCst) {
            return false;
        }
        let mut guard = self.child.lock().await;
        if let Some(child) = guard.as_mut() {
            matches!(child.try_wait(), Ok(None))
        } else {
            false
        }
    }

    async fn shutdown(&self) {
        if let Some(mut child) = self.child.lock().await.take() {
            let _ = child.kill().await;
        }
    }
}

/// Persistent warm bidirectional NDJSON client for Claude Code CLI
/// (`claude -p --input-format stream-json --output-format stream-json`).
/// Keeps process + auth + multi-turn KV-cached conversation alive across steps,
/// supports native base64 image blocks (vision!), streams thoughts/text live,
/// and pre-warms a standby process while idle for 0ms Turn-1 boot!
pub struct WarmClaudeClient {
    exe: PathBuf,
    account: Option<uuid::Uuid>,
    use_env: bool,
    /// Stays here during a turn, so a cancelled turn can be interrupted instead of killed.
    active: Mutex<Option<Arc<LiveClaudeProcess>>>,
    standby: Mutex<Option<LiveClaudeProcess>>,
    /// The conversation lives in the process. If that dies, its replacement gets these turns.
    history: Mutex<Vec<PastTurn>>,
    limits: Arc<parking_lot::RwLock<Option<ClaudeLimits>>>,
}

impl WarmClaudeClient {
    pub fn new(account: Option<uuid::Uuid>) -> Result<Self> {
        let cmd_name = command_for_provider(&ProviderKind::Claude);
        let exe = resolve_executable(cmd_name)
            .ok_or_else(|| anyhow!("Claude Code is not installed. Open Titan’s settings, then Account."))?;
        Ok(Self {
            exe,
            account,
            use_env: true,
            active: Mutex::new(None),
            standby: Mutex::new(None),
            history: Mutex::new(Vec::new()),
            limits: Arc::default(),
        })
    }

    #[cfg(test)]
    fn for_test_exe(exe: PathBuf) -> Self {
        Self {
            exe,
            account: None,
            use_env: false,
            active: Mutex::new(None),
            standby: Mutex::new(None),
            history: Mutex::new(Vec::new()),
            limits: Arc::default(),
        }
    }

    /// Pre-spawns a warm standby `claude -p --input-format stream-json` process while idle so
    /// the next command starts with 0ms process startup latency!
    pub async fn prewarm_session(&self, model: &str, effort: ReasoningEffort, system_prompt: &str) -> Result<()> {
        let clean_model = model.trim();
        {
            let guard = self.standby.lock().await;
            if let Some(ref proc) = *guard {
                if proc.matches(clean_model, effort, system_prompt) && proc.is_alive().await {
                    return Ok(());
                }
            }
        }
        let fresh = self.spawn(clean_model, effort, system_prompt).await?;
        let old = self.standby.lock().await.replace(fresh);
        if let Some(old_proc) = old {
            old_proc.shutdown().await;
        }
        Ok(())
    }

    pub async fn send_turn(
        &self,
        req: &TurnRequest,
        delta_tx: Option<mpsc::UnboundedSender<TurnDelta>>,
    ) -> Result<TurnResponse> {
        let started = Instant::now();
        let clean_model = req.model.trim();

        // Record the request before anything can cancel it.
        let earlier = {
            let mut history = self.history.lock().await;
            if req.new_session {
                history.clear();
            }
            let earlier = history.clone();
            let request = if req.images.is_empty() {
                without_screen(&req.prompt).to_string()
            } else {
                format!("[{} screenshot(s) attached]\n{}", req.images.len(), without_screen(&req.prompt))
            };
            history.push((request, None));
            if history.len() > MAX_CLAUDE_HISTORY_TURNS {
                history.remove(0);
            }
            earlier
        };

        let proc = self.ready_process(clean_model, req.effort, &req.system_prompt, req.new_session).await?;
        let mut prompt_text = String::new();
        if proc.turns_sent.load(Ordering::SeqCst) == 0 {
            prompt_text.push_str(&earlier_turns_block(&earlier));
        }
        prompt_text.push_str(&req.prompt);
        let payload = build_claude_user_message(&prompt_text, &req.images);

        let (text, thoughts) = match proc.exchange(&payload, delta_tx).await {
            Ok(reply) => reply,
            Err(err) => {
                self.active.lock().await.take();
                proc.shutdown().await;
                // It failed rather than being interrupted, so a retry must not see it as history.
                self.history.lock().await.pop();
                return Err(self.explain(err));
            }
        };

        if let Some(turn) = self.history.lock().await.last_mut() {
            turn.1 = Some(text.clone());
        }

        Ok(TurnResponse {
            raw_text: text,
            thoughts,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    /// Runs one prompt in a process of its own, leaving the active conversation alone.
    pub async fn run_sidecar_prompt(
        &self,
        model: &str,
        effort: ReasoningEffort,
        system_prompt: &str,
        prompt: &str,
    ) -> Result<String> {
        let proc = self.spawn(model.trim(), effort, system_prompt).await?;
        let reply = proc.exchange(&build_claude_user_message(prompt, &[]), None).await;
        proc.shutdown().await;
        reply.map(|(text, _)| text).map_err(|err| self.explain(err))
    }

    /// Plan usage from the latest reply, if there has been one.
    pub fn limits(&self) -> Option<ClaudeLimits> {
        self.limits.read().clone()
    }

    /// Claude words a used-up plan in several ways. The usage report is unambiguous.
    fn explain(&self, err: anyhow::Error) -> anyhow::Error {
        let now = unix_now();
        match self.limits() {
            Some(limits) if limits.rejected && limits.resets_at > now => anyhow!(limits.rejection(now)),
            _ => err,
        }
    }

    async fn spawn(&self, model: &str, effort: ReasoningEffort, system_prompt: &str) -> Result<LiveClaudeProcess> {
        LiveClaudeProcess::spawn(&self.exe, self.account, model, effort, system_prompt, self.use_env, Arc::clone(&self.limits)).await
    }

    /// The process for the next turn, left in the active slot.
    async fn ready_process(
        &self,
        model: &str,
        effort: ReasoningEffort,
        system_prompt: &str,
        new_session: bool,
    ) -> Result<Arc<LiveClaudeProcess>> {
        let mut active = self.active.lock().await;
        if let Some(proc) = active.take() {
            if !new_session && proc.matches(model, effort, system_prompt) && proc.interrupt().await {
                return Ok(Arc::clone(active.insert(proc)));
            }
            proc.shutdown().await;
        }

        // One that does not fit stays: a single turn on another model comes back to it.
        let standby = self.standby.lock().await.take_if(|p| p.matches(model, effort, system_prompt));
        if let Some(proc) = standby {
            if proc.is_alive().await {
                tracing::debug!("Using pre-warmed standby Claude stream-json process (0ms spawn!)");
                return Ok(Arc::clone(active.insert(Arc::new(proc))));
            }
            proc.shutdown().await;
        }

        let proc = Arc::new(self.spawn(model, effort, system_prompt).await?);
        Ok(Arc::clone(active.insert(proc)))
    }

    /// The conversation that a turn with these settings would continue, if it has had a turn. A new one
    /// has not seen earlier screenshots.
    pub async fn session(&self, model: &str, effort: ReasoningEffort, system_prompt: &str) -> Option<uuid::Uuid> {
        let active = self.active.lock().await;
        let proc = active.as_ref().filter(|p| {
            p.turns_sent.load(Ordering::SeqCst) > 0 && p.matches(model.trim(), effort, system_prompt)
        })?;
        proc.is_alive().await.then_some(proc.session)
    }

    /// Whether a process is running, so the next turn needs no CLI start.
    pub async fn is_warm(&self) -> bool {
        if let Some(proc) = self.active.lock().await.as_ref() {
            if proc.is_alive().await {
                return true;
            }
        }
        match self.standby.lock().await.as_ref() {
            Some(proc) => proc.is_alive().await,
            None => false,
        }
    }

    /// Checks sign-in and plan limits without spending a turn.
    pub async fn check_ready(&self) -> Result<()> {
        let now = unix_now();
        if let Some(limits) = self.limits().filter(|l| l.rejected && l.resets_at > now) {
            return Err(anyhow!(limits.rejection(now)));
        }
        match signed_in(&ProviderKind::Claude, &self.exe, self.account).await {
            Some(true) => Ok(()),
            Some(false) => Err(anyhow!("Not logged in to a Claude plan")),
            None => Err(anyhow!("Claude Code timed out while checking sign-in")),
        }
    }

    pub async fn cancel_active_turn(&self) {
        let mut active = self.active.lock().await;
        let Some(proc) = active.take() else { return };
        if proc.interrupt().await {
            *active = Some(proc);
        } else {
            proc.shutdown().await;
        }
    }

    pub async fn shutdown(&self) {
        if let Some(proc) = self.active.lock().await.take() {
            proc.shutdown().await;
        }
        if let Some(proc) = self.standby.lock().await.take() {
            proc.shutdown().await;
        }
    }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}

/// Old screens are long and out of date, so the replayed history leaves them out.
fn without_screen(prompt: &str) -> &str {
    prompt.split("\nCURRENT SCREEN UIA DOM:").next().unwrap_or(prompt)
}

/// Tells a new process what happened before it started.
fn earlier_turns_block(turns: &[PastTurn]) -> String {
    if turns.is_empty() {
        return String::new();
    }
    let mut block = String::from("[EARLIER IN THIS SESSION: context only, do not repeat these actions]\n");
    for (request, reply) in turns {
        let reply = reply.as_deref().unwrap_or("(no reply recorded)");
        block.push_str(&format!("REQUEST: {request}\nYOUR REPLY: {reply}\n"));
    }
    block.push_str("[CURRENT REQUEST]\n");
    block
}

pub(crate) fn build_claude_stream_args(model: &str, effort: ReasoningEffort, system_prompt: &str) -> Vec<String> {
    let mut args = vec![
        "-p".to_string(),
        "--input-format".into(),
        "stream-json".into(),
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
        "--include-partial-messages".into(),
        "--tools".into(),
        "".into(),
        "--strict-mcp-config".into(),
        // The user's own hooks, plugins and CLAUDE.md are for coding. Loaded here they slow every
        // command down and change how Claude answers.
        "--setting-sources".into(),
        "".into(),
        "--disable-slash-commands".into(),
        "--no-session-persistence".into(),
        "--system-prompt".into(),
        format!("{}\n\n{system_prompt}", compact_base_prompt()).trim_end().into(),
        "--effort".into(),
        effort.as_str().into(),
    ];
    if !model.is_empty() && model != "default" {
        args.push("--model".into());
        args.push(model.to_string());
    }
    args
}

pub(crate) fn build_claude_user_message(prompt_text: &str, images: &[ChatImage]) -> Value {
    let mut content = Vec::with_capacity(images.len() + 1);
    for img in images {
        content.push(json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": img.mime_type,
                "data": img.base64_data
            }
        }));
    }
    content.push(json!({
        "type": "text",
        "text": prompt_text
    }));
    json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": content
        }
    })
}

enum ClaudeStreamEvent {
    ThinkingDelta(String),
    TextDelta(String),
    AssistantFallback(String),
    Result { is_error: bool, text: String },
    Limits(ClaudeLimits),
    Other,
}

fn parse_claude_stream_line(evt: &Value) -> ClaudeStreamEvent {
    let etype = evt.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match etype {
        "stream_event" => {
            if let Some(delta) = evt.pointer("/event/delta") {
                let dtype = delta.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if dtype == "thinking_delta" {
                    if let Some(th) = delta.get("thinking").and_then(|v| v.as_str()) {
                        if !th.is_empty() {
                            return ClaudeStreamEvent::ThinkingDelta(th.to_string());
                        }
                    }
                } else if dtype == "text_delta" {
                    if let Some(tx) = delta.get("text").and_then(|v| v.as_str()) {
                        if !tx.is_empty() {
                            return ClaudeStreamEvent::TextDelta(tx.to_string());
                        }
                    }
                }
            }
            ClaudeStreamEvent::Other
        }
        "assistant" => {
            let mut out = String::new();
            if let Some(arr) = evt.pointer("/message/content").and_then(|v| v.as_array()) {
                for block in arr {
                    if block.get("type").and_then(|v| v.as_str()) == Some("text") {
                        if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                            out.push_str(t);
                        }
                    }
                }
            }
            ClaudeStreamEvent::AssistantFallback(out)
        }
        "result" => {
            let is_error = evt
                .get("is_error")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || evt.get("subtype").and_then(|v| v.as_str()) == Some("error_during_execution");
            let text = evt
                .get("result")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            ClaudeStreamEvent::Result { is_error, text }
        }
        "rate_limit_event" => ClaudeLimits::parse(evt).map_or(ClaudeStreamEvent::Other, ClaudeStreamEvent::Limits),
        _ => ClaudeStreamEvent::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wraps a Python script in something that can be started like the Claude CLI.
    fn python_shim(script: &Path) -> PathBuf {
        #[cfg(windows)]
        {
            let shim = script.with_extension("cmd");
            std::fs::write(&shim, format!("@echo off\r\npython \"{}\" %*\r\n", script.display())).unwrap();
            shim
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let shim = script.with_extension("sh");
            std::fs::write(&shim, format!("#!/bin/sh\nexec python3 \"{}\" \"$@\"\n", script.display())).unwrap();
            std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
            shim
        }
    }

    #[test]
    fn builds_stream_json_args_and_multimodal_user_messages() {
        let args = build_claude_stream_args("claude-sonnet-5-6", ReasoningEffort::XHigh, "SYS_CONTRACT");
        let setting_sources = args.iter().position(|a| a == "--setting-sources").unwrap();
        assert_eq!(args[setting_sources + 1], "", "the user's own hooks and rules must stay out");
        assert!(args.iter().any(|a| a.ends_with("SYS_CONTRACT")));
        assert!(args.contains(&"--input-format".to_string()));
        assert!(args.contains(&"--strict-mcp-config".to_string()));
        assert!(args.contains(&"--disable-slash-commands".to_string()));
        assert!(args.contains(&"xhigh".to_string()));
        assert!(args.contains(&"claude-sonnet-5-6".to_string()));

        let msg = build_claude_user_message(
            "Click Send",
            &[ChatImage {
                mime_type: "image/jpeg".into(),
                base64_data: "abc123".into(),
            }],
        );
        assert_eq!(msg["type"], "user");
        assert_eq!(msg["message"]["role"], "user");
        assert_eq!(msg["message"]["content"][0]["type"], "image");
        assert_eq!(msg["message"]["content"][0]["source"]["media_type"], "image/jpeg");
        assert_eq!(msg["message"]["content"][0]["source"]["data"], "abc123");
        assert_eq!(msg["message"]["content"][1]["type"], "text");
        assert_eq!(msg["message"]["content"][1]["text"], "Click Send");
    }

    #[tokio::test]
    async fn persistent_warm_claude_reuses_process_streams_deltas_and_caches_system_prompt() {
        // Spawn a mock Python script speaking Claude Code's exact stream-json NDJSON protocol
        let dir = std::env::temp_dir().join(format!("buadive-mock-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let py_script = dir.join("mock_claude.py");
        std::fs::write(
            &py_script,
            r#"import sys, json, os
turn = 0
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    turn += 1
    blocks = msg["message"]["content"]
    has_img = any(b.get("type") == "image" for b in blocks)
    txt = next((b.get("text", "") for b in blocks if b.get("type") == "text"), "")
    has_sys = "SYS_CONTRACT" in " ".join(sys.argv)
    assert "SYS_CONTRACT" not in txt
    print(json.dumps({"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":f"t{turn}"}}}), flush=True)
    out = json.dumps({"done": f"pid={os.getpid()} turn={turn} img={has_img} sys={has_sys}"})
    print(json.dumps({"type":"stream_event","event":{"delta":{"type":"text_delta","text":out}}}), flush=True)
    print(json.dumps({"type":"result","is_error":False,"result":out}), flush=True)
"#,
        )
        .unwrap();
        let client = WarmClaudeClient::for_test_exe(python_shim(&py_script));
        let (tx, mut rx) = mpsc::unbounded_channel();

        // Turn 1: sends SYS_CONTRACT + image
        let r1 = client
            .send_turn(
                &TurnRequest {
                    system_prompt: "SYS_CONTRACT".into(),
                    prompt: "Step 1".into(),
                    images: vec![ChatImage {
                        mime_type: "image/jpeg".into(),
                        base64_data: "AAAA".into(),
                    }],
                    model: "claude-sonnet-5-6".into(),
                    effort: ReasoningEffort::Low,
                    new_session: true,
                },
                Some(tx.clone()),
            )
            .await
            .unwrap();
        assert!(r1.raw_text.contains("turn=1"), "r1={}", r1.raw_text);
        assert!(r1.raw_text.contains("img=True"), "r1={}", r1.raw_text);
        assert!(r1.raw_text.contains("sys=True"), "r1={}", r1.raw_text);
        assert_eq!(r1.thoughts, "t1");

        // Turn 2: reuses the EXACT SAME warm process (turn=2, same PID!)
        let r2 = client
            .send_turn(
                &TurnRequest {
                    system_prompt: "SYS_CONTRACT".into(),
                    prompt: "Step 2".into(),
                    images: vec![],
                    model: "claude-sonnet-5-6".into(),
                    effort: ReasoningEffort::Low,
                    new_session: false,
                },
                Some(tx),
            )
            .await
            .unwrap();
        assert!(r2.raw_text.contains("turn=2"), "r2={}", r2.raw_text);
        assert!(r2.raw_text.contains("img=False"), "r2={}", r2.raw_text);
        assert_eq!(r2.thoughts, "t2");

        // Verify live deltas streamed through the channel
        let mut got_thought = false;
        while let Ok(d) = rx.try_recv() {
            if matches!(d, TurnDelta::Thought(_)) {
                got_thought = true;
            }
        }
        assert!(got_thought);

        client.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Correcting the user's request mid-turn kills the process that holds the conversation.
    #[tokio::test]
    async fn a_cancelled_turn_does_not_lose_the_earlier_steps() {
        let dir = std::env::temp_dir().join(format!("buadive-mock-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("mock_claude.py");
        // Replies with everything it was sent, except to a prompt containing HANG.
        std::fs::write(
            &script,
            r#"import sys, json
for line in sys.stdin:
    text = json.loads(line)["message"]["content"][-1]["text"]
    print(json.dumps({"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"received"}}}), flush=True)
    if "HANG" not in text.split("CURRENT:")[-1]:
        print(json.dumps({"type":"result","is_error":False,"result":"REPLY<" + text + ">"}), flush=True)
"#,
        )
        .unwrap();
        let client = WarmClaudeClient::for_test_exe(python_shim(&script));
        let request = |prompt: &str, new_session| TurnRequest {
            system_prompt: "SYS_CONTRACT".into(),
            prompt: format!("CURRENT:{prompt}"),
            images: vec![],
            model: "claude-sonnet-5-6".into(),
            effort: ReasoningEffort::Low,
            new_session,
        };

        client.send_turn(&request("open mail", true), None).await.unwrap();

        // The user corrects the request while Claude is still working on it.
        let (tx, mut rx) = mpsc::unbounded_channel();
        let interrupted = request("HANG write to Bob", false);
        tokio::select! {
            _ = client.send_turn(&interrupted, Some(tx)) => panic!("the mock never answers this"),
            received = rx.recv() => assert!(received.is_some()),
        }
        client.cancel_active_turn().await;

        let r = client.send_turn(&request("write to Ann", false), None).await.unwrap().raw_text;
        assert!(r.contains("open mail") && r.contains("REPLY<"), "{r}");
        assert!(r.contains("write to Bob"), "{r}");
        assert!(r.ends_with("CURRENT:write to Ann>"), "{r}");

        // The new process now knows the earlier steps, so they are sent only once.
        let r = client.send_turn(&request("send it", false), None).await.unwrap().raw_text;
        assert_eq!(r, "REPLY<CURRENT:send it>");

        // A new session starts without them.
        client.cancel_active_turn().await;
        let r = client.send_turn(&request("open maps", true), None).await.unwrap().raw_text;
        assert!(!r.contains("mail") && !r.contains("Ann"), "{r}");

        client.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Changing your mind must not cost a restart: the same process carries on.
    #[tokio::test]
    async fn an_interrupted_turn_keeps_the_process_and_its_conversation() {
        let dir = std::env::temp_dir().join(format!("buadive-mock-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("mock_claude.py");
        std::fs::write(
            &script,
            r#"import sys, json, os
seen = 0
def say(o): print(json.dumps(o), flush=True)
for line in sys.stdin:
    msg = json.loads(line)
    if msg["type"] == "control_request":
        assert msg["request"]["subtype"] == "interrupt"
        say({"type":"stream_event","event":{"delta":{"type":"text_delta","text":"LATE"}}})
        say({"type":"result","subtype":"error_during_execution","is_error":True})
        continue
    seen += 1
    text = msg["message"]["content"][-1]["text"]
    say({"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"received"}}})
    if "HANG" not in text:
        say({"type":"result","is_error":False,"result":f"pid={os.getpid()} seen={seen} text={text}"})
"#,
        )
        .unwrap();
        let client = WarmClaudeClient::for_test_exe(python_shim(&script));
        let request = |prompt: &str| TurnRequest {
            system_prompt: "SYS_CONTRACT".into(),
            prompt: prompt.into(),
            images: vec![],
            model: "claude-sonnet-5-6".into(),
            effort: ReasoningEffort::Low,
            new_session: false,
        };
        let first = client.send_turn(&request("one"), None).await.unwrap().raw_text;
        let pid = first.split_whitespace().next().unwrap().to_string();

        // With and without the explicit cancel: steering only drops the turn.
        for (n, cancel) in [(3, true), (5, false)] {
            let (tx, mut rx) = mpsc::unbounded_channel();
            let hanging = request("HANG");
            tokio::select! {
                _ = client.send_turn(&hanging, Some(tx)) => panic!("the mock never answers this"),
                received = rx.recv() => assert!(received.is_some()),
            }
            if cancel {
                client.cancel_active_turn().await;
            }
            let next = client.send_turn(&request("next"), None).await.unwrap().raw_text;
            assert_eq!(next, format!("{pid} seen={n} text=next"));
        }
        assert!(client.is_warm().await);
        let same = request("same settings");
        let current = async || client.session(&same.model, same.effort, &same.system_prompt).await;
        let session = current().await.expect("it has had turns");
        assert_eq!(client.session("another-model", same.effort, &same.system_prompt).await, None);
        client.send_turn(&request("again"), None).await.unwrap();
        assert_eq!(current().await, Some(session));
        client.send_turn(&TurnRequest { new_session: true, ..request("fresh") }, None).await.unwrap();
        assert!(current().await.is_some_and(|s| s != session));
        client.shutdown().await;
        assert!(!client.is_warm().await && current().await.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_limits_are_read_and_worded_for_the_user() {
        let evt = json!({"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":10_000,
            "unifiedWindows":{"five_hour":{"utilization":1.0},"seven_day":{"utilization":0.4}}}});
        let limits = ClaudeLimits::parse(&evt).unwrap();
        assert!(limits.rejected);
        assert_eq!((limits.five_hour, limits.seven_day), (Some(1.0), Some(0.4)));
        let shown = |now| buadive_core::detect_quota_or_rate_limit(&limits.rejection(now), "Claude").unwrap();
        assert!(shown(10_000 - 3_900).contains("Resets in 1h5m"), "{}", shown(10_000 - 3_900));
        assert!(shown(10_000 - 30).contains("Resets in 1m"));
    }

    #[test]
    fn replayed_history_leaves_out_old_screens() {
        assert_eq!(without_screen("GOAL: open mail\nCURRENT SCREEN UIA DOM:\ne1 btn"), "GOAL: open mail");
        assert_eq!(without_screen("GOAL: open mail"), "GOAL: open mail");
    }
}
