//! A chat on Codex or Gemini. Their CLIs run one turn and end, so there is a process only while it
//! works: `codex exec --json` (then `exec resume <id>`), `agy --output-format stream-json` (then
//! `--conversation <id>`). Their events are put into the shape Claude Code's have (`chat.rs`), so
//! the window draws every provider the same way, live. The conversation is written to
//! `<data>/chats/<session>.jsonl`, since Ember reads no transcript of theirs.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};

use crate::catalog::{Access, Provider, gemini_variant, quiet};
use crate::chat::{ChatLog, EventSink, EventSinkUi, LaunchSpec, Proc, ProcEvent, Task, step_line, user_message};
use crate::tools::SERVER;

#[derive(Clone, Debug, Default)]
pub struct TurnSpec {
    pub provider: Provider,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub access: Access,
    /// The CLI's own id of the conversation, once it has one.
    pub external: Option<String>,
    /// What Workstation tells it about its place; empty = nothing.
    pub instructions: String,
    /// The front door and this chat's key to it (Codex; Gemini's CLI takes no servers per session).
    pub mcp: Option<(String, String)>,
    /// Where the conversation is written.
    pub record: PathBuf,
}

/// The conversation as it was written, marked as from before.
pub fn history(record: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(record).unwrap_or_default();
    let mut out: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| matches!(v["type"].as_str(), Some("user" | "assistant" | "tandem"))).collect();
    for v in &mut out {
        v["history"] = true.into();
    }
    let start = out.len().saturating_sub(crate::chat::LOG_EVENTS / 2);
    out.split_off(start)
}

struct State {
    model: Option<String>,
    effort: Option<String>,
    access: Access,
    external: Option<String>,
    queue: Vec<Vec<Value>>,
    /// The process of the turn going on.
    pid: Option<u32>,
    running: bool,
    /// The person stopped this turn.
    stopped: bool,
    dead: bool,
    turns: u32,
}

struct TurnProc {
    me: Weak<TurnProc>,
    spec: LaunchSpec,
    turn: TurnSpec,
    st: Mutex<State>,
    log: Arc<Mutex<ChatLog>>,
    events: EventSink,
}

pub fn start(spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
    let turn = spec.turns.clone().unwrap_or_default();
    if let Some(dir) = turn.record.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let log = ChatLog::with_images(spec.history.clone(), spec.images.clone()).recording(turn.record.clone());
    let st = State {
        model: turn.model.clone(),
        effort: turn.effort.clone(),
        access: turn.access,
        external: turn.external.clone(),
        queue: vec![],
        pid: None,
        running: false,
        stopped: false,
        dead: false,
        turns: 0,
    };
    Ok(Arc::new_cyclic(|me| TurnProc { me: me.clone(), spec: spec.clone(), turn, st: Mutex::new(st), log: Arc::new(Mutex::new(log)), events }))
}

/// What one line of a CLI's output means.
#[derive(Debug, PartialEq)]
pub enum Out {
    /// Part of the conversation.
    Push(Value),
    /// Shown as it happens, not kept.
    Live(Value),
    External(String),
    Tasks(Vec<Task>),
    Doing(String),
    Tokens(u64),
    End { error: Option<String> },
}

/// Reads one turn's lines. `n` makes the ids of its steps its own (each CLI counts from 0 again).
pub struct Reader {
    provider: Provider,
    n: String,
    /// Steps shown as begun, so an end without a beginning still shows both.
    begun: std::collections::HashSet<String>,
    /// Gemini's text of the step being written.
    text: String,
    writing: Option<String>,
    pub ended: bool,
}

