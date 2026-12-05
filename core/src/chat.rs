//! A thread's process: claude.exe in print mode with JSON in and out
//! (`-p --input-format stream-json --output-format stream-json`). Tandem draws its own chat from
//! the events: a user message goes in as one JSON line on stdin; every line on stdout is an event.
//!
//! `ChatLog` keeps the events the window needs (replayed to a view that attaches late), turns them
//! into plain text for `read_thread_output`, and notices the end of a turn and the usage limit.
//! The registry only sees the `Proc` trait, so tests use a fake.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::accounts::EnvPlan;

/// Events kept for replay; older ones are dropped (the transcript on disk keeps everything).
pub const LOG_EVENTS: usize = 6000;
/// Longest text kept in one field of an event (a file read, a file written, a command's output):
/// the head and the tail are kept. The transcript on disk keeps the whole of it.
pub const FIELD_CHARS: usize = 12_000;
/// Events per message to the window when a view attaches.
const REPLAY_CHUNK: usize = 400;

/// What a thread is launched with.
#[derive(Clone, Debug, Default)]
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: EnvPlan,
    /// Earlier messages of a resumed conversation (transcript lines), shown before new ones.
    pub history: Vec<Value>,
    /// Where the conversation's pictures are kept (`images.rs`); None drops them.
    pub images: Option<PathBuf>,
}

/// Things the process tells us on its own.
#[derive(Clone, Debug, PartialEq)]
pub enum ProcEvent {
    /// The process ended (its exit code).
    Exited(Option<i32>),
    /// Claude started working on a turn.
    Working,
    /// A turn ended (`result`), with whether it failed.
    TurnEnded { error: bool },
    /// The account's usage limit was hit; when it resets (ms since the epoch), when it says.
    Limited { resets_at: Option<u64> },
    /// The account's 5-hour and weekly windows, as the CLI reported them.
    Windows(crate::usage::Limits),
    /// How full the context is (tokens), how big it is, what the session has cost so far.
    Usage { context: Option<u64>, window: Option<u64>, cost: Option<f64> },
}

/// Receives a batch of events (JSON values) for the window.
pub type EventSinkUi = Box<dyn Fn(Vec<Value>) + Send + Sync>;
pub type EventSink = Box<dyn Fn(ProcEvent) + Send + Sync>;

pub trait Proc: Send + Sync {
    /// Sends a user message (a new turn, or queued after the current one).
    fn send(&self, text: &str) -> anyhow::Result<()> {
        self.send_blocks(vec![json!({ "type": "text", "text": text })])
    }
    /// A user message of several blocks: text and pictures.
    fn send_blocks(&self, blocks: Vec<Value>) -> anyhow::Result<()>;
    /// Stops the current turn; the process stays.
    fn interrupt(&self) -> anyhow::Result<()> {
        self.control(json!({ "subtype": "interrupt" }))
    }
    /// A control request to the running session (`set_model`, `apply_flag_settings`, `interrupt`).
    fn control(&self, request: Value) -> anyhow::Result<()>;
    fn kill(&self);
    /// The last `lines` lines of the conversation as plain text.
    fn text(&self, lines: usize) -> String;
    /// Replays the kept events into `sink`, then streams new ones to it (replacing any earlier sink).
    fn attach(&self, sink: EventSinkUi);
    /// Stops streaming to the window (the thread is no longer shown).
    fn detach(&self);
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>>;
}

// ---------------------------------------------------------------------------------------------
// The log.

#[derive(Default)]
pub struct ChatLog {
    events: Vec<Value>,
    sink: Option<EventSinkUi>,
    /// The model of the last message, to read its context window from a turn's usage.
    model: String,
    images: Option<PathBuf>,
}

/// Cuts every long string in an event to its head and tail, and takes pictures' data out (kept
/// as a file in `images`, the event keeping its name): a big project's file reads and writes
/// would otherwise fill the memory and the window.
pub fn slim(v: &mut Value, images: Option<&Path>) {
    match v {
        Value::String(s) if s.len() > FIELD_CHARS => {
            let head: String = s.chars().take(FIELD_CHARS * 2 / 3).collect();
            let total = s.chars().count();
            let tail: String = s.chars().skip(total.saturating_sub(FIELD_CHARS / 6)).collect();
            let cut = total - head.chars().count() - tail.chars().count();
            *s = format!("{head}\n\n… {cut} characters not shown here …\n\n{tail}");
        }
        Value::Array(a) => a.iter_mut().for_each(|v| slim(v, images)),
        Value::Object(o) => {
            if o.get("type").and_then(Value::as_str) == Some("image") {
                if let Some(source) = o.remove("source") {
                    if let Some(name) = images.and_then(|dir| crate::images::put_source(dir, &source)) {
                        o.insert("file".into(), name.into());
                    }
                }
            }
            o.values_mut().for_each(|v| slim(v, images));
        }
        _ => {}
    }
}

