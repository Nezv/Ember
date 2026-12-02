//! The thread registry and everything that changes it: launching claude.exe (fresh or resumed),
//! status from hooks and from the screen, reports, waiting, moving a thread to the other account.
//! `Core` is shared by the Tauri commands, the hook endpoint and the MCP server.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::accounts::{self, Settings};
use crate::hooks::{self, HookEvent};
use crate::persist;
use crate::chat::{self, EventSinkUi, LaunchSpec, Proc, ProcEvent, Spawner};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Launched, nothing heard yet.
    Starting,
    /// Working on a prompt.
    Running,
    /// Finished its turn, waiting for the next prompt.
    Idle,
    /// Waiting for a person: a permission prompt, the folder trust question.
    Attention,
    /// Reported done / blocked / failed (worker threads).
    Done,
    Blocked,
    Failed,
    /// Hit the account's usage limit.
    Limited,
    /// The process ended.
    Exited,
}

impl Status {
    /// The thread is not going to move on by itself.
    pub fn settled(self) -> bool {
        !matches!(self, Status::Starting | Status::Running)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Worker,
    /// Opened by hand with "+ New thread": no orchestration prompt.
    Manual,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub status: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadInfo {
    pub id: u32,
    /// "Thread #n".
    pub number: u32,
    pub role: Role,
    /// The account it runs on (the sidebar it is listed in).
    pub account: String,
    /// The account it was started from, when another (a cross-account start, a move).
    #[serde(default)]
    pub origin: Option<String>,
    /// Unused now (Masters are gone); kept so old saved lists still load.
    #[serde(default)]
    pub parent: Option<u32>,
    pub title: String,
    pub cwd: String,
    /// The first prompt, kept to start it again when it never got a transcript.
    #[serde(default)]
    pub task: Option<String>,
    pub session_id: String,
    pub status: Status,
    /// Given work it hasn't finished yet (what `wait_for_threads` waits on).
    #[serde(default)]
    pub busy: bool,
    #[serde(default)]
    pub report: Option<Report>,
    pub started_at: u64,
    pub status_at: u64,
    /// Counts launches: a view re-attaches when it changes (resume, move).
    #[serde(default)]
    pub launch: u64,
}

impl ThreadInfo {
    pub fn label(&self) -> String {
        format!("Thread #{} Â· {}", self.number, self.title)
    }
}

struct Entry {
    info: ThreadInfo,
    token: String,
    proc: Option<Arc<dyn Proc>>,
    /// The process that ended, kept so its conversation can still be read and shown.
    last: Option<Arc<dyn Proc>>,
    /// Bumped at every launch, so a dead process's late events are ignored.
    generation: u64,
}

#[derive(Default)]
struct Registry {
    threads: BTreeMap<u32, Entry>,
    next_id: u32,
    next_number: u32,
}

/// What to start.
#[derive(Clone, Debug, Default)]
pub struct SpawnReq {
    pub role: Option<Role>,
    pub account: String,
    pub origin: Option<String>,
    pub parent: Option<u32>,
    pub title: Option<String>,
    pub task: Option<String>,
    pub cwd: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Launch {
    Fresh,
    Resume,
}

/// One thread in `wait_for_threads`' answer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitItem {
    pub thread_id: u32,
    pub title: String,
    pub account: String,
    pub status: Status,
    pub settled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Report>,
}

pub type ChangeListener = Box<dyn Fn(Vec<ThreadInfo>) + Send + Sync>;

pub struct Core {
    pub data_dir: PathBuf,
    pub settings: Mutex<Settings>,
    reg: Mutex<Registry>,
    /// Threads saved when the app last closed, waiting to be resumed or dropped.
    saved: Mutex<Vec<ThreadInfo>>,
    version: tokio::sync::watch::Sender<u64>,
    port: AtomicU16,
    spawner: Box<dyn Spawner>,
    listener: Mutex<Option<ChangeListener>>,
    me: Weak<Core>,
    /// The key outside callers (a Claude chat through the `tandem` skill) use; see mcp.rs.
    external_key: Mutex<Option<String>>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

const WORKER_PROMPT: &str = include_str!("../../prompts/worker.md");

impl Core {
    pub fn new(data_dir: PathBuf, spawner: Box<dyn Spawner>) -> Arc<Core> {
        let settings = Settings::load(&data_dir.join("settings.json"));
        let saved = persist::load(&data_dir.join("threads.json"));
        let (version, _) = tokio::sync::watch::channel(0u64);
        Arc::new_cyclic(|me| Core {
            data_dir,
            settings: Mutex::new(settings),
            reg: Mutex::new(Registry { next_id: 1, next_number: 1, ..Default::default() }),
            saved: Mutex::new(saved),
            version,
            port: AtomicU16::new(0),
            spawner,
            listener: Mutex::new(None),
            me: me.clone(),
            external_key: Mutex::new(None),
        })
    }

    pub fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::SeqCst);
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::SeqCst)
    }

