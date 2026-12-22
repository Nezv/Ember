//! A thread's process: claude.exe in print mode with JSON in and out
//! (`-p --input-format stream-json --output-format stream-json`). Tandem draws its own chat from
//! the events: a user message goes in as one JSON line on stdin; every line on stdout is an event.
//!
//! `ChatLog` keeps the events the window needs (replayed to a view that attaches late), turns them
//! into plain text for `read_thread_output`, and notices the end of a turn and the usage limit.
//! The registry only sees the `Proc` trait, so tests use a fake.

use std::collections::{BTreeMap, HashMap};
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
/// Events a view gets when it attaches; the ones before come when it asks (`earlier`).
pub const REPLAY_LAST: usize = 700;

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
    /// Codex and Gemini: one run of their CLI per turn (`turns.rs`) instead of one long process.
    pub turns: Option<crate::turns::TurnSpec>,
    /// The thread it is for.
    pub thread: u32,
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
    /// What it is doing now, in a few words ("Bash: npm test"); None = nothing.
    Doing(Option<String>),
    /// Its task list: how many are done, of how many.
    Tasks { done: u32, total: u32 },
    /// Subagents and background commands still running.
    Background(u32),
    /// It asks the person something and waits (a question, a permission, a plan to approve).
    Asks(String),
    /// The question was answered, here or on another device, or taken back.
    Answered,
    /// The provider's own id for the conversation (Codex, Gemini), to resume it.
    External(String),
    /// The models this account can use, as Claude Code lists them when a session opens.
    Models(Value),
    /// A reply with a `dispatch` block in it (`flow.rs`).
    Proposes(String),
}

/// The text of an `assistant` event that proposes workers in words.
pub fn proposes(v: &Value) -> Option<ProcEvent> {
    if v["type"] != "assistant" {
        return None;
    }
    let said = message_text(&v["message"]);
    said.contains(crate::flow::BLOCK).then_some(ProcEvent::Proposes(said))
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
    /// The person's answer to something the session asked (`ProcEvent::Asks`):
    /// `{allow, answers?, message?}`.
    fn answer(&self, _ask: &str, _said: Value) -> anyhow::Result<()> {
        anyhow::bail!("this session asks nothing")
    }
    /// A control request whose answer is wanted (`get_context_usage`).
    fn query(&self, _request: Value) -> anyhow::Result<Value> {
        anyhow::bail!("only a running Claude session can tell")
    }
    /// The last `lines` lines of the conversation as plain text.
    fn text(&self, lines: usize) -> String;
    /// The last thing it wrote.
    fn last_text(&self) -> Option<String> {
        None
    }
    /// What the session loaded when it opened: its tools, skills, servers (Claude).
    fn loaded(&self) -> Option<Value> {
        None
    }
    /// Replays the end of the kept events into `sink`, then streams new ones to it. Every viewer
    /// (a window, a phone) has its own; the same viewer attaching again replaces its earlier one.
    fn attach(&self, viewer: &str, sink: EventSinkUi);
    /// Stops streaming to that viewer (the thread is no longer shown there).
    fn detach(&self, viewer: &str);
    /// Up to `count` kept events before the one numbered `before`, and the number of the first.
    fn earlier(&self, before: usize, count: usize) -> (usize, Vec<Value>);
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>>;
}

// ---------------------------------------------------------------------------------------------
// The log.

/// One entry of a session's task list.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Task {
    pub id: String,
    pub subject: String,
    /// pending, in_progress or completed.
    pub status: String,
    /// What it says while in progress ("Writing the parser").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
}

/// The task list, kept from the calls that change it: `TaskCreate` and `TaskUpdate`, the older
/// `TodoWrite`, Codex's `todo_list` (`turns.rs` sets it whole).
#[derive(Default)]
pub struct Tasks {
    list: Vec<Task>,
    /// Created, their number not known until the result: by the call's id.
    creating: HashMap<String, Task>,
}

impl Tasks {
    pub fn set(&mut self, list: Vec<Task>) -> bool {
        let changed = self.list != list;
        self.list = list;
        changed
    }

    pub fn count(&self) -> (u32, u32) {
        (self.list.iter().filter(|t| t.status == "completed").count() as u32, self.list.len() as u32)
    }