/// A user message, as the CLI takes it on stdin and as the chat keeps it.
pub fn user_message(blocks: &[Value]) -> Value {
    json!({ "type": "user", "message": { "role": "user", "content": blocks } })
}

impl ChatLog {
    pub fn new(history: Vec<Value>) -> Self {
        ChatLog::with_images(history, None)
    }

    pub fn with_images(history: Vec<Value>, images: Option<PathBuf>) -> Self {
        let mut log = ChatLog { images, ..Default::default() };
        for mut h in history {
            slim(&mut h, log.images.as_deref());
            log.keep(h);
        }
        log
    }

    fn keep(&mut self, v: Value) {
        self.events.push(v);
        if self.events.len() > LOG_EVENTS {
            let over = self.events.len() - LOG_EVENTS;
            self.events.drain(..over);
        }
    }

    fn emit(&self, batch: Vec<Value>) {
        if let Some(sink) = &self.sink {
            if !batch.is_empty() {
                sink(batch);
            }
        }
    }

    /// Something added to the conversation: an event from the CLI, a message sent, the end.
    pub fn push(&mut self, mut v: Value) {
        slim(&mut v, self.images.as_deref());
        self.keep(v.clone());
        self.emit(vec![v]);
    }

    /// Takes one line of the CLI's output; returns what it noticed.
    pub fn feed(&mut self, line: &str) -> Vec<ProcEvent> {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return vec![] };
        let mut found = vec![];
        let kind = v["type"].as_str().unwrap_or("");
        // Subagents' own messages stay out of the main conversation.
        let nested = !v["parent_tool_use_id"].is_null();
        match kind {
            "stream_event" => {
                // Live text only: the full message follows as an `assistant` event.
                let ev = &v["event"];
                if !nested && matches!(ev["type"].as_str(), Some("message_start" | "content_block_start" | "content_block_delta")) {
                    self.emit(vec![v]);
                }
                return found;
            }
            "system" => match v["subtype"].as_str() {
                Some("init") => {}
                Some("status") if v["status"] == "requesting" => {
                    found.push(ProcEvent::Working);
                    return found;
                }
                _ => return found,
            },
            "assistant" => {
                let m = &v["message"];
                let synthetic = m["model"] == "<synthetic>";
                if synthetic && is_limit_text(&message_text(m)) {
                    found.push(ProcEvent::Limited { resets_at: reset_from_text(&message_text(m), chrono::Local::now()) });
                }
                if nested {
                    // A subagent's step: one line under its Task call, not its whole message.
                    let tools: Vec<Value> = m["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|b| b["type"] == "tool_use")
                        .map(|b| json!({ "name": b["name"], "summary": tool_summary(&b["input"]) }))
                        .collect();
                    if !tools.is_empty() {
                        self.push(json!({ "type": "sub", "parent": v["parent_tool_use_id"], "tools": tools }));
                    }
                    return found;
                }
                // Claude Code's own messages (a usage limit, an error) are not work.
                if !synthetic {
                    found.push(ProcEvent::Working);
                }
                if let Some(model) = m["model"].as_str().filter(|m| !m.starts_with('<')) {
                    self.model = model.to_string();
                }
                let u = &m["usage"];
                if u.is_object() {
                    let n = |k: &str| u[k].as_u64().unwrap_or(0);
                    let context = n("input_tokens") + n("cache_read_input_tokens") + n("cache_creation_input_tokens") + n("output_tokens");
                    if context > 0 {
                        found.push(ProcEvent::Usage { context: Some(context), window: None, cost: None });
                    }
                }
            }
            // Claude Code's note to the model after reading a large picture: nobody said it.
            "user" if is_scale_note(&v["message"]["content"]) => return found,
            "user" => {}
            "result" => {
                let error = v["is_error"] == true;
                let text = v["result"].as_str().unwrap_or("");
                if error && is_limit_text(text) {
                    found.push(ProcEvent::Limited { resets_at: reset_from_text(text, chrono::Local::now()) });
                }
                let usage = &v["modelUsage"];
                let window = usage[self.model.as_str()]["contextWindow"]
                    .as_u64()
                    .or_else(|| usage.as_object().and_then(|o| o.values().filter_map(|m| m["contextWindow"].as_u64()).max()));
                found.push(ProcEvent::Usage { context: None, window, cost: v["total_cost_usd"].as_f64() });
                found.push(ProcEvent::TurnEnded { error });
            }
            "rate_limit_event" => {
                let info = &v["rate_limit_info"];
                if let Some(l) = crate::usage::limits_from(info, crate::threads::now_ms()) {
                    found.push(ProcEvent::Windows(l));
                }
                if info["status"] == "rejected" {
                    // `resetsAt`: seconds since the epoch (milliseconds accepted too).
                    let resets_at = info["resetsAt"].as_f64().filter(|t| *t > 0.0).map(|t| if t < 1e11 { (t * 1000.0) as u64 } else { t as u64 });
                    found.push(ProcEvent::Limited { resets_at });
                }
                return found;
            }
            _ => return found,
        }
        if !nested {
            self.push(v);
        }
        found
    }