fn call(id: &str, name: &str, input: Value) -> Value {
    json!({ "type": "assistant", "message": { "id": format!("m-{id}"), "role": "assistant", "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] } })
}

fn result(id: &str, text: &str, error: bool) -> Value {
    json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": text, "is_error": error }] } })
}

/// `"C:\…\powershell.exe" -Command 'npm test'` → `npm test`.
fn plain_command(c: &str) -> String {
    for flag in [" -Command ", " -lc ", " /c "] {
        if let Some((shell, rest)) = c.split_once(flag) {
            let shell = shell.to_ascii_lowercase();
            if ["powershell", "pwsh", "bash", "cmd", "sh"].iter().any(|s| shell.contains(s)) {
                let r = rest.trim();
                let quoted = r.len() > 1 && (r.starts_with('\'') && r.ends_with('\'') || r.starts_with('"') && r.ends_with('"'));
                return if quoted { r[1..r.len() - 1].to_string() } else { r.to_string() };
            }
        }
    }
    c.to_string()
}

impl Reader {
    pub fn new(provider: Provider, n: &str) -> Reader {
        Reader { provider, n: n.into(), begun: Default::default(), text: String::new(), writing: None, ended: false }
    }

    pub fn read(&mut self, line: &str) -> Vec<Out> {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return vec![] };
        let out = if self.provider == Provider::Gemini { self.gemini(&v) } else { self.codex(&v) };
        self.ended |= out.iter().any(|o| matches!(o, Out::End { .. }));
        out
    }

    /// A step begins (or is found done with no beginning told).
    fn begin(&mut self, id: &str, name: &str, input: Value, out: &mut Vec<Out>) {
        if self.begun.insert(id.to_string()) {
            out.push(Out::Doing(step_line(name, &input)));
            out.push(Out::Push(call(id, name, input)));
        }
    }

    fn codex(&mut self, v: &Value) -> Vec<Out> {
        let mut out = vec![];
        match v["type"].as_str().unwrap_or("") {
            "thread.started" => out.extend(v["thread_id"].as_str().map(|t| Out::External(t.into()))),
            "turn.started" => out.push(Out::Doing("Thinking".into())),
            "turn.completed" => {
                let u = &v["usage"];
                out.push(Out::Tokens(u["input_tokens"].as_u64().unwrap_or(0) + u["output_tokens"].as_u64().unwrap_or(0)));
                out.push(Out::End { error: None });
            }
            "turn.failed" => out.push(Out::End { error: Some(v["error"]["message"].as_str().unwrap_or("Codex failed").into()) }),
            // Said while it tries again by itself; a real failure comes as `turn.failed`.
            "error" => out.extend(v["message"].as_str().map(|m| Out::Doing(crate::threads::truncate(m, 90)))),
            t @ ("item.started" | "item.updated" | "item.completed") => {
                let it = &v["item"];
                let id = format!("{}-{}", self.n, it["id"].as_str().unwrap_or("item"));
                let done = t == "item.completed";
                let s = |k: &str| it[k].as_str().unwrap_or("").to_string();
                match it["type"].as_str().unwrap_or("") {
                    "agent_message" if done && !s("text").trim().is_empty() => {
                        out.push(Out::Push(json!({ "type": "assistant", "message": { "id": format!("m-{id}"), "role": "assistant", "content": [{ "type": "text", "text": s("text") }] } })));
                    }
                    "reasoning" if done && !s("text").trim().is_empty() => {
                        out.push(Out::Push(json!({ "type": "assistant", "message": { "id": format!("m-{id}"), "role": "assistant", "content": [{ "type": "thinking", "thinking": s("text") }] } })));
                    }
                    "todo_list" => {
                        let mut going = false;
                        let list = it["items"].as_array().into_iter().flatten().enumerate().map(|(i, x)| {
                            let status = if x["completed"] == true {
                                "completed"
                            } else if !going {
                                going = true;
                                "in_progress"
                            } else {
                                "pending"
                            };
                            Task { id: (i + 1).to_string(), subject: x["text"].as_str().unwrap_or_default().into(), status: status.into(), active: None }
                        });
                        out.push(Out::Tasks(list.collect()));
                    }
                    "command_execution" => {
                        self.begin(&id, "Bash", json!({ "command": plain_command(&s("command")) }), &mut out);
                        if done {
                            out.push(Out::Push(result(&id, s("aggregated_output").trim_end(), it["exit_code"].as_i64().is_some_and(|c| c != 0) || it["status"] == "failed")));
                        }
                    }
                    "file_change" => {
                        let files: Vec<String> = it["changes"].as_array().into_iter().flatten().filter_map(|c| c["path"].as_str().map(String::from)).collect();
                        let input = if files.len() == 1 { json!({ "file_path": files[0], "changes": it["changes"] }) } else { json!({ "path": format!("{} files", files.len()), "changes": it["changes"] }) };
                        self.begin(&id, "Edit", input, &mut out);
                        if done {
                            out.push(Out::Push(result(&id, &files.join("\n"), it["status"] == "failed")));
                        }
                    }
                    "web_search" => {
                        self.begin(&id, "WebSearch", json!({ "query": it["query"] }), &mut out);
                        if done {
                            out.push(Out::Push(result(&id, "Searched", false)));
                        }
                    }
                    "mcp_tool_call" => {
                        self.begin(&id, &format!("mcp__{}__{}", s("server"), s("tool")), it["arguments"].clone(), &mut out);
                        if done {
                            let failed = it["error"]["message"].as_str().or(it["error"].as_str());
                            let said = failed.map(String::from).unwrap_or_else(|| crate::chat::tool_result_text(&it["result"]["content"]));
                            out.push(Out::Push(result(&id, &said, failed.is_some())));
                        }
                    }
                    // The wrapper around the steps told on their own.
                    "tool_call" | "agent_message" | "reasoning" | "" => {}
                    "error" => out.push(Out::Push(json!({ "type": "tandem", "kind": "info", "text": s("message") }))),
                    other => {
                        let mut input = it.clone();
                        for k in ["id", "type", "status"] {
                            input.as_object_mut().map(|o| o.remove(k));
                        }
                        self.begin(&id, other, input, &mut out);
                        if done {
                            out.push(Out::Push(result(&id, "", it["status"] == "failed")));
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }

    fn gemini(&mut self, v: &Value) -> Vec<Out> {
        let mut out = vec![];
        match v["event"].as_str().unwrap_or("") {
            "init" => out.extend(v["conversation_id"].as_str().map(|c| Out::External(c.into()))),
            "step_update" => {
                let u = &v["step_update"];
                let id = format!("{}-{}", self.n, u["step_index"]);
                let over = !matches!(u["state"].as_str(), Some("ACTIVE" | "PENDING"));
                match u["step_type"].as_str().unwrap_or("") {
                    "agent_response" => {
                        let m = format!("m-{id}");
                        if let Some(d) = u["text_delta"].as_str().filter(|d| !d.is_empty()) {
                            let live = |event: Value| Out::Live(json!({ "type": "stream_event", "event": event }));
                            if self.writing.as_ref() != Some(&m) {
                                self.writing = Some(m.clone());
                                self.text.clear();
                                out.push(Out::Doing("Writing".into()));
                                out.push(live(json!({ "type": "message_start", "message": { "id": m } })));
                                out.push(live(json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } })));
                            }
                            self.text.push_str(d);
                            out.push(live(json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": d } })));
                        } else if !over {
                            out.push(Out::Doing("Thinking".into()));
                        }
                        if over && self.writing.as_ref() == Some(&m) {
                            self.writing = None;
                            let text = std::mem::take(&mut self.text);
                            if !text.trim().is_empty() {
                                out.push(Out::Push(json!({ "type": "assistant", "message": { "id": m, "role": "assistant", "content": [{ "type": "text", "text": text.trim_end() }] } })));
                            }
                        }
                    }
                    "user_input" | "" => {}
                    kind => {
                        let info = &u["tool_info"];
                        let name = u["tool_name"].as_str().or(info["name"].as_str()).unwrap_or(kind);
                        self.begin(&id, gemini_name(name), gemini_input(&info["parameters"]), &mut out);
                        if over {
                            let said = info["output"].as_str().or(u["error"].as_str()).unwrap_or("");
                            let failed = matches!(u["state"].as_str(), Some("ERROR" | "FAILED" | "CANCELLED"));
                            out.push(Out::Push(result(&id, said.trim_end(), failed)));
                        }
                    }
                }
            }
            "result" => {
                let r = &v["result"];
                out.extend(r["conversation_id"].as_str().map(|c| Out::External(c.into())));
                let u = &r["usage"];
                out.push(Out::Tokens(u["input_tokens"].as_u64().unwrap_or(0) + u["cache_read_tokens"].as_u64().unwrap_or(0) + u["output_tokens"].as_u64().unwrap_or(0)));
                let ok = r["status"] == "SUCCESS";
                let why = r["error"]["message"].as_str().or(r["error"].as_str()).or(r["response"].as_str()).filter(|t| !t.trim().is_empty()).unwrap_or("Gemini failed");
                out.push(Out::End { error: (!ok).then(|| why.to_string()) });
            }
            _ => {}
        }
        out
    }
}

/// Gemini's tools under the names the window knows.
fn gemini_name(n: &str) -> &str {
    match n {
        "run_command" => "Bash",
        "write_file" | "write_to_file" => "Write",
        "view_file" | "read_file" => "Read",
        "replace_file_content" | "multi_replace_file_content" | "edit_file" => "Edit",
        "grep_search" => "Grep",
        "find_by_name" | "list_dir" => "Glob",
        "search_web" => "WebSearch",
        n => n,
    }
}

/// Its parameters with the names the window looks for first.
fn gemini_input(p: &Value) -> Value {
    let mut p = p.clone();
    if let Some(o) = p.as_object_mut() {
        for (from, to) in [("CommandLine", "command"), ("Path", "file_path"), ("AbsolutePath", "file_path"), ("TargetFile", "file_path"), ("DirectoryPath", "path"), ("Query", "query"), ("Url", "url")] {
            if let Some(v) = o.remove(from) {
                o.insert(to.into(), v);
            }
        }
    }
    p
}

/// A limit, in the words these CLIs use for it; only ever asked about a turn that failed.
pub fn is_limit(text: &str) -> bool {
    let t = text.to_lowercase();
    ["usage limit", "rate limit", "quota", "limit reached", "too many requests", "resource_exhausted"].iter().any(|p| t.contains(p))
}

impl TurnProc {
    fn tell(&self, list: Vec<ProcEvent>) {
        for e in list {
            (self.events)(e);
        }
    }

    /// Starts a turn on everything that waits, unless one is going on.
    fn go(&self) {
        let blocks = {
            let mut st = self.st.lock().unwrap();
            if st.running || st.dead || st.queue.is_empty() {
                return;
            }
            st.running = true;
            st.stopped = false;
            st.turns += 1;
            std::mem::take(&mut st.queue).into_iter().flatten().collect::<Vec<_>>()
        };
        let Some(me) = self.me.upgrade() else { return };
        let _ = std::thread::Builder::new().name("cli-turn".into()).spawn(move || {
            me.tell(vec![ProcEvent::Working]);
            let from = std::time::Instant::now();
            let error = me.turn(&blocks).err().map(|e| e.to_string());
            let stopped = {
                let mut st = me.st.lock().unwrap();
                st.running = false;
                st.pid = None;
                std::mem::take(&mut st.stopped)
            };
            let ms = from.elapsed().as_millis() as u64;
            let end = match (&error, stopped) {
                (_, true) => json!({ "type": "result", "subtype": "error_during_execution", "is_error": true, "duration_ms": ms }),
                (Some(e), _) => json!({ "type": "result", "subtype": "error", "is_error": true, "result": e, "duration_ms": ms }),
                _ => json!({ "type": "result", "subtype": "success", "is_error": false, "duration_ms": ms }),
            };
            let mut told = {
                let mut log = me.log.lock().unwrap();
                log.push(end);
                log.set_doing(None)
            };
            if let Some(e) = error.as_ref().filter(|e| !stopped && is_limit(e)) {
                told.push(ProcEvent::Limited { resets_at: crate::chat::reset_from_text(e, chrono::Local::now()) });
            }
            told.push(ProcEvent::TurnEnded { error: error.is_some() });
            me.tell(told);
            me.go();
        });
    }

    fn command(&self, blocks: &[Value]) -> (Command, String) {
        let (model, effort, access, external, first) = {
            let st = self.st.lock().unwrap();
            (st.model.clone(), st.effort.clone(), st.access, st.external.clone(), st.external.is_none())
        };
        let (model, effort) = (model.filter(|m| !m.is_empty()), effort.filter(|e| !e.is_empty()));
        let mut text: Vec<String> = vec![];
        let mut pictures: Vec<String> = vec![];
        for b in blocks {
            if let Some(t) = b["text"].as_str() {
                match t.strip_prefix(crate::images::PASTED).and_then(|p| p.strip_suffix(']')) {
                    Some(p) => pictures.push(p.trim().to_string()),
                    None => text.push(t.to_string()),
                }
            }
        }
        let mut prompt = text.join("\n\n");
        let told = self.turn.instructions.trim();
        let mut cmd = quiet(&self.spec.program);
        if self.turn.provider == Provider::Gemini {
            if first && !told.is_empty() {
                prompt = format!("<workstation>\n{told}\n</workstation>\n\n{prompt}");
            }
            for p in &pictures {
                prompt.push_str(&format!("\n\nPicture: @{p}"));
            }
            cmd.args(["--model", &gemini_variant(model.as_deref(), effort.as_deref()), "--disable-slash-commands"]);
            cmd.arg("--add-dir").arg(&self.spec.cwd);
            if let (false, Some(dir)) = (pictures.is_empty(), &self.spec.images) {
                cmd.arg("--add-dir").arg(dir);
            }
            match access {
                Access::Read => cmd.args(["--mode", "plan", "--sandbox"]),
                Access::Write => cmd.args(["--mode", "accept-edits"]),
                Access::Full => cmd.args(["--mode", "accept-edits", "--dangerously-skip-permissions"]),
            };
            if let Some(id) = &external {
                cmd.args(["--conversation", id]);
            }
            cmd.args(["--input-format", "stream-json", "--output-format", "stream-json", "-p="]);
            let line = json!({ "event": "user", "message": { "content": prompt } });
            return (cmd, format!("{line}\n"));
        }
        let sandbox = match access {
            Access::Read => "read-only",
            Access::Write => "workspace-write",
            Access::Full => "danger-full-access",
        };
        cmd.arg("exec");
        if external.is_some() {
            cmd.arg("resume");
        }
        cmd.args(["--json", "--skip-git-repo-check", "-c", "approval_policy=\"never\"", "-c", &format!("sandbox_mode=\"{sandbox}\"")]);
        if !told.is_empty() {
            cmd.arg("-c").arg(format!("developer_instructions={}", Value::String(told.into())));
        }
        if let Some((url, key)) = &self.turn.mcp {
            cmd.arg("-c").arg(format!("mcp_servers.{SERVER}.url=\"{url}\""));
            for set in ["bearer_token_env_var=\"EMBER_THREAD_KEY\"", "default_tools_approval_mode=\"approve\""] {
                cmd.arg("-c").arg(format!("mcp_servers.{SERVER}.{set}"));
            }
            cmd.env("EMBER_THREAD_KEY", key);
        }
        if let Some(m) = &model {
            cmd.args(["-m", m]);
        }
        if let Some(e) = &effort {
            cmd.arg("-c").arg(format!("model_reasoning_effort=\"{e}\""));
        }
        for p in &pictures {
            cmd.arg("-i").arg(p);
        }
        if let Some(id) = &external {
            cmd.arg(id);
        }
        cmd.arg("-");
        (cmd, prompt)
    }

    /// One run of the CLI, from the prompt to its last event.
    fn turn(&self, blocks: &[Value]) -> anyhow::Result<()> {
        let name = self.turn.provider.label();
        let (mut cmd, input) = self.command(blocks);
        cmd.current_dir(&self.spec.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // A CLI started from another agent's session must not take its session for its own.
        for (k, _) in std::env::vars() {
            let up = k.to_ascii_uppercase();
            if up.starts_with("CLAUDE") || up == "TRACEPARENT" || (up.starts_with("CODEX_") && up != "CODEX_HOME") {
                cmd.env_remove(k);
            }
        }
        let mut child = cmd.spawn().map_err(|e| anyhow::anyhow!("can't start {name} ({}): {e}", self.spec.program))?;
        {
            let mut st = self.st.lock().unwrap();
            st.pid = Some(child.id());
            if st.stopped || st.dead {
                drop(st);
                end_tree(child.id());
            }
        }
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
        let mut stderr = child.stderr.take().unwrap();
        let errors = std::thread::spawn(move || {
            let mut s = vec![];
            let _ = stderr.read_to_end(&mut s);
            String::from_utf8_lossy(&s).into_owned()
        });
        let n = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();
        let mut reader = Reader::new(self.turn.provider, &n);
        let mut failed = None;
        for line in BufReader::new(child.stdout.take().unwrap()).split(b'\n') {
            let Ok(line) = line else { break };
            for o in reader.read(&String::from_utf8_lossy(&line)) {
                let told = {
                    let mut log = self.log.lock().unwrap();
                    match o {
                        Out::Push(v) => {
                            let proposed = crate::chat::proposes(&v);
                            log.push(v);
                            proposed.into_iter().collect()
                        }
                        Out::Live(v) => {
                            log.live(v);
                            vec![]
                        }
                        Out::Tasks(t) => log.set_tasks(t),
                        Out::Doing(d) => log.set_doing(Some(d)),
                        Out::External(id) => {
                            let mut st = self.st.lock().unwrap();
                            if st.external.as_ref() == Some(&id) {
                                vec![]
                            } else {
                                st.external = Some(id.clone());
                                vec![ProcEvent::External(id)]
                            }
                        }
                        Out::Tokens(t) => vec![ProcEvent::Usage { context: Some(t), window: None, cost: None }],
                        Out::End { error } => {
                            failed = error;
                            vec![]
                        }
                    }
                };
                self.tell(told);
            }
        }
        let code = child.wait().ok().and_then(|s| s.code());
        if let Some(e) = failed {
            anyhow::bail!("{e}");
        }
        if !reader.ended {
            let said = errors.join().unwrap_or_default();
            let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
            let tail = lines[lines.len().saturating_sub(4)..].join("\n");
            anyhow::bail!("{name} ended without finishing (exit code {}){}{tail}", code.map_or("?".into(), |c| c.to_string()), if tail.is_empty() { "." } else { ": " });
        }
        Ok(())
    }
}

/// Ends a process and everything it started.
pub fn end_tree(pid: u32) {
    let _ = quiet("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

impl Proc for TurnProc {
    fn send_blocks(&self, blocks: Vec<Value>) -> anyhow::Result<()> {
        {
            let mut st = self.st.lock().unwrap();
            if st.dead {
                anyhow::bail!("the session has ended");
            }
            st.queue.push(blocks.clone());
        }
        self.log.lock().unwrap().push(user_message(&blocks));
        self.go();
        Ok(())
    }

    fn control(&self, r: Value) -> anyhow::Result<()> {
        let mut st = self.st.lock().unwrap();
        match r["subtype"].as_str() {
            Some("set_model") => st.model = r["model"].as_str().map(String::from),
            Some("apply_flag_settings") => st.effort = r["settings"]["effortLevel"].as_str().map(String::from).or(st.effort.take()),
            Some("set_access") => st.access = r["access"].as_str().and_then(Access::parse).unwrap_or(st.access),
            Some("interrupt") if st.running => {
                st.stopped = true;
                // What waited goes with the turn the person stopped.
                st.queue.clear();
                let pid = st.pid;
                drop(st);
                if let Some(p) = pid {
                    end_tree(p);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn kill(&self) {
        let pid = {
            let mut st = self.st.lock().unwrap();
            if std::mem::replace(&mut st.dead, true) {
                return;
            }
            st.stopped = st.running;
            st.pid
        };
        if let Some(p) = pid {
            end_tree(p);
        }
        (self.events)(ProcEvent::Exited(Some(0)));
    }

    fn text(&self, lines: usize) -> String {
        self.log.lock().unwrap().text(lines)
    }
    fn last_text(&self) -> Option<String> {
        self.log.lock().unwrap().last_text()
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

    fn all(p: Provider, lines: &[&str]) -> Vec<Out> {
        let mut r = Reader::new(p, "t");
        lines.iter().flat_map(|l| r.read(l)).collect()
    }
    fn pushed(o: &[Out]) -> Vec<&Value> {
        o.iter().filter_map(|o| if let Out::Push(v) = o { Some(v) } else { None }).collect()
    }

    /// Lines of a real run (codex-cli 0.179.0).
    #[test]
    fn codex_steps_become_calls_with_results() {
        let o = all(Provider::Codex, &[
            r#"{"type":"thread.started","thread_id":"01a2"}"#,
            r#"{"type":"turn.started"}"#,
            r#"{"type":"item.started","item":{"id":"item_1","type":"tool_call","tool":"exec"}}"#,
            r#"{"type":"item.started","item":{"id":"item_2","type":"command_execution","command":"\"C:\\WINDOWS\\powershell.exe\" -Command 'echo one'","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_2","type":"command_execution","command":"\"C:\\WINDOWS\\powershell.exe\" -Command 'echo one'","aggregated_output":"one\r\n","exit_code":0,"status":"completed"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_3","type":"mcp_tool_call","server":"tandem","tool":"propose_workers","arguments":{"summary":"hi"},"result":{"content":[{"type":"text","text":"ember-card 7"}]},"error":null,"status":"completed"}}"#,
            r#"{"type":"item.updated","item":{"id":"item_4","type":"todo_list","items":[{"text":"a","completed":true},{"text":"b","completed":false},{"text":"c","completed":false}]}}"#,
            r#"{"type":"item.completed","item":{"id":"item_5","type":"agent_message","text":"done","phase":"final_answer"}}"#,
            r#"{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":50,"output_tokens":6}}"#,
        ]);
        assert_eq!(o[0], Out::External("01a2".into()));
        let p = pushed(&o);
        assert_eq!(p[0]["message"]["content"][0]["input"]["command"], "echo one", "without the shell around it");
        assert_eq!(p[1]["message"]["content"][0]["content"], "one");
        assert_eq!(p[1]["message"]["content"][0]["tool_use_id"], p[0]["message"]["content"][0]["id"]);
        assert_eq!(p[2]["message"]["content"][0]["name"], "mcp__tandem__propose_workers");
        assert_eq!(p[3]["message"]["content"][0]["content"], "ember-card 7", "found done: both are shown");
        assert_eq!(p[4]["message"]["content"][0]["text"], "done");
        assert_eq!(p.len(), 5, "the wrapper around a step is not one");
        let tasks = o.iter().find_map(|o| if let Out::Tasks(t) = o { Some(t) } else { None }).unwrap();
        assert_eq!(tasks.iter().map(|t| t.status.as_str()).collect::<Vec<_>>(), ["completed", "in_progress", "pending"]);
        assert!(o.contains(&Out::Doing("Bash: echo one".into())));
        assert_eq!(o.last(), Some(&Out::End { error: None }));
    }

    /// Lines of a real run (agy 1.6.2).
    #[test]
    fn gemini_streams_its_words_and_steps() {
        let o = all(Provider::Gemini, &[
            r#"{"event":"init","conversation_id":"28ff","init":{"model":"gemini-4-neon-low"}}"#,
            r#"{"event":"step_update","step_update":{"step_index":0,"state":"DONE","step_type":"user_input"}}"#,
            r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","duration_seconds":4.1}}"#,
            r#"{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"echo one"}}}}"#,
            r#"{"event":"step_update","step_update":{"step_index":3,"state":"DONE","step_type":"tool","tool_name":"run_command","tool_info":{"name":"run_command","parameters":{"CommandLine":"echo one"},"output":"one\r\n"}}}"#,
            r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"agent_response","text_delta":"do"}}"#,
            r#"{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"agent_response","text_delta":"ne\n"}}"#,
            r#"{"event":"result","result":{"conversation_id":"28ff","status":"SUCCESS","response":"done\n","usage":{"input_tokens":10,"output_tokens":2,"cache_read_tokens":5}}}"#,
        ]);
        let p = pushed(&o);
        assert_eq!((p[0]["message"]["content"][0]["name"].as_str(), p[0]["message"]["content"][0]["input"]["command"].as_str()), (Some("Bash"), Some("echo one")));
        assert_eq!(p[1]["message"]["content"][0]["content"], "one");
        assert_eq!(p[2]["message"]["content"][0]["text"], "done");
        assert_eq!(p.len(), 3);
        let live = o.iter().filter(|o| matches!(o, Out::Live(_))).count();
        assert_eq!(live, 4, "the message, its block and two pieces of text");
        assert!(o.contains(&Out::Tokens(17)));
        assert_eq!(o.last(), Some(&Out::End { error: None }));
        let o = all(Provider::Gemini, &[r#"{"event":"result","result":{"status":"ERROR","error":"RESOURCE_EXHAUSTED: quota"}}"#]);
        let Some(Out::End { error: Some(e) }) = o.last() else { panic!("{o:?}") };
        assert!(is_limit(e));
    }

    #[test]
    fn the_conversation_is_read_back_from_its_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("c.jsonl");
        let mut log = ChatLog::with_images(vec![], None).recording(f.clone());
        log.push(user_message(&[json!({ "type": "text", "text": "hi" })]));
        log.push(json!({ "type": "result", "is_error": false }));
        log.push(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "hello" }] } }));
        let h = history(&f);
        assert_eq!(h.len(), 2);
        assert_eq!((h[0]["history"].as_bool(), h[1]["message"]["content"][0]["text"].as_str()), (Some(true), Some("hello")));
    }
}