    pub fn set_external_key(&self, key: String) {
        *self.external_key.lock().unwrap() = Some(key);
    }

    pub fn is_external_key(&self, key: &str) -> bool {
        !key.is_empty() && self.external_key.lock().unwrap().as_deref() == Some(key)
    }

    pub fn set_listener(&self, f: ChangeListener) {
        *self.listener.lock().unwrap() = Some(f);
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, s: Settings) -> anyhow::Result<()> {
        s.save(&self.data_dir.join("settings.json"))?;
        *self.settings.lock().unwrap() = s;
        Ok(())
    }

    pub fn list(&self) -> Vec<ThreadInfo> {
        self.reg.lock().unwrap().threads.values().map(|e| e.info.clone()).collect()
    }

    pub fn get(&self, id: u32) -> Option<ThreadInfo> {
        self.reg.lock().unwrap().threads.get(&id).map(|e| e.info.clone())
    }

    pub fn saved(&self) -> Vec<ThreadInfo> {
        self.saved.lock().unwrap().clone()
    }

    /// The thread a token belongs to.
    pub fn by_token(&self, token: &str) -> Option<ThreadInfo> {
        let reg = self.reg.lock().unwrap();
        reg.threads.values().find(|e| e.token == token).map(|e| e.info.clone())
    }

    pub fn token_of(&self, id: u32) -> Option<String> {
        self.reg.lock().unwrap().threads.get(&id).map(|e| e.token.clone())
    }

    /// Something changed: wake waiters, save, tell the UI.
    fn changed(&self) {
        self.version.send_modify(|v| *v += 1);
        let list = self.list();
        let _ = persist::save(&self.data_dir.join("threads.json"), &list);
        if let Some(f) = self.listener.lock().unwrap().as_ref() {
            f(list);
        }
    }

    fn update(&self, id: u32, f: impl FnOnce(&mut ThreadInfo)) -> bool {
        let found = {
            let mut reg = self.reg.lock().unwrap();
            match reg.threads.get_mut(&id) {
                Some(e) => {
                    let before = e.info.status;
                    f(&mut e.info);
                    if e.info.status != before {
                        e.info.status_at = now_ms();
                    }
                    true
                }
                None => false,
            }
        };
        if found {
            self.changed();
        }
        found
    }

    fn proc_of(&self, id: u32) -> Option<Arc<dyn Proc>> {
        self.reg.lock().unwrap().threads.get(&id).and_then(|e| e.proc.clone())
    }

    /// The running process, or the one that ended: what the conversation is read from.
    fn view_of(&self, id: u32) -> Option<Arc<dyn Proc>> {
        self.reg.lock().unwrap().threads.get(&id).and_then(|e| e.proc.clone().or_else(|| e.last.clone()))
    }

    // -----------------------------------------------------------------------------------------
    // Starting and stopping.