    pub fn attach(&mut self, sink: EventSinkUi) {
        for chunk in self.events.chunks(REPLAY_CHUNK) {
            sink(chunk.to_vec());
        }
        self.sink = Some(sink);
    }

    pub fn detach(&mut self) {
        self.sink = None;
    }

    /// The conversation as text, the way a person would read it: `> ` before what was sent,
    /// `● ` before a tool call, `  ⎿ ` before its result.
    pub fn text(&self, want: usize) -> String {
        let mut out: Vec<String> = vec![];
        let mut in_history = false;
        for v in &self.events {
            // Where the earlier sessions (from the transcript) end and this one starts.
            let history = v["history"] == true;
            if in_history && !history {
                out.push(SESSION_MARK.into());
            }
            in_history = history;
            match v["type"].as_str().unwrap_or("") {
                "user" => {
                    let content = &v["message"]["content"];
                    if let Some(s) = content.as_str() {
                        push_user(&mut out, s);
                    }
                    for b in content.as_array().into_iter().flatten() {
                        match b["type"].as_str() {
                            Some("text") => push_user(&mut out, b["text"].as_str().unwrap_or("")),
                            Some("tool_result") => {
                                let t = tool_result_text(&b["content"]);
                                let first: Vec<&str> = t.lines().take(4).collect();
                                let more = t.lines().count().saturating_sub(4);
                                let mut s = first.join("\n");
                                if more > 0 {
                                    s.push_str(&format!("\n… {more} more lines"));
                                }
                                push_lines(&mut out, "  ⎿ ", if s.is_empty() { "(no output)" } else { &s });
                            }
                            _ => {}
                        }
                    }
                }
                "assistant" => {
                    for b in v["message"]["content"].as_array().into_iter().flatten() {
                        match b["type"].as_str() {
                            Some("text") => push_lines(&mut out, "", b["text"].as_str().unwrap_or("")),
                            Some("tool_use") => out.push(format!("● {}({})", b["name"].as_str().unwrap_or("?"), tool_summary(&b["input"]))),
                            _ => {}
                        }
                    }
                }
                "result" => {
                    if v["is_error"] == true {
                        push_lines(&mut out, "! ", v["result"].as_str().unwrap_or("error"));
                    }
                }
                "tandem" => push_lines(&mut out, "· ", v["text"].as_str().unwrap_or("")),
                _ => {}
            }
        }
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        let start = out.len().saturating_sub(want);
        out[start..].join("\n")
    }
}

/// A user message, or Claude Code's own line in its place (a slash command's output, a model
/// switch): `· ` before that, nothing for the command itself.
fn push_user(out: &mut Vec<String>, text: &str) {
    let t = text.trim();
    for tag in ["local-command-stdout", "local-command-stderr"] {
        let open = format!("<{tag}>");
        if let Some(rest) = t.strip_prefix(&open) {
            let inner = rest.split(&format!("</{tag}>")).next().unwrap_or("").trim();
            if !inner.is_empty() {
                push_lines(out, "· ", inner);
            }
            return;
        }
    }
    if ["<command-name>", "<command-message>", "<local-command-caveat>", "<system-reminder>"].iter().any(|p| t.starts_with(p)) {
        return;
    }
    push_lines(out, "> ", text);
}