    /// Takes an `assistant` or `user` event; true when the list changed.
    fn take(&mut self, v: &Value) -> bool {
        let mut changed = false;
        for b in v["message"]["content"].as_array().into_iter().flatten() {
            let input = &b["input"];
            let text = |k: &str| input[k].as_str().map(String::from);
            match (b["type"].as_str(), b["name"].as_str()) {
                (Some("tool_use"), Some("TodoWrite")) => {
                    let list = input["todos"].as_array().into_iter().flatten().enumerate().map(|(i, t)| Task {
                        id: (i + 1).to_string(),
                        subject: t["content"].as_str().unwrap_or_default().into(),
                        status: t["status"].as_str().unwrap_or("pending").into(),
                        active: t["activeForm"].as_str().map(String::from),
                    });
                    changed |= self.set(list.collect());
                }
                (Some("tool_use"), Some("TaskCreate")) => {
                    let task = Task { subject: text("subject").unwrap_or_default(), status: "pending".into(), active: text("activeForm"), ..Default::default() };
                    self.creating.insert(b["id"].as_str().unwrap_or_default().into(), task);
                }
                (Some("tool_use"), Some("TaskUpdate")) => {
                    let id = ["taskId", "id", "task_id"].iter().find_map(|k| input[k].as_str().map(String::from).or_else(|| input[k].as_u64().map(|n| n.to_string())));
                    let Some(at) = id.and_then(|id| self.list.iter().position(|t| t.id == id)) else { continue };
                    if input["status"] == "deleted" {
                        self.list.remove(at);
                    } else {
                        let t = &mut self.list[at];
                        t.status = text("status").unwrap_or_else(|| t.status.clone());
                        t.subject = text("subject").unwrap_or_else(|| t.subject.clone());
                        t.active = text("activeForm").or(t.active.take());
                    }
                    changed = true;
                }
                (Some("tool_result"), _) => {
                    let Some(mut task) = b["tool_use_id"].as_str().and_then(|id| self.creating.remove(id)) else { continue };
                    // "Task #1 created successfully: Echo"
                    let said = tool_result_text(&b["content"]);
                    let Some(id) = said.split_once('#').map(|(_, r)| r.chars().take_while(char::is_ascii_digit).collect::<String>()).filter(|n| !n.is_empty()) else { continue };
                    // A new list after everything was finished starts afresh.
                    if !self.list.is_empty() && self.list.iter().all(|t| t.status == "completed") {
                        self.list.clear();
                    }
                    task.id = id;
                    self.list.push(task);
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }
}

#[derive(Default)]
pub struct ChatLog {
    events: Vec<Value>,
    /// How many events were dropped before the first kept one: an event's number is this and its place.
    dropped: usize,
    /// Who is watching: a window or a phone, by its own name.
    sinks: BTreeMap<String, EventSinkUi>,
    /// The model of the last message, to read its context window from a turn's usage.
    model: String,
    images: Option<PathBuf>,
    /// The state a viewer that attaches in the middle must also be told, the last of each kind:
    /// the tasks, the background work, the status, the session's commands, what the session loaded.
    now: BTreeMap<&'static str, Value>,
    tasks: Tasks,
    /// What waits for the person's answer, by the request's id.
    asks: BTreeMap<String, Value>,
    /// Subagents and background commands running, by their id.
    background: BTreeMap<String, Value>,
    doing: Option<String>,
    /// Codex and Gemini keep no transcript Ember reads: their events are written here.
    record: Option<PathBuf>,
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
            // The same result again, as data for programs: the content says it.
            o.remove("tool_use_result");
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
            log.tasks.take(&h);
            slim(&mut h, log.images.as_deref());
            log.keep(h);
        }
        // An old list whose work is all done says nothing about now.
        let (done, total) = log.tasks.count();
        if done < total {
            log.now.insert("tasks", json!({ "type": "tasks", "items": log.tasks.list }));
        }
        log
    }

    /// Writes every event from now on into `file` too.
    pub fn recording(mut self, file: PathBuf) -> Self {
        self.record = Some(file);
        self
    }

    fn keep(&mut self, v: Value) {
        self.events.push(v);
        if self.events.len() > LOG_EVENTS {
            let over = self.events.len() - LOG_EVENTS;
            self.events.drain(..over);
            self.dropped += over;
        }
    }

    fn emit(&self, batch: Vec<Value>) {
        if batch.is_empty() {
            return;
        }
        for sink in self.sinks.values() {
            sink(batch.clone());
        }
    }

    /// Something shown while it happens and not kept (text being written, a step's progress).
    pub fn live(&self, v: Value) {
        self.emit(vec![v]);
    }

    /// The state of something, told now and to whoever attaches later; `Null` takes it away.
    fn tell(&mut self, what: &'static str, v: Value) {
        if v.is_null() {
            self.now.remove(what);
        } else {
            self.now.insert(what, v.clone());
            self.emit(vec![v]);
        }
    }

    pub fn set_tasks(&mut self, list: Vec<Task>) -> Vec<ProcEvent> {
        if self.tasks.set(list) { self.tell_tasks() } else { vec![] }
    }

    fn tell_tasks(&mut self) -> Vec<ProcEvent> {
        self.tell("tasks", json!({ "type": "tasks", "items": self.tasks.list }));
        let (done, total) = self.tasks.count();
        vec![ProcEvent::Tasks { done, total }]
    }

    pub fn set_doing(&mut self, text: Option<String>) -> Vec<ProcEvent> {
        if self.doing == text {
            return vec![];
        }
        self.doing = text.clone();
        vec![ProcEvent::Doing(text)]
    }

    /// What a session loaded and may use, as it said when it opened (tools, skills, servers).
    pub fn loaded(&self) -> Option<&Value> {
        self.now.get("init")
    }

    pub fn last_text(&self) -> Option<String> {
        self.events.iter().rev().filter(|v| v["type"] == "assistant").map(|v| message_text(&v["message"])).find(|t| !t.trim().is_empty())
    }

    pub fn ask(&self, id: &str) -> Option<&Value> {
        self.asks.get(id)
    }

    /// An ask is over: answered (`said`), or taken back (Null).
    pub fn answered(&mut self, id: &str, said: Value) -> bool {
        if self.asks.remove(id).is_none() {
            return false;
        }
        self.push(json!({ "type": "answered", "ask": id, "said": said }));
        true
    }

    /// The subagents and background commands, from what the CLI says about each.
    fn background_event(&mut self, v: &Value) -> Vec<ProcEvent> {
        let id = v["task_id"].as_str().unwrap_or_default().to_string();
        if id.is_empty() || v["ambient"] == true {
            return vec![];
        }
        let before = self.background.len();
        let over = match v["subtype"].as_str() {
            Some("task_notification") => true,
            Some("task_updated") => matches!(v["patch"]["status"].as_str(), Some("completed" | "failed" | "killed")),
            _ => false,
        };
        if over {
            self.background.remove(&id);
        } else if v["subtype"] == "task_started" || self.background.contains_key(&id) {
            let e = self.background.entry(id.clone()).or_insert_with(|| json!({ "id": id, "since": crate::threads::now_ms() }));
            for (to, from) in [("toolUse", "tool_use_id"), ("what", "description"), ("kind", "subagent_type"), ("last", "last_tool_name"), ("summary", "summary"), ("usage", "usage")] {
                if !v[from].is_null() {
                    e[to] = v[from].clone();
                }
            }
            if e["kind"].is_null() && !v["task_type"].is_null() {
                e["kind"] = v["task_type"].clone();
            }
        }
        self.tell("background", json!({ "type": "background", "items": self.background.values().collect::<Vec<_>>() }));
        if before == self.background.len() { vec![] } else { vec![ProcEvent::Background(self.background.len() as u32)] }
    }

    /// Something added to the conversation: an event from the CLI, a message sent, the end.
    pub fn push(&mut self, mut v: Value) {
        slim(&mut v, self.images.as_deref());
        if let Some(file) = &self.record {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
                let _ = writeln!(f, "{v}");
            }
        }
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
                if nested {
                    return found;
                }
                let what = match ev["type"].as_str() {
                    Some("message_start") => Some(None),
                    Some("content_block_start") => match ev["content_block"]["type"].as_str() {
                        Some("thinking" | "redacted_thinking") => Some(Some("Thinking")),
                        Some("text") => Some(Some("Writing")),
                        _ => None,
                    },
                    Some("content_block_delta") if matches!(ev["delta"]["type"].as_str(), Some("text_delta" | "thinking_delta")) => Some(None),
                    _ => None,
                };
                if let Some(doing) = what {
                    self.now.remove("status");
                    // Only what the view draws: a tool's input arrives whole with its message.
                    self.emit(vec![json!({ "type": "stream_event", "event": v["event"] })]);
                    if let Some(d) = doing {
                        found.extend(self.set_doing(Some(d.into())));
                    }
                }
                return found;
            }
            "system" => match v["subtype"].as_str() {
                Some("init") => {
                    self.now.insert("init", v.clone());
                    let small = json!({ "type": "system", "subtype": "init", "model": v["model"], "session_id": v["session_id"] });
                    self.push(small);
                    return found;
                }
                Some("status") if v["status"] == "requesting" => {
                    found.push(ProcEvent::Working);
                    self.tell("status", json!({ "type": "status", "what": "requesting" }));
                    return found;
                }
                Some("status") if v["status"] == "compacting" => {
                    self.tell("status", json!({ "type": "status", "what": "compacting" }));
                    found.extend(self.set_doing(Some("Compacting the conversation".into())));
                    return found;
                }
                Some("api_retry") => {
                    let why = v["error"].as_str().unwrap_or("error").replace('_', " ");
                    self.tell("status", json!({ "type": "status", "what": "retry", "attempt": v["attempt"], "of": v["max_retries"], "inMs": v["retry_delay_ms"], "why": why }));
                    found.extend(self.set_doing(Some(format!("Trying again ({why})"))));
                    return found;
                }
                Some("thinking_tokens") => {
                    self.live(json!({ "type": "thinking_tokens", "tokens": v["estimated_tokens"] }));
                    return found;
                }
                Some("compact_boundary") => {
                    self.push(resumed());
                    return found;
                }
                Some("task_started" | "task_progress" | "task_updated" | "task_notification") => return self.background_event(&v),
                Some("permission_denied") => {
                    let text = format!("Not allowed: {}", v["message"].as_str().unwrap_or("a tool call was denied"));
                    self.push(json!({ "type": "tandem", "kind": "denied", "text": text }));
                    return found;
                }
                Some("informational" | "model_refusal_fallback" | "model_refusal_no_fallback") => {
                    if let Some(text) = v["content"].as_str().or_else(|| v["message"].as_str()).filter(|t| !t.trim().is_empty()) {
                        self.push(json!({ "type": "tandem", "kind": "info", "text": text }));
                    }
                    return found;
                }
                _ => return found,
            },
            "control_request" if v["request"]["subtype"] == "can_use_tool" => {
                let r = &v["request"];
                let id = v["request_id"].as_str().unwrap_or_default().to_string();
                let tool = r["tool_name"].as_str().unwrap_or("a tool").to_string();
                let question = r["input"]["questions"][0]["question"].as_str().map(String::from);
                let ask = json!({ "type": "ask", "ask": id, "tool": tool, "input": r["input"], "title": r["title"], "why": r["decision_reason"] });
                self.asks.insert(id, ask.clone());
                self.push(ask);
                found.push(ProcEvent::Asks(question.unwrap_or_else(|| if tool == "ExitPlanMode" { "Its plan waits for you".into() } else { format!("May it use {tool}?") })));
                return found;
            }
            "control_cancel_request" => {
                if self.answered(v["request_id"].as_str().unwrap_or_default(), Value::Null) {
                    found.push(ProcEvent::Answered);
                }
                return found;
            }
            "control_response" => {
                let r = &v["response"]["response"];
                if r["models"].is_array() {
                    found.push(ProcEvent::Models(r["models"].clone()));
                }
                if let Some(list) = r["commands"].as_array() {
                    let items: Vec<Value> = list.iter().filter(|c| !c["name"].as_str().unwrap_or("_").starts_with('_')).map(|c| json!({ "name": c["name"], "about": c["description"], "hint": c["argumentHint"] })).collect();
                    self.tell("commands", json!({ "type": "commands", "items": items }));
                }
                return found;
            }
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
                    let said = message_text(m);
                    if !tools.is_empty() || !said.trim().is_empty() {
                        self.push(json!({ "type": "sub", "parent": v["parent_tool_use_id"], "tools": tools, "text": said }));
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
                self.now.remove("status");
                if let Some(b) = m["content"].as_array().and_then(|c| c.iter().rev().find(|b| b["type"] == "tool_use")) {
                    found.extend(self.set_doing(Some(step_line(b["name"].as_str().unwrap_or("?"), &b["input"]))));
                }
            }
            // Claude Code's note to the model after reading a large picture: nobody said it.
            "user" if is_scale_note(&v["message"]["content"]) => return found,
            // What the model reads after a compaction; the boundary before it said "Resume".
            "user" if is_summary(&v) => return found,
            "user" => {}
            "result" => {
                self.now.remove("status");
                found.extend(self.set_doing(None));
                for id in self.asks.keys().cloned().collect::<Vec<_>>() {
                    self.answered(&id, Value::Null);
                }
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
            let changed = self.tasks.take(&v);
            found.extend(proposes(&v));
            self.push(v);
            if changed {
                found.extend(self.tell_tasks());
            }
        }
        found
    }

    /// Gives a viewer the end of the conversation and the state now, then what follows.
    pub fn attach(&mut self, viewer: &str, sink: EventSinkUi) {
        let from = self.events.len().saturating_sub(REPLAY_LAST);
        sink(vec![json!({ "type": "window", "from": self.dropped + from, "first": self.dropped })]);
        for chunk in self.events[from..].chunks(REPLAY_CHUNK) {
            sink(chunk.to_vec());
        }
        // The session's own list of what it loaded is asked for, not sent (`loaded`).
        let now: Vec<Value> = self.now.iter().filter(|(k, _)| **k != "init").map(|(_, v)| v.clone()).collect();
        if !now.is_empty() {
            sink(now);
        }
        self.sinks.insert(viewer.to_string(), sink);
    }

    pub fn detach(&mut self, viewer: &str) {
        self.sinks.remove(viewer);
    }

    /// Up to `count` events before number `before`, and the number of the first of them.
    pub fn earlier(&self, before: usize, count: usize) -> (usize, Vec<Value>) {
        let end = before.saturating_sub(self.dropped).min(self.events.len());
        let start = end.saturating_sub(count);
        (self.dropped + start, self.events[start..end].to_vec())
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

/// What a step says in the thread list: "Bash: npm test", "Read: parser.rs".
pub fn step_line(name: &str, input: &Value) -> String {
    let name = name.rsplit("__").next().unwrap_or(name);
    let about = match (name, input["description"].as_str()) {
        // A command's own description reads better than the command.
        ("Bash" | "PowerShell" | "Task", Some(d)) => d.to_string(),
        _ => tool_summary(input),
    };
    let about = if input["file_path"].is_string() || input["path"].is_string() { about.rsplit(['/', '\\']).next().unwrap_or("").to_string() } else { about };
    crate::threads::truncate(&if about.is_empty() { name.to_string() } else { format!("{name}: {about}") }, 90)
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
        if kind == "user" && is_summary(&v) {
            let mut mark = resumed();
            mark["history"] = true.into();
            out.push(mark);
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

/// The mark in the chat where a conversation was compacted.
fn resumed() -> Value {
    json!({ "type": "tandem", "kind": "compact", "text": "Resume" })
}

/// The summary Claude Code gives the model after a compaction (long, and written for the model).
fn is_summary(v: &Value) -> bool {
    let c = &v["message"]["content"];
    v["isCompactSummary"] == true
        || (v["isSynthetic"] == true && c.as_str().or_else(|| c[0]["text"].as_str()).is_some_and(|t| t.starts_with("This session is being continued from a previous conversation")))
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

/// The person's answer in the words of the CLI's permission protocol: the call goes on (a question
/// with its answers put in), or it doesn't and the model reads why.
pub fn answer_to(asked: &Value, said: &Value) -> Value {
    if said["allow"] != true {
        let why = said["message"].as_str().filter(|m| !m.trim().is_empty()).unwrap_or("The person said no.");
        return json!({ "behavior": "deny", "message": why });
    }
    let mut input = asked["input"].clone();
    if !said["answers"].is_null() {
        input["answers"] = said["answers"].clone();
    }
    json!({ "behavior": "allow", "updatedInput": input })
}

type Waiting = Arc<Mutex<HashMap<String, std::sync::mpsc::Sender<Value>>>>;

struct CliProc {
    log: Arc<Mutex<ChatLog>>,
    stdin: Mutex<Option<ChildStdin>>,
    child: Arc<Mutex<Child>>,
    /// Control requests whose answer someone waits for, by id.
    waiting: Waiting,
}

impl Spawner for CliSpawner {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
        if spec.turns.is_some() {
            return crate::turns::start(spec, events);
        }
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
        let waiting: Waiting = Default::default();
        let answers = waiting.clone();
        std::thread::Builder::new().name("cli-read".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if line.contains("\"control_response\"") {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        if let Some(tx) = v["response"]["request_id"].as_str().and_then(|id| answers.lock().unwrap().remove(id)) {
                            let _ = tx.send(v["response"].clone());
                            continue;
                        }
                    }
                }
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

        let proc = Arc::new(CliProc { log, stdin: Mutex::new(stdin), child, waiting });
        // Opens the control channel: the session answers with its models and commands, and its
        // subagents say in words how far they are.
        let _ = proc.control(json!({ "subtype": "initialize", "agentProgressSummaries": true }));
        Ok(proc)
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

    fn last_text(&self) -> Option<String> {
        self.log.lock().unwrap().last_text()
    }

    fn loaded(&self) -> Option<Value> {
        self.log.lock().unwrap().loaded().cloned()
    }

    fn answer(&self, ask: &str, said: Value) -> anyhow::Result<()> {
        let Some(asked) = self.log.lock().unwrap().ask(ask).cloned() else { anyhow::bail!("this question was answered already") };
        let response = answer_to(&asked, &said);
        self.write_line(&json!({ "type": "control_response", "response": { "subtype": "success", "request_id": ask, "response": response } }).to_string())?;
        self.log.lock().unwrap().answered(ask, said);
        Ok(())
    }

    fn query(&self, request: Value) -> anyhow::Result<Value> {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.waiting.lock().unwrap().insert(id.clone(), tx);
        self.write_line(&json!({ "type": "control_request", "request_id": id, "request": request }).to_string())?;
        let r = rx.recv_timeout(Duration::from_secs(15));
        self.waiting.lock().unwrap().remove(&id);
        let r = r.map_err(|_| anyhow::anyhow!("the session did not answer"))?;
        if r["subtype"] == "error" {
            anyhow::bail!("{}", r["error"].as_str().unwrap_or("the session refused"));
        }
        Ok(r["response"].clone())
    }

    fn kill(&self) {
        self.stdin.lock().unwrap().take();
        let _ = self.child.lock().unwrap().kill();
    }

    fn text(&self, lines: usize) -> String {
        self.log.lock().unwrap().text(lines)
    }

    fn attach(&self, viewer: &str, sink: EventSinkUi) {
        self.log.lock().unwrap().attach(viewer, sink);
    }

    fn detach(&self, viewer: &str) {
        self.log.lock().unwrap().detach(viewer);
    }

    fn earlier(&self, before: usize, count: usize) -> (usize, Vec<Value>) {
        self.log.lock().unwrap().earlier(before, count)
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
        log.attach("a", s);
        let mut found = vec![];
        for l in TOOL_TURN {
            found.extend(log.feed(l));
        }
        assert!(found.contains(&ProcEvent::Working));
        assert_eq!(found.last(), Some(&ProcEvent::TurnEnded { error: false }));
        let live: Vec<String> = got.lock().unwrap().iter().map(|v| v["type"].as_str().unwrap().to_string()).collect();
        // Hooks and message_stop stay out; the state and the live text reach the view.
        assert_eq!(live, ["window", "system", "status", "assistant", "user", "stream_event", "assistant", "result"]);
        // A late view gets the whole messages, not the deltas.
        let (late, s2) = sink();
        log.attach("b", s2);
        let kept: Vec<String> = late.lock().unwrap().iter().map(|v| v["type"].as_str().unwrap().to_string()).collect();
        assert_eq!(kept, ["window", "system", "assistant", "user", "assistant", "result"]);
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
    fn a_compacted_conversation_shows_only_resume() {
        let summary = r#"{"type":"user","isSynthetic":true,"message":{"role":"user","content":[{"type":"text","text":"This session is being continued from a previous conversation that ran out of context. The summary below covers"}]},"parent_tool_use_id":null}"#;
        let mut log = ChatLog::default();
        log.feed(r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"pre_tokens":225032,"post_tokens":19341}}"#);
        log.feed(summary);
        assert_eq!(log.text(10), "· Resume");

        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        std::fs::write(&p, [r#"{"type":"user","message":{"role":"user","content":"hello"}}"#, r#"{"type":"user","isCompactSummary":true,"message":{"role":"user","content":"This session is being continued from a previous conversation"}}"#].join("\n")).unwrap();
        assert_eq!(ChatLog::new(history_from_transcript(&p)).text(10), "> hello\n· Resume");
    }

    #[test]
    fn subagent_steps_become_one_line_under_their_task() {
        let mut log = ChatLog::default();
        let found = log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"text","text":"inner"}]},"parent_tool_use_id":"t9"}"#);
        assert!(found.is_empty(), "a subagent working is not the thread working: {found:?}");
        assert_eq!(log.text(10), "");
        log.feed(r#"{"type":"assistant","message":{"model":"m","content":[{"type":"tool_use","id":"x","name":"Grep","input":{"pattern":"is_corner"}}]},"parent_tool_use_id":"t9"}"#);
        assert_eq!(log.events[0], json!({ "type": "sub", "parent": "t9", "tools": [], "text": "inner" }));
        assert_eq!(log.events[1], json!({ "type": "sub", "parent": "t9", "tools": [{ "name": "Grep", "summary": "is_corner" }], "text": "" }));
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
        log.attach("a", Box::new(move |batch| g.lock().unwrap().extend(batch)));
        let image = got.lock().unwrap()[1]["message"]["content"][0]["content"][0].clone();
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
        log.attach("a", Box::new(move |batch| b.lock().unwrap().push(batch.len())));
        assert_eq!(*batches.lock().unwrap(), [1, REPLAY_CHUNK, 5]);
        log.detach("a");
        log.push(json!({ "type": "tandem", "text": "after" }));
        assert_eq!(batches.lock().unwrap().len(), 3);
    }

    /// Lines of a real session (Claude Code 2.1.355).
    const TASKS: &[&str] = &[
        r#"{"type":"assistant","message":{"model":"m","id":"a1","content":[{"type":"tool_use","id":"c1","name":"TaskCreate","input":{"subject":"Echo","description":"Run `echo one`","activeForm":"Echoing"}}]},"parent_tool_use_id":null}"#,
        r#"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"c1","type":"tool_result","content":"Task #1 created successfully: Echo"}]},"parent_tool_use_id":null,"tool_use_result":{"task":{"id":"1","subject":"Echo"}}}"#,
        r#"{"type":"assistant","message":{"model":"m","id":"a2","content":[{"type":"tool_use","id":"c2","name":"TaskCreate","input":{"subject":"Ask"}}]},"parent_tool_use_id":null}"#,
        r#"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"c2","type":"tool_result","content":"Task #2 created successfully: Ask"}]},"parent_tool_use_id":null}"#,
        r#"{"type":"assistant","message":{"model":"m","id":"a3","content":[{"type":"tool_use","id":"c3","name":"TaskUpdate","input":{"taskId":"1","status":"completed"}}]},"parent_tool_use_id":null}"#,
        r#"{"type":"assistant","message":{"model":"m","id":"a4","content":[{"type":"tool_use","id":"c4","name":"TaskUpdate","input":{"taskId":"2","status":"in_progress"}}]},"parent_tool_use_id":null}"#,
    ];

    #[test]
    fn the_task_list_is_followed_and_a_viewer_that_comes_later_gets_it() {
        let mut log = ChatLog::default();
        let found: Vec<ProcEvent> = TASKS.iter().flat_map(|l| log.feed(l)).collect();
        assert!(found.contains(&ProcEvent::Tasks { done: 0, total: 1 }));
        assert_eq!(found.iter().rev().find(|e| matches!(e, ProcEvent::Tasks { .. })), Some(&ProcEvent::Tasks { done: 1, total: 2 }));
        assert!(log.events.iter().all(|e| e.get("tool_use_result").is_none()), "the same again, as data, is not kept");
        let (late, s) = sink();
        log.attach("phone", s);
        let tasks = late.lock().unwrap().iter().find(|v| v["type"] == "tasks").cloned().unwrap();
        assert_eq!(tasks["items"][0], json!({ "id": "1", "subject": "Echo", "status": "completed", "active": "Echoing" }));
        assert_eq!(tasks["items"][1]["status"], "in_progress");
        // Read again from a transcript: the same list, as long as something of it is open.
        let again = ChatLog::new(TASKS.iter().map(|l| serde_json::from_str(l).unwrap()).collect());
        assert_eq!(again.tasks.count(), (1, 2));
        // A list begun after everything was finished starts afresh.
        log.feed(&TASKS[4].replace("\"1\"", "\"2\""));
        for l in &TASKS[..2] {
            log.feed(&l.replace("c1", "c9").replace("#1", "#3"));
        }
        assert_eq!(log.tasks.count(), (0, 1));
        log.feed(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"w","name":"TodoWrite","input":{"todos":[{"content":"a","status":"completed","activeForm":"A"},{"content":"b","status":"pending"}]}}]},"parent_tool_use_id":null}"#);
        assert_eq!(log.tasks.count(), (1, 2), "the older tool too");
    }

    #[test]
    fn a_question_waits_for_one_answer_from_any_viewer() {
        let mut log = ChatLog::default();
        let (desk, a) = sink();
        let (phone, b) = sink();
        log.attach("desk", a);
        log.attach("phone", b);
        let ask = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Red or blue?","options":[{"label":"Red"},{"label":"Blue"}]}]},"tool_use_id":"t"}}"#;
        assert_eq!(log.feed(ask), [ProcEvent::Asks("Red or blue?".into())]);
        let asked = log.ask("r1").unwrap().clone();
        let r = answer_to(&asked, &json!({ "allow": true, "answers": { "Red or blue?": "Blue" } }));
        assert_eq!((r["behavior"].as_str(), r["updatedInput"]["answers"]["Red or blue?"].as_str(), r["updatedInput"]["questions"][0]["question"].as_str()), (Some("allow"), Some("Blue"), Some("Red or blue?")));
        assert_eq!(answer_to(&asked, &json!({ "allow": false }))["message"], "The person said no.");
        assert!(log.answered("r1", json!({ "allow": true })));
        assert!(!log.answered("r1", json!({ "allow": true })), "the first answer counts");
        for v in [desk, phone] {
            let kinds: Vec<String> = v.lock().unwrap().iter().map(|e| e["type"].as_str().unwrap().into()).collect();
            assert_eq!(kinds, ["window", "ask", "answered"]);
        }
        log.feed(ask);
        assert_eq!(log.feed(r#"{"type":"control_cancel_request","request_id":"r1"}"#), [ProcEvent::Answered]);
        log.feed(ask);
        log.feed(r#"{"type":"result","is_error":false}"#);
        assert!(log.ask("r1").is_none(), "a question ends with its turn");
    }

    #[test]
    fn what_it_does_now_is_said_in_a_few_words() {
        let mut log = ChatLog::default();
        let mut say = |l: &str| log.feed(l).into_iter().find_map(|e| if let ProcEvent::Doing(d) = e { Some(d) } else { None });
        assert_eq!(say(r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking"}},"parent_tool_use_id":null}"#), Some(Some("Thinking".into())));
        assert_eq!(say(r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking"}},"parent_tool_use_id":null}"#), None, "said once");
        assert_eq!(say(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"1","name":"Bash","input":{"command":"npm test","description":"Run the tests"}}]},"parent_tool_use_id":null}"#), Some(Some("Bash: Run the tests".into())));
        assert_eq!(say(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"2","name":"Read","input":{"file_path":"C:\\a\\parser.rs"}}]},"parent_tool_use_id":null}"#), Some(Some("Read: parser.rs".into())));
        assert_eq!(say(r#"{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"retry_delay_ms":800,"error":"overloaded"}"#), Some(Some("Trying again (overloaded)".into())));
        assert_eq!(say(r#"{"type":"result","is_error":false}"#), Some(None));
        assert_eq!(step_line("mcp__tandem__propose_workers", &json!({})), "propose_workers");
    }

    #[test]
    fn subagents_and_background_commands_are_counted_until_they_end() {
        let mut log = ChatLog::default();
        assert_eq!(log.feed(r#"{"type":"system","subtype":"task_started","task_id":"a","tool_use_id":"t1","description":"Look around","subagent_type":"Explore"}"#), [ProcEvent::Background(1)]);
        assert!(log.feed(r#"{"type":"system","subtype":"task_progress","task_id":"a","description":"Look around","last_tool_name":"Grep","summary":"Reading the parser","usage":{"total_tokens":10,"tool_uses":2,"duration_ms":5}}"#).is_empty());
        let (got, s) = sink();
        log.attach("late", s);
        let b = got.lock().unwrap().iter().find(|v| v["type"] == "background").cloned().unwrap();
        assert_eq!((b["items"][0]["kind"].as_str(), b["items"][0]["last"].as_str(), b["items"][0]["summary"].as_str(), b["items"][0]["toolUse"].as_str()), (Some("Explore"), Some("Grep"), Some("Reading the parser"), Some("t1")));
        assert_eq!(log.feed(r#"{"type":"system","subtype":"task_notification","task_id":"a","status":"completed","summary":"Done"}"#), [ProcEvent::Background(0)]);
    }

    #[test]
    fn a_long_conversation_comes_from_its_end_and_the_rest_when_asked() {
        let mut log = ChatLog::default();
        for i in 0..LOG_EVENTS + 100 {
            log.push(json!({ "type": "tandem", "text": i.to_string() }));
        }
        let (got, s) = sink();
        log.attach("a", s);
        let first = got.lock().unwrap()[0].clone();
        let total = LOG_EVENTS + 100;
        assert_eq!(first, json!({ "type": "window", "from": total - REPLAY_LAST, "first": 100 }));
        assert_eq!(got.lock().unwrap()[1]["text"], (total - REPLAY_LAST).to_string());
        let (from, l) = log.earlier(total - REPLAY_LAST, 50);
        assert_eq!((from, l.len(), l[49]["text"].as_str()), (total - REPLAY_LAST - 50, 50, Some((total - REPLAY_LAST - 1).to_string().as_str())));
        assert_eq!(log.earlier(120, 50).0, 100, "what was dropped is gone");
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