    /// Adds a thread and launches it. Returns its id.
    pub fn spawn(&self, req: SpawnReq) -> anyhow::Result<u32> {
        let settings = self.settings();
        if settings.account(&req.account).is_none() {
            anyhow::bail!("no account named '{}'", req.account);
        }
        let role = req.role.unwrap_or(Role::Worker);
        let cwd = req.cwd.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| self.default_cwd());
        if !Path::new(&cwd).is_dir() {
            anyhow::bail!("folder not found: {cwd}");
        }
        let title = req
            .title
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| match &req.task {
                Some(t) => short_title(t),
                None => "New thread".into(),
            });
        let id = {
            let mut reg = self.reg.lock().unwrap();
            let id = reg.next_id;
            reg.next_id += 1;
            reg.next_number += 1;
            let number = reg.next_number - 1;
            let now = now_ms();
            let info = ThreadInfo {
                id,
                number,
                role,
                account: req.account.clone(),
                origin: req.origin.clone().filter(|o| *o != req.account),
                parent: req.parent,
                title,
                cwd,
                task: req.task.clone(),
                session_id: uuid::Uuid::new_v4().to_string(),
                status: Status::Starting,
                busy: req.task.is_some(),
                report: None,
                started_at: now,
                status_at: now,
                launch: 0,
            };
            reg.threads.insert(id, Entry { info, token: new_token(), proc: None, last: None, generation: 0 });
            id
        };
        if let Err(e) = self.launch(id, Launch::Fresh) {
            self.reg.lock().unwrap().threads.remove(&id);
            self.changed();
            return Err(e);
        }
        Ok(id)
    }

    pub fn default_cwd(&self) -> String {
        self.settings()
            .project_dir
            .filter(|d| Path::new(d).is_dir())
            .unwrap_or_else(|| accounts::home().to_string_lossy().into_owned())
    }

    /// Writes the thread's run files and starts its process.
    fn launch(&self, id: u32, mode: Launch) -> anyhow::Result<()> {
        let settings = self.settings();
        let (info, token, generation) = {
            let mut reg = self.reg.lock().unwrap();
            let e = reg.threads.get_mut(&id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
            e.generation += 1;
            (e.info.clone(), e.token.clone(), e.generation)
        };
        let account = settings.account(&info.account).ok_or_else(|| anyhow::anyhow!("no account '{}'", info.account))?.clone();
        let run = self.data_dir.join("run").join(id.to_string());
        std::fs::create_dir_all(&run)?;
        let port = self.port();

        // Print mode with JSON both ways: Tandem draws the chat itself from the events.
        let mut args: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        if settings.skip_permissions {
            args.push("--dangerously-skip-permissions".into());
        }
        args.extend(settings.extra_args.iter().cloned());

        let hooks_file = run.join("hooks.json");
        std::fs::write(&hooks_file, hooks::settings_json(port, &token).to_string())?;
        args.push("--settings".into());
        args.push(hooks_file.to_string_lossy().into_owned());

        if info.role != Role::Manual {
            let mcp_file = run.join("mcp.json");
            let mcp = serde_json::json!({ "mcpServers": { "tandem": {
                "type": "http",
                "url": format!("http://127.0.0.1:{port}/mcp"),
                "headers": { "Authorization": format!("Bearer {token}") }
            }}});
            std::fs::write(&mcp_file, mcp.to_string())?;
            let prompt_file = run.join("prompt.md");
            std::fs::write(&prompt_file, self.system_prompt(&info, &settings))?;
            args.push("--append-system-prompt-file".into());
            args.push(prompt_file.to_string_lossy().into_owned());
            // Last of the options that take several values, so nothing after it is read as one.
            args.push("--mcp-config".into());
            args.push(mcp_file.to_string_lossy().into_owned());
        }

        let config = account.config_path();
        let resume = mode == Launch::Resume && accounts::find_transcript(&config, &info.session_id).is_some();
        if resume {
            args.push("--resume".into());
        } else {
            args.push("--session-id".into());
        }
        args.push(info.session_id.clone());
        args.push("-n".into());
        args.push(info.label());
        // The first prompt goes in on stdin, like every later one.
        let first = if resume { None } else { info.task.clone().filter(|t| !t.trim().is_empty()) };
        let history = if resume {
            accounts::find_transcript(&config, &info.session_id).map(|t| chat::history_from_transcript(&t)).unwrap_or_default()
        } else {
            vec![]
        };

        let env = account.env(std::env::vars());
        let spec = LaunchSpec { program: settings.claude_path.clone(), args, cwd: PathBuf::from(&info.cwd), env, history };

        let me = self.me.clone();
        let events = Box::new(move |ev: ProcEvent| {
            if let Some(core) = me.upgrade() {
                core.on_proc_event(id, generation, ev);
            }
        });
        let proc = self.spawner.spawn(&spec, events)?;
        let busy = first.is_some();
        if let Some(task) = &first {
            proc.send(task)?;
        }
        {
            let mut reg = self.reg.lock().unwrap();
            if let Some(e) = reg.threads.get_mut(&id) {
                e.proc = Some(proc);
                // Print mode says nothing until it gets a message: with none, it is ready.
                e.info.status = if busy { Status::Starting } else { Status::Idle };
                e.info.status_at = now_ms();
                e.info.busy = busy;
                e.info.launch = generation;
            }
        }
        self.changed();
        Ok(())
    }

    fn system_prompt(&self, info: &ThreadInfo, settings: &Settings) -> String {
        let other = settings.other_account(&info.account).map(|a| a.id.clone()).unwrap_or_default();
        let accounts = settings.accounts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", ");
        let text = WORKER_PROMPT;
        text.replace("{{APP}}", &settings.app_name)
            .replace("{{THREAD}}", &info.label())
            .replace("{{ACCOUNT}}", &info.account)
            .replace("{{OTHER}}", &other)
            .replace("{{ACCOUNTS}}", &accounts)
    }

    fn on_proc_event(&self, id: u32, generation: u64, ev: ProcEvent) {
        let current = self.reg.lock().unwrap().threads.get(&id).is_some_and(|e| e.generation == generation);
        if !current {
            return;
        }
        match ev {
            ProcEvent::Exited(_) => {
                {
                    let mut reg = self.reg.lock().unwrap();
                    if let Some(e) = reg.threads.get_mut(&id) {
                        e.last = e.proc.take();
                    }
                }
                self.update(id, |i| {
                    i.status = Status::Exited;
                    i.busy = false;
                });
            }
            ProcEvent::Limited => {
                if self.get(id).is_some_and(|i| i.status != Status::Limited) {
                    self.update(id, |i| {
                        i.status = Status::Limited;
                        i.busy = false;
                    });
                }
            }
            ProcEvent::Working => {
                if self.get(id).is_some_and(|i| matches!(i.status, Status::Starting | Status::Idle | Status::Attention)) {
                    self.update(id, |i| {
                        i.status = Status::Running;
                        i.busy = true;
                    });
                }
            }
            ProcEvent::TurnEnded { .. } => {
                if self.get(id).is_some_and(|i| i.busy || matches!(i.status, Status::Starting | Status::Running | Status::Attention)) {
                    self.update(id, |i| {
                        if matches!(i.status, Status::Starting | Status::Running | Status::Attention) {
                            i.status = Status::Idle;
                        }
                        i.busy = false;
                    });
                }
            }
        }
    }

    /// Ends the process; the thread stays listed (and resumable).
    pub fn stop(&self, id: u32) {
        if let Some(p) = self.proc_of(id) {
            p.kill();
        }
    }

    /// Ends the process and takes the thread off the list.
    pub fn close(&self, id: u32) {
        let entry = self.reg.lock().unwrap().threads.remove(&id);
        if let Some(e) = entry {
            if let Some(p) = e.proc {
                p.kill();
            }
        }
        self.changed();
    }

    pub fn stop_all(&self) {
        let procs: Vec<_> = self.reg.lock().unwrap().threads.values().filter_map(|e| e.proc.clone()).collect();
        for p in procs {
            p.kill();
        }
    }

    /// Starts an ended thread again on its conversation.
    pub fn resume(&self, id: u32) -> anyhow::Result<()> {
        if self.proc_of(id).is_some() {
            return Ok(());
        }
        self.launch(id, Launch::Resume)
    }

    pub fn rename(&self, id: u32, title: &str) {
        let title = title.trim().to_string();
        if !title.is_empty() {
            self.update(id, |i| i.title = title);
        }
    }

    /// Moves a thread to the other account: copies its transcript over, ends the process and
    /// resumes the conversation there (or starts its task again when it has no transcript yet).
    pub fn move_to_other(&self, id: u32) -> anyhow::Result<String> {
        let settings = self.settings();
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        let from = settings.account(&info.account).ok_or_else(|| anyhow::anyhow!("no account"))?.clone();
        let to = settings.other_account(&info.account).ok_or_else(|| anyhow::anyhow!("no other account"))?.clone();
        accounts::copy_transcript(&from.config_path(), &to.config_path(), &info.session_id)?;
        let entry_proc = {
            let mut reg = self.reg.lock().unwrap();
            let e = reg.threads.get_mut(&id).unwrap();
            // Late events from the old process must not touch the new one.
            e.generation += 1;
            e.proc.take()
        };
        if let Some(p) = entry_proc {
            p.kill();
        }
        self.update(id, |i| {
            if i.origin.is_none() {
                i.origin = Some(from.id.clone());
            }
            i.account = to.id.clone();
            if i.origin.as_deref() == Some(i.account.as_str()) {
                i.origin = None;
            }
        });
        self.launch(id, Launch::Resume)?;
        Ok(to.id)
    }

    /// Brings back the threads saved when the app last closed, each on its own conversation.
    pub fn restore_saved(&self) -> anyhow::Result<()> {
        let saved = std::mem::take(&mut *self.saved.lock().unwrap());
        let settings = self.settings();
        let mut ids = vec![];
        {
            let mut reg = self.reg.lock().unwrap();
            for mut info in saved {
                if settings.account(&info.account).is_none() || reg.threads.contains_key(&info.id) {
                    continue;
                }
                reg.next_id = reg.next_id.max(info.id + 1);
                reg.next_number = reg.next_number.max(info.number + 1);
                info.status = Status::Exited;
                info.busy = false;
                ids.push(info.id);
                reg.threads.insert(info.id, Entry { info, token: new_token(), proc: None, last: None, generation: 0 });
            }
        }
        let _ = persist::clear(&self.data_dir.join("threads.json"));
        let mut first_err = None;
        for id in ids {
            if let Err(e) = self.launch(id, Launch::Resume) {
                first_err.get_or_insert(e);
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    pub fn discard_saved(&self) {
        self.saved.lock().unwrap().clear();
        let _ = persist::clear(&self.data_dir.join("threads.json"));
    }

    // -----------------------------------------------------------------------------------------
    // The conversation.

    /// Streams a thread's conversation to the window (what it has so far first).
    pub fn attach(&self, id: u32, sink: EventSinkUi) -> anyhow::Result<()> {
        let p = self.view_of(id).ok_or_else(|| anyhow::anyhow!("thread {id} is not running"))?;
        p.attach(sink);
        Ok(())
    }

    /// The last lines of the conversation as text.
    pub fn screen(&self, id: u32, lines: usize) -> anyhow::Result<String> {
        let p = self.view_of(id).ok_or_else(|| anyhow::anyhow!("thread {id} is not running"))?;
        Ok(p.text(lines))
    }

    /// Sends a message: a new turn, or queued after the current one.
    pub fn send(&self, id: u32, message: &str) -> anyhow::Result<()> {
        let p = self.proc_of(id).ok_or_else(|| anyhow::anyhow!("thread {id} is not running"))?;
        let clean = message.replace("\r\n", "\n");
        if clean.trim().is_empty() {
            anyhow::bail!("the message is empty");
        }
        p.send(&clean)?;
        self.update(id, |i| {
            i.busy = true;
            if i.status != Status::Starting {
                i.status = Status::Running;
            }
        });
        Ok(())
    }

    /// The same, for the front door.
    pub async fn send_message(&self, id: u32, message: &str) -> anyhow::Result<()> {
        self.send(id, message)
    }

    /// Stops the thread's current turn; the conversation stays open.
    pub fn interrupt(&self, id: u32) -> anyhow::Result<()> {
        let p = self.proc_of(id).ok_or_else(|| anyhow::anyhow!("thread {id} is not running"))?;
        p.interrupt()
    }

    // -----------------------------------------------------------------------------------------
    // What threads tell us.

    pub fn on_hook(&self, token: &str, ev: HookEvent) -> bool {
        let Some(info) = self.by_token(token) else { return false };
        let id = info.id;
        match ev {
            HookEvent::SessionStart { session_id } => {
                if let Some(sid) = session_id.filter(|s| *s != info.session_id) {
                    self.update(id, |i| i.session_id = sid);
                }
            }
            HookEvent::PromptSubmitted => {
                self.update(id, |i| {
                    i.status = Status::Running;
                    i.busy = true;
                });
            }
            HookEvent::Stopped => {
                self.update(id, |i| {
                    if matches!(i.status, Status::Starting | Status::Running | Status::Attention) {
                        i.status = Status::Idle;
                    }
                    i.busy = false;
                });
            }
            HookEvent::NeedsYou => {
                self.update(id, |i| i.status = Status::Attention);
            }
            HookEvent::Other => {}
        }
        true
    }

    pub fn report(&self, id: u32, status: &str, summary: &str, details: Option<String>) -> anyhow::Result<()> {
        let st = match status {
            "done" => Status::Done,
            "blocked" => Status::Blocked,
            "failed" => Status::Failed,
            other => anyhow::bail!("status must be done, blocked or failed, not '{other}'"),
        };
        let report = Report { status: status.into(), summary: summary.into(), details, at: now_ms() };
        self.update(id, |i| {
            i.report = Some(report);
            i.status = st;
            i.busy = false;
        });
        Ok(())
    }

    /// Waits until every thread in `ids` has settled (reported, idle, waiting for a person,
    /// limited or ended) or `timeout` passes; answers with where each one is.
    pub async fn wait(&self, ids: &[u32], timeout: Duration) -> Vec<WaitItem> {
        let mut rx = self.version.subscribe();
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let items = self.wait_items(ids);
            if items.iter().all(|i| i.settled) {
                return items;
            }
            match tokio::time::timeout_at(deadline, rx.changed()).await {
                Ok(Ok(())) => continue,
                _ => return self.wait_items(ids),
            }
        }
    }

    fn wait_items(&self, ids: &[u32]) -> Vec<WaitItem> {
        let reg = self.reg.lock().unwrap();
        ids.iter()
            .map(|id| match reg.threads.get(id) {
                Some(e) => WaitItem {
                    thread_id: *id,
                    title: e.info.title.clone(),
                    account: e.info.account.clone(),
                    status: e.info.status,
                    settled: !e.info.busy || e.info.status.settled() && e.info.status != Status::Idle,
                    report: e.info.report.clone(),
                },
                None => WaitItem { thread_id: *id, title: "(closed)".into(), account: String::new(), status: Status::Exited, settled: true, report: None },
            })
            .collect()
    }

    /// The thread's last report and the last thing it said, from its transcript.
    pub fn result(&self, id: u32) -> anyhow::Result<serde_json::Value> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        let settings = self.settings();
        let config = settings.account(&info.account).map(|a| a.config_path());
        let last = config
            .and_then(|c| accounts::find_transcript(&c, &info.session_id))
            .and_then(|t| accounts::last_assistant_text(&t))
            .map(|t| truncate(&t, 20_000));
        Ok(serde_json::json!({
            "threadId": id,
            "title": info.title,
            "account": info.account,
            "status": info.status,
            "report": info.report,
            "lastMessage": last,
        }))
    }
}