fn push_lines(out: &mut Vec<String>, prefix: &str, text: &str) {
    for (i, l) in text.lines().enumerate() {
        let pad = if i == 0 { prefix.to_string() } else { " ".repeat(prefix.chars().count()) };
        out.push(format!("{pad}{l}").trim_end().to_string());
    }
}

fn message_text(m: &Value) -> String {
    if let Some(s) = m["content"].as_str() {
        return s.into();
    }
    m["content"].as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n")
}

pub fn tool_result_text(c: &Value) -> String {
    if let Some(s) = c.as_str() {
        return s.into();
    }
    c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n")
}

/// One line about a tool call's input: its command, path or pattern.
fn tool_summary(input: &Value) -> String {
    for k in ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt"] {
        if let Some(s) = input[k].as_str() {
            let line = s.lines().next().unwrap_or("");
            return crate::threads::truncate(line, 100);
        }
    }
    String::new()
}

/// The line `read_thread_output` puts where this session's lines start, after earlier ones.
pub const SESSION_MARK: &str = "──────── this session starts here (lines above are from earlier sessions) ────────";

/// When a limit message says the limit resets ("resets 10:20pm", "resets 5pm (Europe/Paris)",
/// "resets Dec 4, 10am", "resets 22:00"): the next such time after `now`, in local time.
pub fn reset_from_text(text: &str, now: chrono::DateTime<chrono::Local>) -> Option<u64> {
    use chrono::{Datelike, Duration, NaiveTime, TimeZone};
    let lower = text.to_lowercase();
    let rest = &lower[lower.find("resets")? + "resets".len()..];
    let rest: String = rest.chars().take(40).collect();
    // The first word that reads as a time of day.
    let words: Vec<&str> = rest.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')').filter(|w| !w.is_empty()).collect();
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let mut date = None;
    let mut time = None;
    for (i, w) in words.iter().enumerate() {
        if let Some(month) = MONTHS.iter().position(|m| w.starts_with(m)) {
            if let Some(Ok(day)) = words.get(i + 1).map(|d| d.parse::<u32>()) {
                date = chrono::NaiveDate::from_ymd_opt(now.year(), month as u32 + 1, day);
            }
            continue;
        }
        let (body, ampm) = if let Some(b) = w.strip_suffix("am") {
            (b, Some(false))
        } else if let Some(b) = w.strip_suffix("pm") {
            (b, Some(true))
        } else if matches!(words.get(i + 1), Some(&"am") | Some(&"pm")) {
            (*w, Some(words[i + 1] == "pm"))
        } else {
            (*w, None)
        };
        let mut parts = body.splitn(2, ':');
        let Some(Ok(mut h)) = parts.next().map(str::parse::<u32>) else { continue };
        let m = match parts.next() {
            Some(m) => match m.parse::<u32>() {
                Ok(m) => m,
                Err(_) => continue,
            },
            // A bare number is a time only with am / pm ("Dec 4" is not one).
            None if ampm.is_some() => 0,
            None => continue,
        };
        if let Some(pm) = ampm {
            if !(1..=12).contains(&h) {
                continue;
            }
            h = h % 12 + if pm { 12 } else { 0 };
        }
        if let Some(t) = NaiveTime::from_hms_opt(h, m, 0) {
            time = Some(t);
            break;
        }
    }
    let time = time?;
    let mut at = chrono::Local.from_local_datetime(&date.unwrap_or(now.date_naive()).and_time(time)).earliest()?;
    // Said a moment ago, so it is the next one (a minute's grace for a reset happening now).
    if at < now - Duration::minutes(1) {
        at = match date {
            // "Jan 2" said in December is next year's.
            Some(d) => chrono::Local.from_local_datetime(&d.with_year(now.year() + 1)?.and_time(time)).earliest()?,
            None => at + Duration::days(1),
        };
    }
    Some(at.timestamp_millis() as u64)
}

/// Phrases Claude Code uses. Kept narrow: a thread *talking about* limits must not trip them.
fn is_limit_text(text: &str) -> bool {
    let t = text.to_lowercase();
    ["hit your limit", "usage limit reached", "limit reached · resets", "limit reached ∙ resets"].iter().any(|p| t.contains(p))
}

/// A resumed conversation's earlier messages, from its transcript: the user and assistant lines
/// of the main thread, in the shape the CLI streams them.
pub fn history_from_transcript(path: &Path) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let mut out = vec![];
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let kind = v["type"].as_str().unwrap_or("");
        if !matches!(kind, "user" | "assistant") || v["isMeta"] == true || v["isSidechain"] == true {
            continue;
        }
        if kind == "user" && is_noise(&v["message"]["content"]) {
            continue;
        }
        out.push(json!({ "type": kind, "message": v["message"], "history": true }));
    }
    let start = out.len().saturating_sub(LOG_EVENTS / 2);
    out.split_off(start)
}

/// "[Image: original 3200x1800, displayed at …]": a message of that alone.
fn is_scale_note(content: &Value) -> bool {
    let text = content.as_str().or_else(|| match content.as_array().map(Vec::as_slice) {
        Some([b]) => b["text"].as_str(),
        _ => None,
    });
    text.is_some_and(|t| t.starts_with("[Image: original ") || t.starts_with("[Image: source:"))
}

/// Text the CLI puts into a transcript as a user message that no person wrote.
fn is_noise(content: &Value) -> bool {
    let s = content.as_str().map(String::from).unwrap_or_else(|| {
        content.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("")
    });
    if is_scale_note(content) {
        return true;
    }
    let t = s.trim_start();
    !t.is_empty() && (t.starts_with("<command-") || t.starts_with("<local-command") || t.starts_with("<system-reminder>"))
}

// ---------------------------------------------------------------------------------------------
// The real thing.

pub struct CliSpawner;

struct CliProc {
    log: Arc<Mutex<ChatLog>>,
    stdin: Mutex<Option<ChildStdin>>,
    child: Arc<Mutex<Child>>,
}

impl Spawner for CliSpawner {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args).current_dir(&spec.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        for k in &spec.env.remove {
            cmd.env_remove(k);
        }
        for (k, v) in &spec.env.set {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| anyhow::anyhow!("can't start {}: {e}", spec.program))?;
        let stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let stdin = child.stdin.take();
        let log = Arc::new(Mutex::new(ChatLog::with_images(spec.history.clone(), spec.images.clone())));
        let child = Arc::new(Mutex::new(child));
        let events: Arc<EventSink> = Arc::new(events);

        let l = log.clone();
        let ev = events.clone();
        std::thread::Builder::new().name("cli-read".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let found = l.lock().unwrap().feed(&line);
                for e in found {
                    ev(e);
                }
            }
        })?;

        let err_text = Arc::new(Mutex::new(String::new()));
        let et = err_text.clone();
        std::thread::Builder::new().name("cli-err".into()).spawn(move || {
            let mut buf = vec![0u8; 8192];
            while let Ok(n) = stderr.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut t = et.lock().unwrap();
                t.push_str(&String::from_utf8_lossy(&buf[..n]));
                let len = t.len();
                if len > 8000 {
                    let cut = t.char_indices().map(|(i, _)| i).find(|&i| i >= len - 8000).unwrap_or(0);
                    t.drain(..cut);
                }
            }
        })?;

        // Polls rather than blocks, so `kill` never waits behind `wait`.
        let c = child.clone();
        let l = log.clone();
        std::thread::Builder::new().name("cli-wait".into()).spawn(move || {
            let code = loop {
                match c.lock().unwrap().try_wait() {
                    Ok(Some(s)) => break s.code(),
                    Ok(None) => {}
                    Err(_) => break None,
                }
                std::thread::sleep(Duration::from_millis(250));
            };
            std::thread::sleep(Duration::from_millis(150));
            let err = err_text.lock().unwrap().trim().to_string();
            let text = match (code, err.is_empty()) {
                (Some(0), _) => "The session ended.".to_string(),
                (_, true) => format!("The session ended (exit code {}).", code.map(|c| c.to_string()).unwrap_or("?".into())),
                (_, false) => format!("The session ended: {}", crate::threads::truncate(&err, 2000)),
            };
            l.lock().unwrap().push(json!({ "type": "tandem", "kind": "exited", "text": text }));
            events(ProcEvent::Exited(code));
        })?;

        Ok(Arc::new(CliProc { log, stdin: Mutex::new(stdin), child }))
    }
}