fn new_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

fn short_title(task: &str) -> String {
    let line = task.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    truncate(line, 40)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}â€¦", s.chars().take(max).collect::<String>())
    }
}

// ---------------------------------------------------------------------------------------------

#[cfg(test)]
pub mod testing {
    //! A fake process for tests: records what was sent and what it was launched with.
    use super::*;
    use crate::chat::EventSink;

    #[derive(Default)]
    pub struct FakeProc {
        pub sent: Mutex<Vec<String>>,
        pub interrupted: Mutex<u32>,
        pub killed: Mutex<bool>,
        pub screen: Mutex<String>,
        pub events: Mutex<Option<EventSink>>,
    }

    impl FakeProc {
        pub fn emit(&self, e: ProcEvent) {
            self.events.lock().unwrap().as_ref().unwrap()(e);
        }
    }

    impl Proc for FakeProc {
        fn send(&self, text: &str) -> anyhow::Result<()> {
            self.sent.lock().unwrap().push(text.to_string());
            Ok(())
        }
        fn interrupt(&self) -> anyhow::Result<()> {
            *self.interrupted.lock().unwrap() += 1;
            Ok(())
        }
        fn kill(&self) {
            *self.killed.lock().unwrap() = true;
            if let Some(ev) = self.events.lock().unwrap().as_ref() {
                ev(ProcEvent::Exited(Some(1)));
            }
        }
        fn text(&self, _: usize) -> String {
            self.screen.lock().unwrap().clone()
        }
        fn attach(&self, _: EventSinkUi) {}
    }