impl CliProc {
    fn write_line(&self, line: &str) -> anyhow::Result<()> {
        let mut g = self.stdin.lock().unwrap();
        let w = g.as_mut().ok_or_else(|| anyhow::anyhow!("the session has ended"))?;
        w.write_all(line.as_bytes())?;
        w.write_all(b"\n")?;
        w.flush()?;
        Ok(())
    }
}

impl Proc for CliProc {
    fn send_blocks(&self, blocks: Vec<Value>) -> anyhow::Result<()> {
        let message = user_message(&blocks);
        self.write_line(&message.to_string())?;
        self.log.lock().unwrap().push(message);
        Ok(())
    }

    fn control(&self, request: Value) -> anyhow::Result<()> {
        let id = uuid::Uuid::new_v4().simple().to_string();
        self.write_line(&json!({ "type": "control_request", "request_id": id, "request": request }).to_string())
    }

    fn kill(&self) {
        self.stdin.lock().unwrap().take();
        let _ = self.child.lock().unwrap().kill();
    }

    fn text(&self, lines: usize) -> String {
        self.log.lock().unwrap().text(lines)
    }

    fn attach(&self, sink: EventSinkUi) {
        self.log.lock().unwrap().attach(sink);
    }

    fn detach(&self) {
        self.log.lock().unwrap().detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOL_TURN: &[&str] = &[
        r#"{"type":"system","subtype":"hook_started","hook_event":"SessionStart"}"#,
        r#"{"type":"system","subtype":"init","session_id":"s","tools":["Bash"]}"#,
        r#"{"type":"system","subtype":"status","status":"requesting","session_id":"s"}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t1","name":"Bash","input":{}}},"parent_tool_use_id":null}"#,
        r#"{"type":"assistant","message":{"model":"m","id":"a1","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"echo hi","description":"Print"}}]},"parent_tool_use_id":null}"#,
        r#"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"t1","type":"tool_result","content":"hi"}]},"parent_tool_use_id":null}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"It said"}},"parent_tool_use_id":null}"#,
        r#"{"type":"assistant","message":{"model":"m","id":"a2","role":"assistant","content":[{"type":"text","text":"It said **hi**."}]},"parent_tool_use_id":null}"#,
        r#"{"type":"stream_event","event":{"type":"message_stop"},"parent_tool_use_id":null}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"It said **hi**.","total_cost_usd":0.01}"#,
    ];

    fn sink() -> (Arc<Mutex<Vec<Value>>>, EventSinkUi) {
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        (got, Box::new(move |b| g.lock().unwrap().extend(b)))
    }

    #[test]
    fn a_turn_streams_to_the_view_and_keeps_only_whole_messages() {
        let mut log = ChatLog::default();
        let (got, s) = sink();
        log.attach(s);
        let mut found = vec![];
        for l in TOOL_TURN {
            found.extend(log.feed(l));
        }
        assert!(found.contains(&ProcEvent::Working));
        assert_eq!(found.last(), Some(&ProcEvent::TurnEnded { error: false }));
        let live: Vec<String> = got.lock().unwrap().iter().map(|v| v["type"].as_str().unwrap().to_string()).collect();
        // Hooks, status and message_stop stay out; live deltas reach the view.
        assert_eq!(live, ["system", "stream_event", "assistant", "user", "stream_event", "assistant", "result"]);
        // A late view gets the whole messages, not the deltas.
        let (late, s2) = sink();
        log.attach(s2);
        let kept: Vec<String> = late.lock().unwrap().iter().map(|v| v["type"].as_str().unwrap().to_string()).collect();
        assert_eq!(kept, ["system", "assistant", "user", "assistant", "result"]);
    }

    #[test]
    fn text_reads_like_the_terminal() {
        let mut log = ChatLog::default();
        log.push(json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": "run it" }] } }));
        for l in TOOL_TURN {
            log.feed(l);
        }
        assert_eq!(log.text(100), "> run it\n● Bash(echo hi)\n  ⎿ hi\nIt said **hi**.");
        assert_eq!(log.text(1), "It said **hi**.");
    }

    #[test]
    fn claude_codes_own_lines_read_as_notes() {
        let mut log = ChatLog::default();
        log.feed(r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"<local-command-stdout>Set model to `sonnet`</local-command-stdout>"}]},"parent_tool_use_id":null}"#);
        log.feed(r#"{"type":"user","message":{"role":"user","content":"<command-name>/model</command-name>"},"parent_tool_use_id":null}"#);
        assert_eq!(log.text(10), "· Set model to `sonnet`");
    }

    #[test]
    fn subagent_steps_become_one_line_under_their_task() {
        let mut log = ChatLog::default();
        let found = log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"text","text":"inner"}]},"parent_tool_use_id":"t9"}"#);
        assert!(found.is_empty(), "a subagent working is not the thread working: {found:?}");
        assert_eq!(log.text(10), "");
        log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"tool_use","id":"x","name":"Grep","input":{"pattern":"is_corner"}}]},"parent_tool_use_id":"t9"}"#);
        assert_eq!(log.events.len(), 1);
        assert_eq!(log.events[0], json!({ "type": "sub", "parent": "t9", "tools": [{ "name": "Grep", "summary": "is_corner" }] }));
    }

    #[test]
    fn usage_gives_the_context_its_window_and_the_cost() {
        let mut log = ChatLog::default();
        let found = log.feed(r#"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[],"usage":{"input_tokens":2,"cache_read_input_tokens":30000,"cache_creation_input_tokens":5000,"output_tokens":100}},"parent_tool_use_id":null}"#);
        assert!(found.contains(&ProcEvent::Usage { context: Some(35102), window: None, cost: None }));
        let found = log.feed(r#"{"type":"result","is_error":false,"total_cost_usd":0.5,"modelUsage":{"claude-haiku-5-5":{"contextWindow":200000},"claude-sonnet-5-5":{"contextWindow":400000}}}"#);
        assert_eq!(found[0], ProcEvent::Usage { context: None, window: Some(400000), cost: Some(0.5) });
    }

    #[test]
    fn claude_codes_own_line_about_a_scaled_picture_is_not_something_the_person_said() {
        let mut log = ChatLog::default();
        log.feed(r#"{"type":"user","isSynthetic":true,"message":{"role":"user","content":[{"type":"text","text":"[Image: original 3200x1800, displayed at 2576x1449. Multiply coordinates by 1.24 to map to original image.]"}]},"parent_tool_use_id":null}"#);
        assert_eq!(log.text(10), "");
        assert!(is_noise(&json!([{ "type": "text", "text": "[Image: original 3200x1800, displayed at 2576x1449.]" }])), "from a transcript too");
        assert!(!is_noise(&json!([{ "type": "text", "text": "[Image: what is this?]" }])));
    }

    #[test]
    fn a_picture_in_an_event_is_kept_as_a_file_and_named() {
        let d = tempfile::tempdir().unwrap();
        let mut log = ChatLog::with_images(vec![], Some(d.path().to_path_buf()));
        log.feed(r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"image","source":{"type":"base64","media_type":"image/png","data":"aGk="}}]}]},"parent_tool_use_id":null}"#);
        let got = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let g = got.clone();
        log.attach(Box::new(move |batch| g.lock().unwrap().extend(batch)));
        let image = got.lock().unwrap()[0]["message"]["content"][0]["content"][0].clone();
        assert!(image["source"].is_null(), "no picture data kept in memory");
        let name = image["file"].as_str().unwrap();
        assert_eq!(std::fs::read(d.path().join(name)).unwrap(), b"hi");
    }

    #[test]
    fn long_fields_are_cut_to_head_and_tail_and_pictures_lose_their_data() {
        let big = format!("START{}END", "x".repeat(FIELD_CHARS * 3));
        let mut v = json!({ "a": [big], "img": { "type": "image", "source": { "data": "AAAA" } } });
        slim(&mut v, None);
        let s = v["a"][0].as_str().unwrap();
        assert!(s.starts_with("START") && s.ends_with("END") && s.contains("characters not shown"));
        assert!(s.chars().count() < FIELD_CHARS + 200);
        assert!(v["img"].get("source").is_none());
    }

    #[test]
    fn replay_comes_in_chunks_and_detach_stops_the_stream() {
        let mut log = ChatLog::default();
        for i in 0..REPLAY_CHUNK + 5 {
            log.push(json!({ "type": "tandem", "text": i.to_string() }));
        }
        let batches = Arc::new(Mutex::new(vec![]));
        let b = batches.clone();
        log.attach(Box::new(move |batch| b.lock().unwrap().push(batch.len())));
        assert_eq!(*batches.lock().unwrap(), [REPLAY_CHUNK, 5]);
        log.detach();
        log.push(json!({ "type": "tandem", "text": "after" }));
        assert_eq!(batches.lock().unwrap().len(), 2);
    }

    #[test]
    fn usage_limit_is_seen_but_not_when_talked_about() {
        let mut log = ChatLog::default();
        let limited = |f: &[ProcEvent]| f.iter().any(|e| matches!(e, ProcEvent::Limited { .. }));
        assert!(!limited(&log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"text","text":"we hit your limit check later"}]},"parent_tool_use_id":null}"#)));
        let found = log.feed(r#"{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"You've hit your limit · resets 5pm"}]},"parent_tool_use_id":null}"#);
        assert!(matches!(found[..], [ProcEvent::Limited { resets_at: Some(_) }]), "a limit message is not work: {found:?}");
        assert_eq!(log.feed(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1764800000}}"#), [ProcEvent::Limited { resets_at: Some(1_764_800_000_000) }]);
        assert_eq!(log.feed(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected"}}"#), [ProcEvent::Limited { resets_at: None }]);
        assert!(log.feed(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#).is_empty());
    }

    #[test]
    fn rate_limit_windows_are_passed_on() {
        let mut log = ChatLog::new(vec![]);
        let found = log.feed(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796304600,"rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.53,"resetsAt":1796304600,"status":"allowed"},"seven_day":{"utilization":0.14,"resetsAt":1796814000,"status":"allowed"}}}}"#);
        let [ProcEvent::Windows(l)] = &found[..] else { panic!("{found:?}") };
        assert_eq!(l.five_hour.as_ref().unwrap().utilization, 0.53);
        assert_eq!(l.seven_day.as_ref().unwrap().resets_at, 1_796_814_000_000);
    }

    #[test]
    fn reset_time_is_read_from_the_limit_message() {
        use chrono::{Local, TimeZone};
        let now = Local.with_ymd_and_hms(2026, 12, 3, 9, 0, 0).unwrap();
        let at = |text: &str| reset_from_text(text, now).map(|ms| Local.timestamp_millis_opt(ms as i64).unwrap().format("%m-%d %H:%M").to_string());
        assert_eq!(at("You've hit your 5-hour limit · resets 10:20pm").as_deref(), Some("12-03 22:20"));
        assert_eq!(at("You've hit your limit · resets 5pm (Europe/Paris)").as_deref(), Some("12-03 17:00"));
        assert_eq!(at("limit reached · resets 8am").as_deref(), Some("12-04 08:00"), "a time already past today is tomorrow's");
        assert_eq!(at("usage limit reached, resets Dec 4, 10am").as_deref(), Some("12-04 10:00"));
        assert_eq!(at("resets Jan 2, 9am").map(|s| s.len()), Some(11));
        assert_eq!(at("resets 12am").as_deref(), Some("12-04 00:00"));
        assert_eq!(at("resets 23:30").as_deref(), Some("12-03 23:30"));
        assert_eq!(at("You've hit your limit"), None, "no time named");
    }

    #[test]
    fn text_marks_where_this_session_starts() {
        let mut log = ChatLog::new(vec![json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "You've hit your limit · resets 10:20pm" }] }, "history": true })]);
        log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"text","text":"back at work"}]},"parent_tool_use_id":null}"#);
        assert_eq!(log.text(10), format!("You've hit your limit · resets 10:20pm\n{SESSION_MARK}\nback at work"));
    }

    #[test]
    fn log_keeps_the_last_events() {
        let mut log = ChatLog::default();
        for i in 0..LOG_EVENTS + 10 {
            log.push(json!({ "type": "tandem", "text": i.to_string() }));
        }
        assert_eq!(log.events.len(), LOG_EVENTS);
        assert_eq!(log.events[0]["text"], "10");
    }

    #[test]
    fn history_comes_from_the_transcript_without_meta_lines() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        std::fs::write(
            &p,
            [
                r#"{"type":"queue-operation"}"#,
                r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"meta"}}"#,
                r#"{"type":"user","message":{"role":"user","content":"<command-name>/model</command-name>"}}"#,
                r#"{"type":"user","message":{"role":"user","content":"hello"}}"#,
                r#"{"type":"assistant","isSidechain":true,"message":{"role":"assistant","content":[{"type":"text","text":"side"}]}}"#,
                r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"hi there"}]}}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let h = history_from_transcript(&p);
        assert_eq!(h.len(), 2);
        assert_eq!(ChatLog::new(h).text(10), "> hello\nhi there");
    }
}