    #[derive(Default)]
    pub struct FakeSpawner {
        pub launched: Mutex<Vec<(LaunchSpec, Arc<FakeProc>)>>,
    }

    impl Spawner for Arc<FakeSpawner> {
        fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
            let p = Arc::new(FakeProc::default());
            *p.events.lock().unwrap() = Some(events);
            self.launched.lock().unwrap().push((spec.clone(), p.clone()));
            Ok(p)
        }
    }

    pub fn core() -> (Arc<Core>, Arc<FakeSpawner>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(dir.path().to_path_buf(), Box::new(spawner.clone()));
        let mut s = core.settings();
        s.claude_path = "claude-test.exe".into();
        s.project_dir = Some(dir.path().to_string_lossy().into_owned());
        // Accounts in the temp folder, so nothing touches the real config folders.
        s.accounts[0].config_dir = Some(dir.path().join("cfg-main").to_string_lossy().into_owned());
        s.accounts[1].config_dir = Some(dir.path().join("cfg-sub").to_string_lossy().into_owned());
        core.save_settings(s).unwrap();
        core.set_port(4321);
        (core, spawner, dir)
    }

    impl FakeSpawner {
        pub fn last(&self) -> (LaunchSpec, Arc<FakeProc>) {
            self.launched.lock().unwrap().last().cloned().unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn worker(core: &Core, account: &str, task: &str) -> u32 {
        core.spawn(SpawnReq { account: account.into(), task: Some(task.into()), ..Default::default() }).unwrap()
    }

    #[test]
    fn spawn_launches_claude_in_json_mode_with_session_hooks_mcp_and_sends_the_task() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "write the parser");
        let (spec, proc) = spawner.last();
        assert_eq!(spec.program, "claude-test.exe");
        let a = &spec.args;
        assert_eq!(&a[..5], ["-p", "--input-format", "stream-json", "--output-format", "stream-json"]);
        assert!(a.contains(&"--dangerously-skip-permissions".to_string()));
        let info = core.get(id).unwrap();
        let sid = a.iter().position(|x| x == "--session-id").unwrap();
        assert_eq!(a[sid + 1], info.session_id);
        assert!(a.contains(&"--settings".to_string()));
        assert!(a.contains(&"--append-system-prompt-file".to_string()));
        // The task goes in on stdin, never as an argument.
        assert!(!a.contains(&"write the parser".to_string()));
        assert_eq!(*proc.sent.lock().unwrap(), ["write the parser"]);
        let mcp = a.iter().position(|x| x == "--mcp-config").unwrap();
        assert!(spec.env.set.iter().any(|(k, _)| k == "CLAUDE_CONFIG_DIR"));
        assert_eq!(info.number, 1);
        assert_eq!(info.title, "write the parser");
        assert!(info.busy);
        assert_eq!(info.status, Status::Starting);

        let mcp_file = std::fs::read_to_string(&a[mcp + 1]).unwrap();
        assert!(mcp_file.contains("http://127.0.0.1:4321/mcp"));
        assert!(mcp_file.contains(&core.token_of(id).unwrap()));
    }

    #[test]
    fn manual_threads_get_hooks_but_no_tools_and_start_ready() {
        let (core, spawner, _d) = core();
        let id = core.spawn(SpawnReq { role: Some(Role::Manual), account: "sub".into(), ..Default::default() }).unwrap();
        let (spec, proc) = spawner.last();
        assert!(spec.args.contains(&"--settings".to_string()));
        assert!(!spec.args.contains(&"--mcp-config".to_string()));
        assert!(proc.sent.lock().unwrap().is_empty());
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Idle);
        assert!(!i.busy);
    }

    #[test]
    fn the_stream_drives_the_status_and_stop_interrupts() {
        let (core, spawner, _d) = core();
        let id = core.spawn(SpawnReq { role: Some(Role::Manual), account: "main".into(), ..Default::default() }).unwrap();
        let (_, proc) = spawner.last();
        core.send(id, "hello\r\nthere").unwrap();
        assert_eq!(*proc.sent.lock().unwrap(), ["hello\nthere"]);
        assert_eq!(core.get(id).unwrap().status, Status::Running);
        assert!(core.send(id, "  ").is_err());
        proc.emit(ProcEvent::Working);
        core.interrupt(id).unwrap();
        assert_eq!(*proc.interrupted.lock().unwrap(), 1);
        proc.emit(ProcEvent::TurnEnded { error: true });
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Idle);
        assert!(!i.busy);
        // A report outlives the end of the turn.
        core.report(id, "done", "x", None).unwrap();
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert_eq!(core.get(id).unwrap().status, Status::Done);
    }

    #[test]
    fn hooks_drive_the_status() {
        let (core, _s, _d) = core();
        let id = worker(&core, "main", "task");
        let tok = core.token_of(id).unwrap();
        assert!(core.on_hook(&tok, HookEvent::PromptSubmitted));
        assert_eq!(core.get(id).unwrap().status, Status::Running);
        core.on_hook(&tok, HookEvent::NeedsYou);
        assert_eq!(core.get(id).unwrap().status, Status::Attention);
        core.send(id, "1").unwrap();
        assert_eq!(core.get(id).unwrap().status, Status::Running);
        core.on_hook(&tok, HookEvent::Stopped);
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Idle);
        assert!(!i.busy);
        core.on_hook(&tok, HookEvent::SessionStart { session_id: Some("new-sid".into()) });
        assert_eq!(core.get(id).unwrap().session_id, "new-sid");
        assert!(!core.on_hook("bad token", HookEvent::Stopped));
    }

    #[test]
    fn report_then_stop_keeps_the_report_status() {
        let (core, _s, _d) = core();
        let id = worker(&core, "main", "task");
        let tok = core.token_of(id).unwrap();
        core.on_hook(&tok, HookEvent::PromptSubmitted);
        core.report(id, "done", "added foo()", None).unwrap();
        core.on_hook(&tok, HookEvent::Stopped);
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Done);
        assert_eq!(i.report.unwrap().summary, "added foo()");
        assert!(core.report(id, "maybe", "x", None).is_err());
    }

    #[test]
    fn process_events_exit_and_limit() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "sub", "task");
        let (_, proc) = spawner.last();
        let ev = proc.events.lock().unwrap();
        ev.as_ref().unwrap()(ProcEvent::Limited);
        assert_eq!(core.get(id).unwrap().status, Status::Limited);
        ev.as_ref().unwrap()(ProcEvent::Exited(Some(0)));
        assert_eq!(core.get(id).unwrap().status, Status::Exited);
        assert!(core.send(id, "x").is_err());
        // What it said can still be read.
        *proc.screen.lock().unwrap() = "last words".into();
        assert_eq!(core.screen(id, 10).unwrap(), "last words");
    }

    #[tokio::test]
    async fn send_message_sends_one_user_message() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        core.on_hook(&core.token_of(id).unwrap(), HookEvent::Stopped);
        core.send_message(id, "fix the test\r\nplease").await.unwrap();
        let (_, proc) = spawner.last();
        assert_eq!(*proc.sent.lock().unwrap(), ["task", "fix the test\nplease"]);
        let i = core.get(id).unwrap();
        assert!(i.busy);
        assert_eq!(i.status, Status::Running);
    }

    #[tokio::test]
    async fn wait_returns_when_all_settle_or_on_timeout() {
        let (core, _s, _d) = core();
        let a = worker(&core, "main", "a");
        let b = worker(&core, "sub", "b");
        let c2 = core.clone();
        let t = tokio::spawn(async move { c2.wait(&[a, b], Duration::from_secs(5)).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        core.report(a, "done", "A", None).unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!t.is_finished());
        core.on_hook(&core.token_of(b).unwrap(), HookEvent::Stopped);
        let items = t.await.unwrap();
        assert!(items.iter().all(|i| i.settled));
        assert_eq!(items[0].report.as_ref().unwrap().summary, "A");
        assert_eq!(items[1].status, Status::Idle);

        let c = worker(&core, "main", "c");
        let items = core.wait(&[c, 999], Duration::from_millis(50)).await;
        assert!(!items[0].settled);
        assert!(items[1].settled);
    }

    #[test]
    fn move_copies_transcript_and_resumes_on_the_other_account() {
        let (core, spawner, d) = core();
        let id = worker(&core, "main", "task");
        let sid = core.get(id).unwrap().session_id;
        let proj = d.path().join("cfg-main").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(format!("{sid}.jsonl")), "{}").unwrap();
        let (_, old) = spawner.last();
        assert_eq!(core.move_to_other(id).unwrap(), "sub");
        assert!(*old.killed.lock().unwrap());
        let i = core.get(id).unwrap();
        assert_eq!(i.account, "sub");
        assert_eq!(i.origin.as_deref(), Some("main"));
        // The old process's exit came after the move: it must not mark the new one exited.
        assert_eq!(i.status, Status::Idle);
        let (spec, _) = spawner.last();
        let r = spec.args.iter().position(|x| x == "--resume").unwrap();
        assert_eq!(spec.args[r + 1], sid);
        assert!(d.path().join("cfg-sub").join("projects").join("C--p").join(format!("{sid}.jsonl")).is_file());
        // Moving back clears the badge.
        core.move_to_other(id).unwrap();
        assert_eq!(core.get(id).unwrap().origin, None);
    }

    #[test]
    fn saved_threads_come_back_resumed() {
        let (core, _s, d) = core();
        let id = worker(&core, "sub", "task");
        core.rename(id, "Parser");
        let list = core.list();
        drop(core);

        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(d.path().to_path_buf(), Box::new(spawner.clone()));
        assert_eq!(core.saved().len(), list.len());
        core.restore_saved().unwrap();
        let back = core.get(id).unwrap();
        assert_eq!(back.title, "Parser");
        assert_eq!(back.session_id, list.iter().find(|t| t.id == id).unwrap().session_id);
        // New threads number after the old ones.
        let n = worker(&core, "main", "next");
        assert_eq!(core.get(n).unwrap().number, back.number + 1);
        assert!(core.saved().is_empty());
    }

    #[test]
    fn closing_removes_and_kills() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, p) = spawner.last();
        core.close(id);
        assert!(*p.killed.lock().unwrap());
        assert!(core.get(id).is_none());
    }

    #[test]
    fn spawn_refuses_unknown_account_and_missing_folder() {
        let (core, _s, _d) = core();
        assert!(core.spawn(SpawnReq { account: "nope".into(), ..Default::default() }).is_err());
        assert!(core.spawn(SpawnReq { account: "main".into(), cwd: Some("Z:\\nowhere\\at\\all".into()), ..Default::default() }).is_err());
        assert!(core.list().is_empty());
    }
}
