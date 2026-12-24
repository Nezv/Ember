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
use crate::catalog::{Access, Catalog, LADDER, Provider};
use crate::flow::{Card, Kept, Wake};
use crate::turns;
use shell_contract::SettingsFile;
use crate::hooks::{self, HookEvent};
use crate::items::{self, Item, NativePlans, PlanReader};
use crate::persist;
use crate::usage;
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
    /// Opened by the person: a plain chat.
    Manual,
    /// The project's main chat: proposes workers, is told how they end.
    Orchestrator,
    /// Checks what workers did.
    Evaluator,
}

impl Role {
    /// One of the two chats every project has at the top of its list.
    pub fn seat(self) -> bool {
        self.id().is_some()
    }

    /// A seat's name in the settings.
    pub fn id(self) -> Option<&'static str> {
        match self {
            Role::Orchestrator => Some("orchestrator"),
            Role::Evaluator => Some("evaluator"),
            _ => None,
        }
    }
}

/// A part of a chat that ran on another provider, before it was switched.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Earlier {
    pub provider: Provider,
    #[serde(default)]
    pub account: String,
    pub session_id: String,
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
    /// The item of its project's plan it works under (`S023`); none = Unsorted, or no plan.
    #[serde(default)]
    pub item: Option<String>,
    /// The section of the project's reports it works on (`D01 S01`, `divisions.rs`); several may share one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The title it had before it was sorted into an item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_title: Option<String>,
    /// Sorted already (new threads are born sorted): never worked out again.
    #[serde(default)]
    pub sorted: bool,
    /// Filed again by the inheritance list: once, so a later rename stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refiled: bool,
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
    /// The model it runs on (`opus`, `sonnet`, `haiku` or a full name); none = Claude Code's own.
    #[serde(default)]
    pub model: Option<String>,
    /// Its effort: low, medium, high, xhigh or max; none = Claude Code's own.
    #[serde(default)]
    pub effort: Option<String>,
    /// How full its context is, from the last message and turn.
    #[serde(default)]
    pub usage: Option<Usage>,
    /// Put away: its session ended, listed apart until taken out again.
    #[serde(default)]
    pub archived: bool,
    /// The last usage limit it hit, kept after the reset (then it is stale) until it works again.
    #[serde(default)]
    pub limit: Option<Limit>,
    /// When it last did or said anything (ms); 0 in lists saved before this was kept.
    #[serde(default)]
    pub activity_at: u64,
    /// When it was last given a message (ms): a report older than this is not this work's.
    #[serde(default)]
    pub prompt_at: u64,
    /// A worker whose process Ember ended after it reported and its turn ended: nothing was left
    /// to do. The next message resumes it on the same conversation (`send_with`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retired: bool,
    /// Whose model it runs on.
    #[serde(default)]
    pub provider: Provider,
    #[serde(default)]
    pub access: Access,
    /// The provider's own id for the conversation (Codex, Gemini).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external: Option<String>,
    /// Its parts on other providers, before it was switched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Earlier>,
    /// The card it was started from (`flow.rs`); `parent` is the chat that proposed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<u32>,
    /// When its parent was told how its latest work ended.
    #[serde(default)]
    pub told_at: u64,
    /// It was at work when it hit its limit: it goes on by itself after the reset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub busy_before_limit: bool,
    /// What it is doing now, in a few words.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// Its task list: done, of how many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<(u32, u32)>,
    /// Subagents and background commands running.
    #[serde(default, skip_deserializing)]
    pub background: u32,
    /// The project it belongs to: the one it was assigned to by hand when it ran in an old folder
    /// (Tandem's, `inherit.rs`), else the known project its folder is in, else its own folder
    /// (`items::project_for`). Worked out again on every list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// A usage limit a thread hit.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Limit {
    /// When it was seen (ms).
    pub seen_at: u64,
    /// When it resets (ms), when Claude Code said.
    pub resets_at: Option<u64>,
}

/// A limit that names no reset is taken to last one 5-hour window from when it was seen.
pub const LIMIT_GUESS_MS: u64 = 5 * 3600 * 1000;

impl Limit {
    /// When it resets: the time it named, or the guess.
    pub fn resets(&self) -> u64 {
        self.resets_at.unwrap_or(self.seen_at + LIMIT_GUESS_MS)
    }
    pub fn passed(&self, now: u64) -> bool {
        now >= self.resets()
    }
}

/// What a thread is doing, for whoever checks on it from outside.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// On a turn (or just started with a task).
    Working,
    /// Waiting for a person: a permission prompt, a question in the window.
    Waiting,
    /// Reported (done, blocked or failed: see the report) and given nothing since.
    Done,
    /// Running, its turn over, nothing reported since its last message.
    Idle,
    /// Its process is not running.
    Ended,
    /// Hit the usage limit, and the reset has not come yet.
    Limited,
}

/// The state of a thread: `alive` = its process runs.
pub fn state_of(info: &ThreadInfo, alive: bool, now: u64) -> State {
    let reported = info.report.as_ref().is_some_and(|r| r.at >= info.prompt_at);
    match info.status {
        Status::Starting | Status::Running => State::Working,
        Status::Attention => State::Waiting,
        Status::Limited if !limit_of(info).passed(now) => State::Limited,
        Status::Done | Status::Blocked | Status::Failed => State::Done,
        _ if reported => State::Done,
        _ if !alive => State::Ended,
        _ => State::Idle,
    }
}

/// The thread's limit; a limited thread from a list saved before limits were kept counts from
/// when its status last changed.
fn limit_of(info: &ThreadInfo) -> Limit {
    info.limit.clone().unwrap_or(Limit { seen_at: info.status_at, resets_at: None })
}

/// A time as ISO 8601 with the local offset ("2026-12-03T22:20:00+01:00").
pub fn iso(ms: u64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ms as i64).single() {
        Some(t) => t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        None => String::new(),
    }
}

/// The worktree a folder is in (`<project>/.worktrees/<name>/...`), if it is in one.
pub fn worktree_of(cwd: &str) -> Option<String> {
    let parts: Vec<&str> = cwd.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    parts.iter().position(|p| *p == ".worktrees").and_then(|i| parts.get(i + 1)).map(|s| s.to_string())
}

/// One thread as the front door hands it out (`list_threads`, `thread_status`): all times ISO.
pub fn status_json(info: &ThreadInfo, alive: bool, now: u64) -> serde_json::Value {
    let limit = (info.status == Status::Limited || info.limit.is_some()).then(|| {
        let l = limit_of(info);
        serde_json::json!({
            "resetsAt": iso(l.resets()),
            "resetKnown": l.resets_at.is_some(),
            "passed": l.passed(now),
            "seenAt": iso(l.seen_at),
        })
    });
    let activity = [info.activity_at, info.status_at, info.report.as_ref().map_or(0, |r| r.at)].into_iter().max().unwrap_or(0);
    serde_json::json!({
        "id": info.id,
        "number": info.number,
        "title": info.title,
        "role": info.role,
        "item": info.item,
        "project": info.project,
        "provider": info.provider,
        "account": info.account,
        "doing": info.doing,
        "tasks": info.tasks.map(|(d, t)| format!("{d}/{t}")),
        "state": state_of(info, alive, now),
        "status": info.status,
        "running": alive,
        // Not running, but the next message (send_to_thread, the window) starts it again.
        "resumable": !alive,
        "busy": info.busy,
        "archived": info.archived,
        "limit": limit,
        "lastActivity": iso(activity),
        "model": info.model,
        "effort": info.effort,
        "context": info.usage.as_ref().map(|u| serde_json::json!({ "used": u.context, "window": u.window, "cost": u.cost })),
        "usage": info.usage,
        "cwd": info.cwd,
        "worktree": worktree_of(&info.cwd),
        "report": info.report.as_ref().map(|r| serde_json::json!({ "status": r.status, "summary": r.summary, "at": iso(r.at) })),
        "now": iso(now),
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Tokens in the context at the last message.
    pub context: u64,
    /// The model's context window, once a turn has ended.
    pub window: Option<u64>,
    /// What this session has cost so far, in USD (list prices).
    pub cost: f64,
}

/// Claude's efforts; the others' are in the catalog.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// A model and an effort to switch to; `None` keeps what it is.
#[derive(Clone, Debug, Default)]
pub struct Config {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub access: Option<Access>,
}

impl Config {
    pub fn check(&self) -> anyhow::Result<()> {
        if let Some(e) = &self.effort {
            if !LADDER.contains(&e.as_str()) {
                anyhow::bail!("effort must be one of {}, not '{e}'", LADDER.join(", "));
            }
        }
        if let Some(m) = &self.model {
            if m.trim().is_empty() || m.contains(char::is_whitespace) {
                anyhow::bail!("model must be a name like opus, sonnet or haiku, not '{m}'");
            }
        }
        Ok(())
    }
}

impl ThreadInfo {
    pub fn label(&self) -> String {
        format!("Thread #{} · {}", self.number, self.title)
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
    /// The item of the folder's plan; checked by the caller (`item_title`).
    pub item: Option<String>,
    /// The section of the reports it works on; none: the one its title starts with.
    pub section: Option<String>,
    pub task: Option<String>,
    pub cwd: Option<String>,
    /// None: the defaults (the last model and effort chosen in the window).
    pub config: Config,
    /// None: the one the model belongs to, else Claude.
    pub provider: Option<Provider>,
    /// The card it is started from.
    pub card: Option<u32>,
}

/// A chat the person opens, with its first message.
#[derive(Clone, Debug, Default)]
pub struct NewChat {
    pub role: Option<Role>,
    pub provider: Option<Provider>,
    /// None or "auto": the one with most room.
    pub account: Option<String>,
    pub config: Config,
    pub cwd: String,
    pub text: String,
    pub pictures: Vec<crate::images::Pasted>,
}

/// The line between two sessions of one chat.
fn goes_on(from: Provider, to: Provider) -> serde_json::Value {
    let text = if from == to { "Context reset".to_string() } else { format!("Goes on with {}", to.label()) };
    serde_json::json!({ "type": "tandem", "kind": "switch", "text": text, "history": true })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Launch {
    Fresh,
    Resume,
    /// A retired worker given a message: its conversation again, and never its first task again,
    /// even when the transcript can't be found (the message that follows is what it gets).
    Continue,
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

pub type MapRunner = Arc<dyn Fn(&Path) -> Result<String, String> + Send + Sync>;

pub type ChangeListener = Box<dyn Fn(Vec<ThreadInfo>) + Send + Sync>;

pub struct Core {
    pub data_dir: PathBuf,
    /// The shared settings file (Shell's); Ember reads and writes only its own fields.
    pub settings_file: Arc<SettingsFile>,
    /// Threads that ran in an old folder, and the project each belongs to now (`inherit.rs`).
    inherited: Mutex<crate::inherit::Inheritance>,
    /// Projects whose folder went into another one's.
    pub places: crate::places::Places,
    /// Reads a project's plan (`ws progress --json`).
    plans: Mutex<Arc<dyn PlanReader>>,
    /// The project map's plans, kept until their file changes, and the parser that reads them.
    maps: crate::map::MapCache,
    map_runner: Mutex<MapRunner>,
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
    /// The app is closing: the list on disk keeps what each thread was doing before the end.
    closing: std::sync::atomic::AtomicBool,
    /// Usage for the right pane (limits from the stream, tokens from the transcripts).
    pub usage: Arc<usage::Tracker>,
    pub catalog: Catalog,
    pub quotas: crate::quotas::Quotas,
    pub cards: Kept<Card>,
    pub wakes: Kept<Wake>,
    pub evals: Kept<crate::evals::Batch>,
    /// Tells the windows something by name (`cards`, `wakes`, `catalog`, `quotas`).
    teller: Mutex<Option<Teller>>,
    /// With a saver running, a change only marks the list; it is written once a second.
    lazy: std::sync::atomic::AtomicBool,
    unsaved: std::sync::atomic::AtomicBool,
}

pub type Teller = Box<dyn Fn(&str, serde_json::Value) + Send + Sync>;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

const WORKER_PROMPT: &str = include_str!("../prompts/worker.md");
const ORCHESTRATOR_PROMPT: &str = include_str!("../prompts/orchestrator.md");
/// The entries of the threads that were deleted, the last thousand.
const DELETED: &str = "deleted.json";

impl Core {
    /// A core with its own settings file in `data_dir` (tests, and Ember run alone).
    pub fn new(data_dir: PathBuf, spawner: Box<dyn Spawner>) -> Arc<Core> {
        let file = SettingsFile::open(data_dir.join("settings.json"), "Ember", &[]);
        Core::with_settings(data_dir, file, spawner)
    }

    /// The core as Shell starts it: the settings file is Shell's, shared with the other modules.
    pub fn with_settings(data_dir: PathBuf, settings_file: Arc<SettingsFile>, spawner: Box<dyn Spawner>) -> Arc<Core> {
        settings_file.defaults(&serde_json::Value::Object(Settings::default().own_fields()));
        let saved = persist::load(&data_dir.join("threads.json"));
        let (cards, wakes) = crate::flow::open(&data_dir);
        let (version, _) = tokio::sync::watch::channel(0u64);
        Arc::new_cyclic(|me| Core {
            settings_file,
            inherited: Mutex::new(Default::default()),
            places: Default::default(),
            plans: Mutex::new(Arc::new(NativePlans)),
            maps: Default::default(),
            map_runner: Mutex::new(Arc::new(crate::map::native_runner())),
            // A deleted thread's number is never given again: reports name their writer by it.
            reg: Mutex::new({
                let after = persist::load(&data_dir.join(DELETED)).iter().map(|t| t.id.max(t.number) + 1).max().unwrap_or(1);
                Registry { next_id: after, next_number: after, ..Default::default() }
            }),
            saved: Mutex::new(saved),
            version,
            port: AtomicU16::new(0),
            spawner,
            listener: Mutex::new(None),
            me: me.clone(),
            external_key: Mutex::new(None),
            closing: std::sync::atomic::AtomicBool::new(false),
            usage: Arc::new(usage::Tracker::new(data_dir.join("usage.json"))),
            catalog: Catalog::open(data_dir.join("catalog.json")),
            quotas: Default::default(),
            cards,
            wakes,
            evals: Kept::open(data_dir.join("evals.json")),
            teller: Mutex::new(None),
            lazy: Default::default(),
            unsaved: Default::default(),
            data_dir,
        })
    }

    pub fn set_plans(&self, reader: Arc<dyn PlanReader>) {
        *self.plans.lock().unwrap() = reader;
    }

    pub fn set_map_runner(&self, run: MapRunner) {
        *self.map_runner.lock().unwrap() = run;
    }

    /// The project map's data for the project `folder` is in (its message when the plan can't be
    /// read); the parser runs again only when the plan file changed.
    pub fn plan_map(&self, folder: &str) -> Arc<crate::map::PlanMap> {
        let run = self.map_runner.lock().unwrap().clone();
        self.maps.get(Path::new(folder), |d: &Path| run(d))
    }

    /// The items of the plan of the folder's project; empty when it has none.
    pub fn plan_items(&self, folder: &str) -> anyhow::Result<Vec<Item>> {
        let reader = self.plans.lock().unwrap().clone();
        reader.items(folder)
    }

    /// A new thread's item and title, checked against the plan of the folder it starts in (a
    /// worktree also counts its project's plan, which may be newer). With a plan, an item is
    /// required and the title is `S023 Short name` (`name`, else taken from the task). A fix of the
    /// project's FIXES.md (`F002`) may be named instead, and is titled the same way.
    pub fn item_title(&self, folder: &str, item: Option<&str>, name: Option<&str>, task: Option<&str>) -> anyhow::Result<(Option<String>, Option<String>)> {
        self.item_title_in(folder, item, name, task, false).map(|(i, t, _)| (i, t))
    }

    /// `item_title`, and with `new_fix` a fix that isn't listed yet is accepted (the window: Nez's
    /// own choice) when the folder is in a project; the third value says it must be listed.
    fn item_title_in(&self, folder: &str, item: Option<&str>, name: Option<&str>, task: Option<&str>, new_fix: bool) -> anyhow::Result<(Option<String>, Option<String>, bool)> {
        let item = item.map(str::trim).filter(|s| !s.is_empty());
        let name = name.map(str::trim).filter(|s| !s.is_empty());
        let named = |found: &Item| match name {
            Some(n) => n.to_string(),
            None => {
                let from = task.map(|t| items::heading(t).unwrap_or_else(|| t.lines().find(|l| !l.trim().is_empty()).unwrap_or("")));
                Some(items::short_name(from.unwrap_or_default())).filter(|n| !n.is_empty()).unwrap_or_else(|| items::short_name(&found.name))
            }
        };
        if let Some(fix) = item.filter(|i| items::is_fix(i)) {
            let Some(found) = items::fixes_of(folder).into_iter().find(|f| f.id == fix) else {
                if new_fix {
                    if items::fixes_file(folder).is_none() {
                        anyhow::bail!("{folder} is in no project (no project.toml), so it keeps no fixes");
                    }
                    return Ok((Some(fix.to_string()), Some(items::titled(fix, name.unwrap_or_default())?), true));
                }
                anyhow::bail!("{fix} is not a fix of the project in {folder}: add it to FIXES.md first");
            };
            return Ok((Some(fix.to_string()), Some(items::titled(fix, &named(&found))?), false));
        }
        let base = items::base_folder(folder);
        let mut plan = self.plan_items(folder)?;
        if plan.is_empty() && base != folder {
            plan = self.plan_items(&base)?;
        }
        if plan.is_empty() {
            if let Some(i) = item {
                anyhow::bail!("{folder} has no plan (PROGRESS.md) with items, so there is no item {i}");
            }
            return Ok((None, name.map(String::from), false));
        }
        let Some(item) = item else {
            anyhow::bail!("{folder} has a plan: name the item the thread works under (item, e.g. {})", plan[0].id);
        };
        if !plan.iter().any(|i| i.id == item) && base != folder {
            plan = self.plan_items(&base)?;
        }
        let Some(found) = plan.iter().find(|i| i.id == item) else {
            anyhow::bail!("{item} is not an item of the plan in {folder}; add it to PROGRESS.md first");
        };
        Ok((Some(item.to_string()), Some(items::titled(item, &named(found))?), false))
    }

    /// A thread started from the window: on the account it names, under the item or fix picked
    /// (a new fix is listed in the project's FIXES.md once the thread has its number).
    pub fn new_from_window(&self, account: String, cwd: String, item: Option<&str>, name: Option<&str>) -> anyhow::Result<u32> {
        let (item, title, new_fix) = self.item_title_in(&cwd, item, name, None, true)?;
        let req = SpawnReq { role: Some(Role::Manual), origin: Some(account.clone()), account, cwd: Some(cwd.clone()), item: item.clone(), title: title.clone(), ..Default::default() };
        let id = self.spawn(req)?;
        if let (true, Some(fix), Some(title)) = (new_fix, item, title) {
            let number = self.get(id).map(|t| t.number).unwrap_or(id);
            items::add_fix(&cwd, &fix, items::leading_id(&title).map_or(title.as_str(), |(_, r)| r), number)?;
        }
        Ok(id)
    }

    /// Threads saved before threads had items: each sorted once, from its title, the inheritance
    /// list (which may name it) and its first prompt. Run before the saved list is first read (the list is in by then).
    /// Then the list's re-filings: a thread already filed gets the item and name written for it, once.
    fn sort_saved(&self) {
        let settings = self.settings();
        for t in self.saved.lock().unwrap().iter_mut().filter(|t| !t.sorted) {
            let prompt = t.task.clone().filter(|p| !p.trim().is_empty()).or_else(|| {
                let config = settings.account(&t.account)?.config_path();
                accounts::first_prompt(&accounts::find_transcript(&config, &t.session_id)?)
            });
            let (given, named) = {
                let list = self.inherited.lock().unwrap();
                (list.item_of(t.id, &t.cwd), list.title_of(t.id, &t.cwd))
            };
            let (item, title) = items::sort(&t.title, prompt.as_deref(), given.as_deref(), named.as_deref());
            if title != t.title {
                t.old_title = Some(std::mem::replace(&mut t.title, title));
            }
            t.item = item;
            t.sorted = true;
        }
        let list = self.inherited.lock().unwrap();
        for t in self.saved.lock().unwrap().iter_mut().filter(|t| !t.refiled) {
            let Some((item, name)) = list.refile_of(t.id, &t.cwd, &t.session_id) else { continue };
            let title = format!("{item} {name}");
            if title != t.title {
                let old = std::mem::replace(&mut t.title, title);
                t.old_title.get_or_insert(old);
            }
            t.item = Some(item);
            t.refiled = true;
        }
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

    pub fn set_teller(&self, f: Teller) {
        *self.teller.lock().unwrap() = Some(f);
    }

    pub fn emit(&self, what: &str, v: serde_json::Value) {
        if let Some(f) = self.teller.lock().unwrap().as_ref() {
            f(what, v);
        }
    }

    pub fn settings(&self) -> Settings {
        Settings::from_value(self.settings_file.get())
    }

    /// Writes Ember's own fields; the others in the file (the app's name, the projects, other
    /// modules') are left as they are.
    pub fn save_settings(&self, s: Settings) -> anyhow::Result<()> {
        let own = s.own_fields();
        self.settings_file.update(|m| m.extend(own))
    }

    /// The threads that ran in an old folder and the project each belongs to now.
    pub fn set_inheritance(&self, list: crate::inherit::Inheritance) {
        *self.inherited.lock().unwrap() = list;
    }

    /// Threads as the window and the front door see them: each with the project it belongs to.
    fn dressed(&self, mut list: Vec<ThreadInfo>) -> Vec<ThreadInfo> {
        let settings = self.settings();
        let inherited = self.inherited.lock().unwrap();
        let saved = settings.extra.get("projects").and_then(|p| p.as_array());
        let saved: Vec<String> = saved.into_iter().flatten().filter_map(|p| p["path"].as_str().map(String::from)).collect();
        let home = crate::places::home(&saved);
        let known: Vec<String> = saved.into_iter().chain(inherited.threads.iter().map(|t| t.project.clone())).collect();
        let new: Vec<String> = known.iter().filter_map(|k| self.places.moved(k)).collect();
        let known: Vec<String> = known.into_iter().chain(new).collect();
        for t in &mut list {
            let project = inherited.project_of(t.id, &t.cwd).unwrap_or_else(|| items::project_for(&known, &t.cwd));
            t.project = Some(self.places.project(home.as_deref(), &project));
        }
        list
    }

    pub fn list(&self) -> Vec<ThreadInfo> {
        let list: Vec<ThreadInfo> = self.reg.lock().unwrap().threads.values().map(|e| e.info.clone()).collect();
        self.dressed(list)
    }

    pub fn get(&self, id: u32) -> Option<ThreadInfo> {
        let info = self.reg.lock().unwrap().threads.get(&id).map(|e| e.info.clone());
        info.and_then(|i| self.dressed(vec![i]).pop())
    }

    pub fn saved(&self) -> Vec<ThreadInfo> {
        self.sort_saved();
        let list = self.saved.lock().unwrap().clone();
        self.dressed(list)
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
    pub(crate) fn changed(&self) {
        self.version.send_modify(|v| *v += 1);
        let list = self.list();
        if self.lazy.load(Ordering::SeqCst) {
            self.unsaved.store(true, Ordering::SeqCst);
        } else if !self.closing.load(Ordering::SeqCst) {
            let _ = persist::save(&self.data_dir.join("threads.json"), &list);
        }
        if let Some(f) = self.listener.lock().unwrap().as_ref() {
            f(list);
        }
    }

    /// From now on the list is written by `save_now`, called about once a second, instead of at
    /// every change: it is long, and a chat at work changes it all the time.
    pub fn save_lazily(&self) {
        self.lazy.store(true, Ordering::SeqCst);
    }

    /// Writes the list if something changed since.
    pub fn save_now(&self) {
        if self.unsaved.swap(false, Ordering::SeqCst) && !self.closing.load(Ordering::SeqCst) {
            let _ = persist::save(&self.data_dir.join("threads.json"), &self.list());
        }
    }

    /// Changes a thread's own notes without telling the windows.
    pub(crate) fn touch(&self, id: u32, f: impl FnOnce(&mut ThreadInfo)) {
        if let Some(e) = self.reg.lock().unwrap().threads.get_mut(&id) {
            f(&mut e.info);
        }
        self.unsaved.store(true, Ordering::SeqCst);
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
        let provider = req.provider.or_else(|| req.config.model.as_deref().and_then(Provider::of_model)).unwrap_or_default();
        if provider.is_claude() && settings.account(&req.account).is_none() {
            anyhow::bail!("no account named '{}'", req.account);
        }
        if crate::catalog::program(provider, &settings).is_none() {
            anyhow::bail!("{}'s program was not found on this PC: name it in Settings", provider.label());
        }
        req.config.check()?;
        let role = req.role.unwrap_or(Role::Worker);
        let mut usual = settings.choice(provider);
        if role == Role::Worker && provider.is_claude() {
            usual.model = Some(crate::catalog::WORKER_MODEL.into());
        }
        let model = req.config.model.clone().or(usual.model).filter(|m| !m.is_empty());
        let effort = self.fitting(provider, model.as_deref(), req.config.effort.clone().or(usual.effort));
        let access = req.config.access.or(usual.access).unwrap_or(if provider.is_claude() { Access::Full } else { Access::Write });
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
        // The section is kept apart: a chat's name is plain words.
        let (named, title) = match crate::divisions::tag_of(&title) {
            Some((tag, rest)) if !rest.is_empty() => (Some(tag), rest.to_string()),
            _ => (None, title),
        };
        let section = req.section.as_deref().and_then(crate::divisions::place_of).or(named);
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
                account: if provider.is_claude() { req.account.clone() } else { String::new() },
                origin: req.origin.clone().filter(|o| provider.is_claude() && *o != req.account),
                parent: req.parent,
                title,
                item: req.item.clone(),
                section,
                old_title: None,
                sorted: true,
                refiled: false,
                cwd,
                task: req.task.clone(),
                session_id: uuid::Uuid::new_v4().to_string(),
                status: Status::Starting,
                busy: req.task.is_some(),
                report: None,
                started_at: now,
                status_at: now,
                launch: 0,
                model,
                effort,
                usage: None,
                archived: false,
                limit: None,
                activity_at: now,
                prompt_at: if req.task.is_some() { now } else { 0 },
                retired: false,
                provider,
                access,
                external: None,
                earlier: vec![],
                card: req.card,
                told_at: 0,
                busy_before_limit: false,
                doing: None,
                tasks: None,
                background: 0,
                project: None,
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

    /// The effort as the model takes it: the nearest one below when it has not that one.
    fn fitting(&self, p: Provider, model: Option<&str>, effort: Option<String>) -> Option<String> {
        let effort = effort.filter(|e| !e.is_empty())?;
        let has = self.catalog.efforts(p, model.unwrap_or_default());
        if has.is_empty() || has.contains(&effort) {
            return Some(effort);
        }
        let rank = |e: &str| LADDER.iter().position(|l| *l == e).unwrap_or(3);
        has.iter().rev().find(|e| rank(e) <= rank(&effort)).or(has.first()).cloned()
    }

    /// The project's Orchestrator or Evaluator, when it has one open.
    pub fn seat(&self, role: Role, dir: &str) -> Option<u32> {
        let key = crate::inherit::norm(dir);
        self.list().iter().filter(|t| t.role == role && !t.archived && t.project.as_deref().is_some_and(|p| crate::inherit::norm(p) == key)).map(|t| t.id).max()
    }

    /// Opens the project's Orchestrator or Evaluator, on what was last chosen for new chats.
    pub fn open_seat(&self, role: Role, dir: &str) -> anyhow::Result<u32> {
        self.open_chat(&NewChat { role: Some(role), cwd: dir.into(), ..Default::default() })
    }

    /// A chat from the window: opened on the provider and account chosen, its first message sent.
    /// The choices become what the next one starts with. A seat that is open already just gets
    /// the message.
    pub fn open_chat(&self, new: &NewChat) -> anyhow::Result<u32> {
        let role = new.role.unwrap_or(Role::Manual);
        let cwd = if new.cwd.trim().is_empty() { self.default_cwd() } else { new.cwd.clone() };
        let wants = !new.text.trim().is_empty() || !new.pictures.is_empty();
        if role.seat() {
            if let Some(id) = self.seat(role, &cwd) {
                if wants {
                    self.send_with(id, &new.text, &new.pictures)?;
                }
                return Ok(id);
            }
        }
        self.open_fresh(new, None)
    }

    /// A chat of its own, even when the project has one in that role; `title` when it has a name.
    pub(crate) fn open_fresh(&self, new: &NewChat, title: Option<String>) -> anyhow::Result<u32> {
        let role = new.role.unwrap_or(Role::Manual);
        let cwd = if new.cwd.trim().is_empty() { self.default_cwd() } else { new.cwd.clone() };
        let wants = !new.text.trim().is_empty() || !new.pictures.is_empty();
        let settings = self.settings();
        // A seat opened by itself (a review) runs on what the person chose for it.
        let seat = role.id().filter(|_| new.provider.is_none() && new.config.model.is_none()).and_then(|r| settings.seats.get(r)).cloned();
        let config = match &seat {
            Some(s) => Config { model: s.choice.model.clone(), effort: s.choice.effort.clone(), access: s.choice.access },
            None => new.config.clone(),
        };
        let provider = seat.as_ref().map(|s| s.provider).or(new.provider).or_else(|| config.model.as_deref().and_then(Provider::of_model)).unwrap_or(settings.default_provider);
        let usual = seat.map_or_else(|| settings.choice(provider).account, |s| s.choice.account);
        let named = new.account.clone().or(usual).filter(|a| !a.is_empty() && a != "auto");
        let account = match named {
            _ if !provider.is_claude() => String::new(),
            Some(a) => a,
            None => self.pick_account()?,
        };
        let title = match role {
            _ if title.is_some() => title.unwrap_or_default(),
            Role::Orchestrator => "Orchestrator".to_string(),
            Role::Evaluator => "Evaluator".to_string(),
            _ if new.text.trim().is_empty() => "New chat".to_string(),
            _ => short_title(&new.text),
        };
        let id = self.spawn(SpawnReq { role: Some(role), provider: Some(provider), account, title: Some(title), cwd: Some(cwd), config, ..Default::default() })?;
        if wants {
            self.send_with(id, &new.text, &new.pictures)?;
        }
        Ok(id)
    }

    /// Keeps what the person chose, as what new chats start with on every device.
    pub fn remember(&self, provider: Provider, c: &Config, account: Option<Option<String>>) -> anyhow::Result<()> {
        c.check()?;
        let mut s = self.settings();
        s.default_provider = provider;
        if provider.is_claude() {
            s.default_model = c.model.clone().or(s.default_model);
            s.default_effort = c.effort.clone().or(s.default_effort);
        }
        let mine = s.choices.entry(provider.id().into()).or_default();
        mine.model = c.model.clone().or(mine.model.take());
        mine.effort = c.effort.clone().or(mine.effort.take());
        mine.access = c.access.or(mine.access);
        if let Some(a) = account {
            mine.account = a.filter(|a| a != "auto");
        }
        self.save_settings(s)?;
        self.emit("choices", self.choices());
        Ok(())
    }

    /// Keeps what a seat runs on, apart from what new chats start with.
    pub fn remember_seat(&self, role: Role, provider: Provider, c: &Config, account: Option<String>) -> anyhow::Result<()> {
        c.check()?;
        let Some(id) = role.id() else { return Ok(()) };
        let mut s = self.settings();
        let choice = accounts::Choice { model: c.model.clone(), effort: c.effort.clone(), account: account.filter(|a| a != "auto"), access: c.access };
        s.seats.insert(id.into(), accounts::SeatChoice { provider, choice });
        self.save_settings(s)?;
        self.emit("choices", self.choices());
        Ok(())
    }

    /// How large a Claude chat grows before it is compacted; Claude Code takes no less than 100k.
    pub fn set_context(&self, tokens: u32) -> anyhow::Result<()> {
        let mut s = self.settings();
        s.context_window = tokens.clamp(100_000, 1_000_000);
        self.save_settings(s)?;
        self.emit("choices", self.choices());
        // Claude Code reads it as it starts: the chats that wait take it now, the busy ones at their next start.
        let waiting: Vec<u32> = {
            let reg = self.reg.lock().unwrap();
            reg.threads.values().filter(|e| e.proc.is_some() && e.info.provider.is_claude() && e.info.status == Status::Idle && !e.info.busy && e.info.background == 0).map(|e| e.info.id).collect()
        };
        for id in waiting {
            self.end_quietly(id);
            self.launch(id, Launch::Resume)?;
        }
        Ok(())
    }

    /// What new chats start with, per provider; what each seat runs on; the reply style.
    pub fn choices(&self) -> serde_json::Value {
        let s = self.settings();
        let per: serde_json::Map<String, serde_json::Value> = Provider::ALL.iter().map(|p| (p.id().to_string(), serde_json::to_value(s.choice(*p)).unwrap_or_default())).collect();
        serde_json::json!({ "provider": s.default_provider, "choices": per, "seats": s.seats, "context": hooks::context_size(s.context_window) })
    }

    pub fn default_cwd(&self) -> String {
        self.settings()
            .project_dir
            .filter(|d| Path::new(d).is_dir())
            .unwrap_or_else(|| accounts::home().to_string_lossy().into_owned())
    }

    /// A thread whose folder is gone, or went into another project, goes on in its project's, with its
    /// conversation.
    fn follow_folder(&self, id: u32) -> anyhow::Result<()> {
        let Some(info) = self.get(id) else { return Ok(()) };
        let gone = || info.project.clone().filter(|p| !Path::new(&info.cwd).is_dir() && Path::new(p).is_dir());
        let Some(to) = self.places.moved(&info.cwd).or_else(gone) else { return Ok(()) };
        if let Some(a) = self.settings().account(&info.account).filter(|_| info.provider.is_claude()) {
            accounts::transcript_to(&a.config_path(), &info.session_id, Path::new(&to))?;
        }
        self.update(id, |i| i.cwd = to);
        Ok(())
    }

    /// Writes the thread's run files and starts its process.
    fn launch(&self, id: u32, mode: Launch) -> anyhow::Result<()> {
        self.follow_folder(id)?;
        let settings = self.settings();
        let (info, token, generation) = {
            let mut reg = self.reg.lock().unwrap();
            let e = reg.threads.get_mut(&id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
            e.generation += 1;
            (e.info.clone(), e.token.clone(), e.generation)
        };
        let run = self.data_dir.join("run").join(id.to_string());
        std::fs::create_dir_all(&run)?;
        let prompt = self.system_prompt(&info);
        // The first prompt goes in on stdin, like every later one.
        let task = info.task.clone().filter(|t| !t.trim().is_empty());
        let (spec, resume) = if info.provider.is_claude() {
            self.claude_spec(&info, &settings, mode, &run, &token, &prompt)?
        } else {
            let resume = matches!(mode, Launch::Resume | Launch::Continue) && info.external.is_some();
            (self.turns_spec(&info, &settings, &token, prompt)?, resume)
        };
        let first = if resume || mode == Launch::Continue { None } else { task };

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
                e.info.retired = false;
                e.info.archived = false;
                e.info.doing = None;
                e.info.background = 0;
                if busy {
                    e.info.prompt_at = now_ms();
                }
            }
        }
        self.changed();
        Ok(())
    }

    /// Claude Code in print mode with JSON both ways: Ember draws the chat itself from the events.
    fn claude_spec(&self, info: &ThreadInfo, settings: &Settings, mode: Launch, run: &Path, token: &str, prompt: &str) -> anyhow::Result<(LaunchSpec, bool)> {
        let account = settings.account(&info.account).ok_or_else(|| anyhow::anyhow!("no account '{}'", info.account))?.clone();
        let port = self.port();
        let mut args: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--forward-subagent-text"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut arg = |list: &[&str]| args.extend(list.iter().map(|s| s.to_string()));
        // Its questions and permissions come to the window, on any device (`ProcEvent::Asks`).
        arg(&["--permission-prompt-tool", "stdio"]);
        match (info.access, settings.skip_permissions) {
            (Access::Read, skip) => {
                arg(&["--permission-mode", "plan"]);
                if skip {
                    arg(&["--allow-dangerously-skip-permissions"]);
                }
            }
            (_, true) => arg(&["--dangerously-skip-permissions"]),
            _ => {}
        }
        args.extend(settings.extra_args.iter().cloned());

        let hooks_file = run.join("hooks.json");
        std::fs::write(&hooks_file, hooks::settings_json(port, token, hooks::context_size(settings.context_window)).to_string())?;
        args.push("--settings".into());
        args.push(hooks_file.to_string_lossy().into_owned());

        // What it can do is what we give it: Claude Code's few tools, ours (by who calls) and the project's own.
        args.push("--tools".into());
        args.push(crate::tools::claude_tools(info.role, info.access));
        let mcp_file = run.join("mcp.json");
        let mcp = serde_json::json!({ "mcpServers": { crate::tools::SERVER: {
            "type": "http",
            "url": format!("http://127.0.0.1:{port}/mcp"),
            "headers": { "Authorization": format!("Bearer {token}") },
            // At hand from the start: else Claude Code gives only their names, and the chat first has to look
            // each one up before it can use it.
            "alwaysLoad": true
        }}});
        std::fs::write(&mcp_file, mcp.to_string())?;
        if !prompt.is_empty() {
            let prompt_file = run.join("prompt.md");
            std::fs::write(&prompt_file, prompt)?;
            args.push("--append-system-prompt-file".into());
            args.push(prompt_file.to_string_lossy().into_owned());
        }
        // Last of the options that take several values, so nothing after it is read as one.
        args.push("--mcp-config".into());
        args.push(mcp_file.to_string_lossy().into_owned());
        // The account's connectors stay out. Where Claude Code asks before it trusts a project's servers, it still does.
        if settings.skip_permissions {
            let own = Path::new(&info.cwd).join(".mcp.json");
            if std::fs::read(&own).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).is_some_and(|v| v["mcpServers"].is_object()) {
                args.push(own.to_string_lossy().into_owned());
            }
            args.push("--strict-mcp-config".into());
        }

        let resume = matches!(mode, Launch::Resume | Launch::Continue) && accounts::find_transcript(&account.config_path(), &info.session_id).is_some();
        if resume {
            // A chat moved between the person's own accounts goes on under the one it is on now.
            args.push("--allow-account-switch".into());
            args.push("--resume".into());
        } else {
            args.push("--session-id".into());
        }
        args.push(info.session_id.clone());
        if let Some(m) = &info.model {
            args.push("--model".into());
            args.push(route_model(m));
        }
        if let Some(e) = &info.effort {
            args.push("--effort".into());
            args.push(e.clone());
        }
        args.push("-n".into());
        args.push(info.label());
        let env = account.env(std::env::vars());
        Ok((LaunchSpec { program: settings.claude_path.clone(), args, cwd: PathBuf::from(&info.cwd), env, history: self.history_of(info), images: Some(self.images_dir()), turns: None, thread: info.id }, resume))
    }

    /// Codex or Gemini: a run of their CLI per turn (`turns.rs`).
    fn turns_spec(&self, info: &ThreadInfo, settings: &Settings, token: &str, prompt: String) -> anyhow::Result<LaunchSpec> {
        let program = crate::catalog::program(info.provider, settings).ok_or_else(|| anyhow::anyhow!("{}'s program was not found on this PC: name it in Settings", info.provider.label()))?;
        let mcp = (info.provider == Provider::Codex).then(|| (format!("http://127.0.0.1:{}/mcp", self.port()), token.to_string()));
        let turn = turns::TurnSpec {
            provider: info.provider,
            model: info.model.clone(),
            effort: info.effort.clone(),
            access: info.access,
            external: info.external.clone(),
            instructions: prompt,
            mcp,
            record: self.record_of(&info.session_id),
        };
        Ok(LaunchSpec { program, cwd: PathBuf::from(&info.cwd), history: self.history_of(info), images: Some(self.images_dir()), turns: Some(turn), thread: info.id, ..Default::default() })
    }

    /// Where a Codex or Gemini conversation is written.
    pub(crate) fn record_of(&self, session: &str) -> PathBuf {
        self.data_dir.join("chats").join(format!("{session}.jsonl"))
    }

    /// The accounts as the usage pane needs them: (id, config folder) and (id, label).
    pub fn usage_accounts(&self) -> (Vec<(String, PathBuf)>, Vec<(String, String)>) {
        let s = self.settings();
        (
            s.accounts.iter().map(|a| (a.id.clone(), a.config_path())).collect(),
            s.accounts.iter().map(|a| (a.id.clone(), a.label.clone())).collect(),
        )
    }

    pub fn usage_view(&self) -> usage::UsageView {
        self.usage.view(&self.usage_accounts().1, now_ms())
    }

    /// Reads new transcript lines and tells the window what changed (called off the UI thread).
    pub fn usage_tick(&self, scan: bool, now_please: bool) {
        let (mut dirs, labels) = self.usage_accounts();
        if scan {
            dirs.push((usage::CODEX.into(), usage::codex_home()));
            self.usage.scan(&dirs, now_ms());
        }
        self.usage.publish(&labels, now_ms(), now_please);
    }

    /// Asks the CLI for an account's limits: one tiny call (see `usage::probe_args`), in the
    /// background. Only when the person asks: it uses a little of the account's usage.
    pub fn refresh_usage(&self, account: &str) -> anyhow::Result<()> {
        let settings = self.settings();
        let acc = settings.account(account).ok_or_else(|| anyhow::anyhow!("no account {account}"))?.clone();
        let Some(me) = self.me.upgrade() else { return Ok(()) };
        if me.usage.is_refreshing(account) {
            return Ok(());
        }
        me.usage.set_refreshing(account, true);
        me.usage_tick(false, true);
        let program = settings.claude_path.clone();
        let cwd = std::env::temp_dir();
        let account = account.to_string();
        std::thread::Builder::new().name("usage-refresh".into()).spawn(move || {
            let env = acc.env(std::env::vars());
            if let Ok(Some(l)) = usage::probe_limits(&program, &env, &cwd, std::time::Duration::from_secs(90)) {
                me.usage.on_limits(&account, l);
            }
            me.usage.set_refreshing(&account, false);
            me.usage_tick(true, true);
        })?;
        Ok(())
    }

    /// What Workstation tells a chat about its place, and nothing else: empty for a plain chat.
    /// The window shows it whole ("What was sent").
    /// Which sections of the reports were read (`divisions.rs`).
    pub fn read_marks(&self) -> std::path::PathBuf {
        self.data_dir.join("reports_read.json")
    }

    pub fn system_prompt(&self, info: &ThreadInfo) -> String {
        let root = info.project.clone().or_else(|| self.get(info.id).and_then(|t| t.project)).unwrap_or(info.cwd.clone());
        let project = root.split(['/', '\\']).rfind(|p| !p.is_empty()).unwrap_or("this project").to_string();
        let app = self.settings_file.app_name();
        // Gemini's CLI takes no tools of ours: it writes them in words.
        let tools = info.provider != Provider::Gemini;
        let mut more: Vec<&str> = vec![];
        let text = match info.role {
            // The Evaluator too: it sees what it is given to evaluate, and nothing said about it.
            Role::Manual | Role::Evaluator => return String::new(),
            Role::Worker => {
                more.push(if tools {
                    "- When you are finished, call `report_result` once, then stop: `done` (complete and checked: what you changed and how you checked it), `blocked` (you need a decision or something you can't get: say exactly what) or `failed` (why, and what you tried). After a follow-up, report again."
                } else {
                    "- When you are finished, end with your report: what you changed and how you checked it, or what stopped you."
                });
                WORKER_PROMPT
            }
            Role::Orchestrator => {
                if tools {
                    more.push("- The threads the person speaks of (\"chats\" too) are the ones in `list_threads`: the list they see at the left, under the same divisions, with `No division` for the rest, by the same #numbers. Look there, and nowhere else, to find, change or delete them. Most messages need none of these tools.");
                }
                ORCHESTRATOR_PROMPT
            }
        };
        if tools {
            more.push("- Pictures you make for the person (a render, a screenshot, a chart): show them with `show_images`.");
        }
        if info.provider.is_claude() {
            more.push("- A command that takes more than a few minutes: run it in the background and end your turn; you are woken when it ends. Never wait for one in a loop.");
        }
        let start = if tools { " with `start_threads`, which sets them going at once" } else {
            " by writing a block that starts with ```dispatch and holds one JSON object, which sets them going at once: {\"summary\": \"…\", \"workers\": [{\"title\": \"…\", \"brief\": \"…\", \"provider\": \"claude\", \"model\": \"sonnet\", \"effort\": \"high\", \"files\": [], \"section\": \"D01 S01\", \"wave\": 1}]} (with \"ask\": true they wait for the person's Run)"
        };
        // The app has the name of one of the projects: whose chat this is must not be in doubt.
        let apart = if project.eq_ignore_ascii_case(&app) { String::new() } else {
            format!(" {app} is only the app this chat is shown in, and a project with an Orchestrator of its own: its folder, its code and its files are not yours, not even to look something up. What your tools cannot do in it, say so.")
        };
        let reports = if info.role == Role::Worker { crate::divisions::told(Path::new(&root), info.section.as_deref(), info.number) } else { String::new() };
        let text = text
            .replace("{{SECTION}}", &reports)
            .replace("{{TOOLS}}", &more.join("\n"))
            .replace("{{START}}", start)
            .replace("{{APART}}", &apart)
            .replace("{{APP}}", &app)
            .replace("{{THREAD}}", &info.label())
            .replace("{{FOLDER}}", &root)
            .replace("{{PROJECT}}", &project);
        // What does not apply leaves no gap.
        text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").replace("\n\n\n", "\n\n").trim().to_string()
    }

    fn on_proc_event(&self, id: u32, generation: u64, ev: ProcEvent) {
        {
            let mut reg = self.reg.lock().unwrap();
            match reg.threads.get_mut(&id) {
                // Kept without a redraw: the front door reads it when asked.
                Some(e) if e.generation == generation => e.info.activity_at = now_ms(),
                _ => return,
            }
        }
        match ev {
            ProcEvent::Exited(_) => {
                {
                    let mut reg = self.reg.lock().unwrap();
                    if let Some(e) = reg.threads.get_mut(&id) {
                        // A retired thread's process was moved to `last` already.
                        if let Some(p) = e.proc.take() {
                            e.last = Some(p);
                        }
                    }
                }
                self.update(id, |i| {
                    if !i.retired {
                        i.status = Status::Exited;
                    }
                    i.busy = false;
                    i.doing = None;
                    i.background = 0;
                });
            }
            ProcEvent::Limited { resets_at } => {
                let Some(old) = self.get(id) else { return };
                // One limit shows as several events (the rate-limit event, the message, the
                // turn's end): the first that names its reset wins.
                let same = old.status == Status::Limited && old.limit.as_ref().is_some_and(|l| !l.passed(now_ms()));
                let resets_at = if same { old.limit.as_ref().and_then(|l| l.resets_at).or(resets_at) } else { resets_at };
                let seen_at = if same { old.limit.as_ref().map_or(now_ms(), |l| l.seen_at) } else { now_ms() };
                let limit = Some(Limit { seen_at, resets_at });
                if !same || old.limit != limit {
                    self.update(id, |i| {
                        i.busy_before_limit = i.busy || (same && i.busy_before_limit);
                        i.status = Status::Limited;
                        i.busy = false;
                        i.limit = limit;
                        i.doing = None;
                    });
                }
            }
            ProcEvent::Working => {
                // Working again: the limit (if any) is over.
                if self.get(id).is_some_and(|i| matches!(i.status, Status::Starting | Status::Idle | Status::Attention | Status::Limited)) {
                    self.update(id, |i| {
                        i.status = Status::Running;
                        i.busy = true;
                        i.limit = None;
                    });
                } else if self.get(id).is_some_and(|i| i.limit.is_some()) {
                    self.update(id, |i| i.limit = None);
                }
            }
            ProcEvent::Usage { context, window, cost } => {
                let Some((provider, old)) = self.get(id).map(|i| (i.provider, i.usage.unwrap_or_default())) else { return };
                // Gemini says what a turn took once, when it ends; the others leave records.
                if let Some(tokens) = context.filter(|_| provider == Provider::Gemini) {
                    self.usage.count("gemini", tokens, now_ms());
                }
                let mut u = old.clone();
                if let Some(c) = context {
                    u.context = c;
                }
                if window.is_some() {
                    u.window = window;
                }
                if let Some(c) = cost {
                    u.cost = c;
                }
                // Every message moves the count a little: tell the window only when it shows.
                let moved = u.context.abs_diff(old.context) >= 2000 || u.window != old.window || (u.cost - old.cost).abs() >= 0.01;
                if moved || old.context == 0 {
                    self.update(id, |i| i.usage = Some(u));
                } else if let Some(e) = self.reg.lock().unwrap().threads.get_mut(&id) {
                    // Kept, but not worth a redraw or a save.
                    e.info.usage = Some(u);
                }
            }
            ProcEvent::Windows(l) => {
                if let Some(account) = self.get(id).map(|i| i.account) {
                    self.usage.on_limits(&account, l);
                }
            }
            ProcEvent::Doing(text) => {
                self.update(id, |i| i.doing = text);
            }
            ProcEvent::Tasks { done, total } => {
                self.update(id, |i| i.tasks = (total > 0).then_some((done, total)));
            }
            ProcEvent::Background(n) => {
                self.update(id, |i| i.background = n);
            }
            ProcEvent::Asks(what) => {
                self.update(id, |i| {
                    i.status = Status::Attention;
                    i.doing = Some(what);
                });
            }
            ProcEvent::Answered => {
                self.update(id, |i| {
                    if i.status == Status::Attention {
                        i.status = Status::Running;
                    }
                    i.doing = None;
                });
            }
            ProcEvent::External(external) => {
                self.update(id, |i| i.external = Some(external));
            }
            ProcEvent::Models(models) => {
                if self.catalog.hear(Provider::Claude, crate::catalog::claude_models(&models)) {
                    self.emit("catalog", self.catalog.view(&self.settings()));
                }
            }
            ProcEvent::Proposes(said) => self.read_blocks(id, &said),
            ProcEvent::TurnEnded { .. } => {
                if self.get(id).is_some_and(|i| i.busy || matches!(i.status, Status::Starting | Status::Running | Status::Attention)) {
                    self.update(id, |i| {
                        if matches!(i.status, Status::Starting | Status::Running | Status::Attention) {
                            i.status = Status::Idle;
                        }
                        i.busy = false;
                    });
                }
                self.retire_if_finished(id);
            }
        }
    }

    /// The completion path: a worker that reported (done, blocked or failed) for its latest
    /// message and whose turn has ended keeps no process. Before, nothing ended it, so done threads
    /// stayed `running: true` for good, each holding a claude.exe. Its conversation stays readable
    /// (`last`), and a message resumes it.
    fn retire_if_finished(&self, id: u32) {
        let proc = {
            let mut reg = self.reg.lock().unwrap();
            let Some(e) = reg.threads.get_mut(&id) else { return };
            let i = &e.info;
            let reported = i.report.as_ref().is_some_and(|r| r.at >= i.prompt_at);
            let finished = matches!(i.status, Status::Done | Status::Blocked | Status::Failed);
            if i.role != Role::Worker || !reported || !finished || i.busy || e.proc.is_none() {
                return;
            }
            e.info.retired = true;
            e.info.doing = None;
            let p = e.proc.take();
            e.last = p.clone();
            p
        };
        // Never kill while holding the registry lock: the exit event comes back through it.
        if let Some(p) = proc {
            p.kill();
        }
        self.changed();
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

    /// Deletes threads: off the list, out of History, with what waits for them. Their entries are kept in
    /// `deleted.json`, and the conversations stay where each program wrote them, so a mistake can be mended by hand.
    /// Answers how many.
    pub fn delete(&self, ids: &[u32]) -> anyhow::Result<usize> {
        let gone: Vec<ThreadInfo> = ids.iter().filter_map(|id| self.get(*id)).collect();
        if gone.is_empty() {
            return Ok(0);
        }
        let file = self.data_dir.join(DELETED);
        let mut kept = persist::load(&file);
        kept.extend(gone.iter().cloned());
        kept.drain(..kept.len().saturating_sub(1000));
        // First kept, then gone.
        persist::save(&file, &kept)?;
        let entries: Vec<Entry> = {
            let mut reg = self.reg.lock().unwrap();
            gone.iter().filter_map(|t| reg.threads.remove(&t.id)).collect()
        };
        for p in entries.iter().filter_map(|e| e.proc.clone()) {
            p.kill();
        }
        let ids: Vec<u32> = gone.iter().map(|t| t.id).collect();
        for id in &ids {
            self.cancel_wake(*id);
            let _ = std::fs::remove_dir_all(self.data_dir.join("run").join(id.to_string()));
        }
        self.forget_evals(&ids);
        self.changed();
        Ok(ids.len())
    }

    /// Changes several threads' entries, told once.
    fn change_all(&self, ids: &[u32], f: impl Fn(&mut ThreadInfo)) {
        {
            let mut reg = self.reg.lock().unwrap();
            for id in ids {
                if let Some(e) = reg.threads.get_mut(id) {
                    f(&mut e.info);
                }
            }
        }
        self.changed();
    }

    /// Archives threads (each ends, and keeps its conversation) or takes them out again.
    pub fn archive(&self, ids: &[u32], archived: bool) {
        if archived {
            ids.iter().filter(|id| self.running(**id)).for_each(|id| self.stop(*id));
        }
        self.change_all(ids, |i| {
            i.archived = archived;
            i.busy &= !archived;
        });
    }

    /// Where threads belong in the reports: `D01 S01`, a division alone, or nowhere.
    pub fn set_section(&self, ids: &[u32], section: Option<&str>) {
        self.change_all(ids, |i| i.section = section.map(String::from));
    }

    /// Its process runs.
    pub fn running(&self, id: u32) -> bool {
        self.proc_of(id).is_some()
    }

    pub fn stop_all(&self) {
        self.save_now();
        self.closing.store(true, Ordering::SeqCst);
        let procs: Vec<_> = self.reg.lock().unwrap().threads.values().filter_map(|e| e.proc.clone()).collect();
        for p in procs {
            p.kill();
        }
    }

    /// Starts an ended thread again on its conversation.
    pub fn resume(&self, id: u32) -> anyhow::Result<()> {
        if self.get(id).is_some_and(|i| i.archived) {
            self.update(id, |i| i.archived = false);
        }
        if self.proc_of(id).is_some() {
            return Ok(());
        }
        self.launch(id, Launch::Resume)
    }

    /// Archives a thread (ends its session, keeps it and its conversation) or takes it out again.
    pub fn set_archived(&self, id: u32, archived: bool) {
        if archived {
            self.stop(id);
        }
        self.update(id, |i| {
            i.archived = archived;
            if archived {
                i.busy = false;
            }
        });
    }

    /// Renames a thread. One with an item keeps its id in front; an id typed first files it under
    /// that item or fix instead (a fix not listed yet is added to FIXES.md); only an id keeps the
    /// short name. A thread with no item in a folder with no such id takes the title as typed.
    pub fn rename(&self, id: u32, title: &str) -> anyhow::Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Ok(());
        }
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        let short = items::leading_id(&info.title).map_or(info.title.as_str(), |(_, r)| r).to_string();
        let (item, title, new_fix) = match (&info.item, items::leading_id(title)) {
            (None, None) => (None, title.to_string(), false),
            (Some(item), None) => (Some(item.clone()), items::titled(item, title)?, false),
            (Some(item), Some((typed, rest))) if *item == typed => (Some(typed.clone()), items::titled(&typed, if rest.is_empty() { &short } else { rest })?, false),
            (had, Some((typed, rest))) => match self.item_title_in(&info.cwd, Some(&typed), Some(if rest.is_empty() { &short } else { rest }), None, true) {
                Ok((item, t, new_fix)) => (item, t.unwrap_or_else(|| title.to_string()), new_fix),
                Err(_) if had.is_none() => (None, title.to_string(), false),
                Err(e) => return Err(e),
            },
        };
        if let (true, Some(fix)) = (new_fix, &item) {
            items::add_fix(&info.cwd, fix, items::leading_id(&title).map_or(title.as_str(), |(_, r)| r), info.number)?;
        }
        self.update(id, |i| {
            i.item = item;
            i.title = title;
        });
        Ok(())
    }

    /// Moves a thread to the other account.
    pub fn move_to_other(&self, id: u32) -> anyhow::Result<String> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        let to = self.settings().other_account(&info.account).ok_or_else(|| anyhow::anyhow!("no other account"))?.id.clone();
        self.move_to(id, &to)
    }

    /// Moves a Claude thread to an account: copies its transcript over, ends the process and
    /// resumes the conversation there (or starts its task again when it has no transcript yet).
    pub fn move_to(&self, id: u32, account: &str) -> anyhow::Result<String> {
        let settings = self.settings();
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        if !info.provider.is_claude() {
            anyhow::bail!("only Claude has accounts here");
        }
        let from = settings.account(&info.account).ok_or_else(|| anyhow::anyhow!("no account"))?.clone();
        let to = settings.account(account).ok_or_else(|| anyhow::anyhow!("no account '{account}'"))?.clone();
        if from.id == to.id {
            return Ok(to.id);
        }
        accounts::copy_transcript(&from.config_path(), &to.config_path(), &info.session_id)?;
        let was_running = self.end_quietly(id);
        self.update(id, |i| {
            if i.origin.is_none() {
                i.origin = Some(from.id.clone());
            }
            i.account = to.id.clone();
            if i.origin.as_deref() == Some(i.account.as_str()) {
                i.origin = None;
            }
            // The limit was the other account's.
            i.limit = None;
            i.busy_before_limit = false;
            if !was_running {
                i.status = Status::Exited;
            }
        });
        self.cancel_wake(id);
        if was_running {
            self.launch(id, Launch::Resume)?;
        }
        Ok(to.id)
    }

    /// Ends a thread's process so that nothing it still says touches the one that follows; tells
    /// whether there was one.
    fn end_quietly(&self, id: u32) -> bool {
        let proc = {
            let mut reg = self.reg.lock().unwrap();
            let Some(e) = reg.threads.get_mut(&id) else { return false };
            e.generation += 1;
            e.last = None;
            e.proc.take()
        };
        let was = proc.is_some();
        if let Some(p) = proc {
            p.kill();
        }
        was
    }

    /// Empties a chat's context: a new session of the same model, which knows nothing of what was said (D42);
    /// what is shown stays whole.
    pub fn reset(&self, id: u32) -> anyhow::Result<()> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        if info.busy || info.background > 0 {
            anyhow::bail!("it is working: stop this turn first, then reset");
        }
        if self.session_history(info.provider, &info.account, &info.session_id, &self.settings()).is_empty() {
            return Ok(());
        }
        self.end_quietly(id);
        self.update(id, |i| {
            i.earlier.push(Earlier { provider: i.provider, account: i.account.clone(), session_id: i.session_id.clone() });
            i.session_id = uuid::Uuid::new_v4().to_string();
            i.external = None;
            i.origin = None;
            i.usage = None;
            i.tasks = None;
            i.status = Status::Exited;
        });
        self.launch(id, Launch::Continue)
    }

    /// Goes on with a conversation on another provider: a new session there, which is not told what
    /// was said before (D41); what is shown stays whole (`earlier`).
    fn switch_provider(&self, id: u32, to: Provider, config: &Config) -> anyhow::Result<()> {
        let settings = self.settings();
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        if info.busy {
            anyhow::bail!("it is working: stop this turn first, then switch");
        }
        if crate::catalog::program(to, &settings).is_none() {
            anyhow::bail!("{}'s program was not found on this PC: name it in Settings", to.label());
        }
        let account = match (to.is_claude(), settings.choice(to).account) {
            (false, _) => String::new(),
            (_, Some(a)) if settings.account(&a).is_some() => a,
            _ => self.pick_account()?,
        };
        let said_something = !self.history_of(&info).is_empty() || self.view_of(id).and_then(|p| p.last_text()).is_some();
        self.end_quietly(id);
        let usual = settings.choice(to);
        let model = config.model.clone().or(usual.model);
        let effort = self.fitting(to, model.as_deref(), config.effort.clone().or(usual.effort));
        self.update(id, |i| {
            if said_something {
                i.earlier.push(Earlier { provider: i.provider, account: i.account.clone(), session_id: i.session_id.clone() });
            }
            i.provider = to;
            i.account = account;
            i.origin = None;
            i.session_id = uuid::Uuid::new_v4().to_string();
            i.external = None;
            i.model = model;
            i.effort = effort;
            i.access = config.access.or(usual.access).unwrap_or(if to.is_claude() { Access::Full } else { Access::Write });
            i.usage = None;
            i.limit = None;
            i.tasks = None;
            i.status = Status::Exited;
        });
        self.launch(id, Launch::Continue)
    }

    /// Brings back the threads saved when the app last closed: all of them listed (ended, their
    /// conversation readable), and the ones in `start` running again on their conversation.
    pub fn restore_saved(&self, start: &[u32]) -> anyhow::Result<()> {
        self.sort_saved();
        let mut saved = std::mem::take(&mut *self.saved.lock().unwrap());
        self.take_imports(&mut saved);
        let settings = self.settings();
        let mut ids = vec![];
        {
            let mut reg = self.reg.lock().unwrap();
            for mut info in saved {
                if (info.provider.is_claude() && settings.account(&info.account).is_none()) || reg.threads.contains_key(&info.id) {
                    continue;
                }
                reg.next_id = reg.next_id.max(info.id + 1);
                reg.next_number = reg.next_number.max(info.number + 1);
                // A worker that had reported for its last message was finished, whether or not
                // its process still ran at the close: a message resumes it (`retired`).
                info.retired = info.role == Role::Worker
                    && !info.archived
                    && matches!(info.status, Status::Done | Status::Blocked | Status::Failed)
                    && info.report.as_ref().is_some_and(|r| r.at >= info.prompt_at);
                info.status = Status::Exited;
                info.busy = false;
                if start.contains(&info.id) {
                    ids.push(info.id);
                }
                // Counted on from the last one: the window tells a new launch by its number.
                let generation = info.launch;
                reg.threads.insert(info.id, Entry { info, token: new_token(), proc: None, last: None, generation });
            }
        }
        // The window shows the list as it is back, and the list is saved again: with no thread to
        // start, nothing else would tell either.
        self.changed();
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

    /// Streams a thread's conversation to a viewer (the end of what it has so far first). A thread
    /// that hasn't run since the app started shows its transcript.
    pub fn attach(&self, id: u32, viewer: &str, sink: EventSinkUi) -> anyhow::Result<()> {
        match self.view_of(id) {
            Some(p) => p.attach(viewer, sink),
            None => chat::ChatLog::with_images(self.history(id)?, Some(self.images_dir())).attach(viewer, sink),
        }
        Ok(())
    }

    /// Stops streaming a thread to a viewer.
    pub fn detach(&self, id: u32, viewer: &str) {
        if let Some(p) = self.view_of(id) {
            p.detach(viewer);
        }
    }

    /// The events before the ones a viewer was given.
    pub fn earlier(&self, id: u32, before: usize, count: usize) -> anyhow::Result<(usize, Vec<serde_json::Value>)> {
        match self.view_of(id) {
            Some(p) => Ok(p.earlier(before, count)),
            None => Ok(chat::ChatLog::with_images(self.history(id)?, Some(self.images_dir())).earlier(before, count)),
        }
    }

    /// The person's answer to what a thread asked, from any device: the first one counts.
    pub fn answer(&self, id: u32, ask: &str, said: serde_json::Value) -> anyhow::Result<()> {
        let p = self.proc_of(id).ok_or_else(|| anyhow::anyhow!("this session has ended, and its question with it"))?;
        p.answer(ask, said)?;
        self.update(id, |i| {
            if i.status == Status::Attention {
                i.status = Status::Running;
            }
            i.doing = None;
            i.activity_at = now_ms();
        });
        Ok(())
    }

    /// Everything that goes to the model besides the person's words, as far as it can be known:
    /// Workstation's own part word for word, what the session loaded, and Claude Code's own count
    /// of what fills the context.
    pub fn what_is_sent(&self, id: u32) -> anyhow::Result<serde_json::Value> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        let p = self.view_of(id);
        let loaded = p.as_ref().and_then(|p| p.loaded()).unwrap_or_default();
        let context = self.proc_of(id).and_then(|p| p.query(serde_json::json!({ "subtype": "get_context_usage" })).ok());
        let names = |k: &str| loaded[k].clone();
        Ok(serde_json::json!({
            "provider": info.provider,
            "added": self.system_prompt(&info),
            "folder": info.cwd,
            "tools": names("tools"),
            "skills": names("skills"),
            "servers": names("mcp_servers"),
            "agents": names("agents"),
            "style": names("output_style"),
            "version": names("claude_code_version"),
            "context": context,
        }))
    }

    /// The first thing the person wrote in a thread.
    pub(crate) fn first_words(&self, id: u32) -> Option<String> {
        self.history(id).ok()?.iter().filter(|v| v["type"] == "user").find_map(|v| {
            let c = &v["message"]["content"];
            c.as_str().map(String::from).or_else(|| c.as_array()?.iter().find_map(|b| b["text"].as_str().map(String::from)))
        })
    }

    /// The last thing a thread wrote.
    pub fn last_words(&self, id: u32) -> Option<String> {
        self.view_of(id).and_then(|p| p.last_text()).or_else(|| chat::ChatLog::new(self.history(id).ok()?).last_text())
    }

    /// The last lines of the conversation as text.
    pub fn screen(&self, id: u32, lines: usize) -> anyhow::Result<String> {
        match self.view_of(id) {
            Some(p) => Ok(p.text(lines)),
            None => Ok(chat::ChatLog::new(self.history(id)?).text(lines)),
        }
    }

    fn history(&self, id: u32) -> anyhow::Result<Vec<serde_json::Value>> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        Ok(self.history_of(&info))
    }

    /// The earlier messages of a thread, from where each of its sessions was written.
    fn history_of(&self, info: &ThreadInfo) -> Vec<serde_json::Value> {
        let settings = self.settings();
        let mut out = self.earlier_history(info, &settings);
        if let (false, Some(last)) = (out.is_empty(), info.earlier.last()) {
            out.push(goes_on(last.provider, info.provider));
        }
        out.extend(self.session_history(info.provider, &info.account, &info.session_id, &settings));
        out
    }

    fn earlier_history(&self, info: &ThreadInfo, settings: &Settings) -> Vec<serde_json::Value> {
        let mut out = vec![];
        for (n, e) in info.earlier.iter().enumerate() {
            if n > 0 {
                out.push(goes_on(info.earlier[n - 1].provider, e.provider));
            }
            out.extend(self.session_history(e.provider, &e.account, &e.session_id, settings));
        }
        out
    }

    fn session_history(&self, provider: Provider, account: &str, session: &str, settings: &Settings) -> Vec<serde_json::Value> {
        if !provider.is_claude() {
            return turns::history(&self.record_of(session));
        }
        let config = settings.account(account).map(|a| a.config_path());
        config.and_then(|c| accounts::find_transcript(&c, session)).map(|t| chat::history_from_transcript(&t)).unwrap_or_default()
    }

    /// Switches a thread's model and effort; a running session switches at once (from its next
    /// request), an ended one starts with them when resumed.
    pub fn set_config(&self, id: u32, config: &Config) -> anyhow::Result<()> {
        config.check()?;
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        if let Some(to) = config.model.as_deref().and_then(Provider::of_model).filter(|p| *p != info.provider) {
            return self.switch_provider(id, to, config);
        }
        let model = config.model.clone().filter(|m| info.model.as_ref() != Some(m));
        let wanted = config.effort.clone().or(info.effort.clone());
        let fits = self.fitting(info.provider, model.as_deref().or(info.model.as_deref()), wanted);
        let effort = fits.filter(|e| info.effort.as_ref() != Some(e));
        let access = config.access.filter(|a| *a != info.access);
        if model.is_none() && effort.is_none() && access.is_none() {
            return Ok(());
        }
        if let Some(p) = self.proc_of(id) {
            if let Some(m) = &model {
                p.control(serde_json::json!({ "subtype": "set_model", "model": route_model(m) }))?;
            }
            if let Some(e) = &effort {
                p.control(serde_json::json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": e } }))?;
            }
            if let Some(a) = access {
                p.control(if info.provider.is_claude() {
                    serde_json::json!({ "subtype": "set_permission_mode", "mode": if a == Access::Read { "plan" } else { "bypassPermissions" } })
                } else {
                    serde_json::json!({ "subtype": "set_access", "access": a })
                })?;
            }
        }
        self.update(id, |i| {
            if model.is_some() {
                i.model = model;
                // Another model, another window: known again after its first turn.
                if let Some(u) = i.usage.as_mut() {
                    u.window = None;
                }
            }
            if effort.is_some() {
                i.effort = effort;
            }
            i.access = access.unwrap_or(i.access);
        });
        Ok(())
    }

    /// The model and effort new threads start with.
    pub fn set_defaults(&self, config: &Config) -> anyhow::Result<()> {
        config.check()?;
        let mut s = self.settings();
        if config.model.is_some() {
            s.default_model = config.model.clone();
        }
        if config.effort.is_some() {
            s.default_effort = config.effort.clone();
        }
        self.save_settings(s)
    }

    /// Where pasted, read and shown pictures are kept.
    pub fn images_dir(&self) -> PathBuf {
        self.data_dir.join("images")
    }

    /// A thread shows the person pictures (the `show_images` tool): see `images::show`.
    pub fn show_images(&self, id: u32, args: &serde_json::Value) -> anyhow::Result<String> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        crate::images::show(&self.images_dir(), Path::new(&info.cwd), args)
    }

    /// Sends a message: a new turn, or queued after the current one.
    pub fn send(&self, id: u32, message: &str) -> anyhow::Result<()> {
        self.send_with(id, message, &[])
    }

    /// A message with pasted pictures: the agent gets each one and the path of its file.
    pub fn send_with(&self, id: u32, message: &str, pictures: &[crate::images::Pasted]) -> anyhow::Result<()> {
        // A message is all it takes: an ended chat, an archived one too, goes on with it.
        if self.proc_of(id).is_none() && self.get(id).is_some() {
            if message.trim().is_empty() && pictures.is_empty() {
                anyhow::bail!("the message is empty");
            }
            self.launch(id, Launch::Continue)?;
        }
        let p = self.proc_of(id).ok_or_else(|| anyhow::anyhow!("thread {id} is not running"))?;
        let clean = message.replace("\r\n", "\n");
        if pictures.is_empty() {
            if clean.trim().is_empty() {
                anyhow::bail!("the message is empty");
            }
            p.send(&clean)?;
        } else {
            p.send_blocks(crate::images::message_blocks(&self.images_dir(), &clean, pictures)?)?;
        }
        self.update(id, |i| {
            let now = now_ms();
            i.prompt_at = now;
            i.activity_at = now;
            i.busy = true;
            i.busy_before_limit = false;
            if i.title == "New chat" && !i.role.seat() && !clean.trim().is_empty() {
                i.title = short_title(&clean);
            }
            if i.status != Status::Starting {
                i.status = Status::Running;
            }
        });
        Ok(())
    }

    /// The same, for the front door: switches model and effort first when it names them.
    pub async fn send_message(&self, id: u32, message: &str, config: &Config) -> anyhow::Result<()> {
        self.set_config(id, config)?;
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
                    i.activity_at = now_ms();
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
                self.retire_if_finished(id);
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
            i.activity_at = report.at;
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

    /// A limited thread whose reset time has passed is limited no more: idle when its process
    /// still runs, ended when not. Run before the front door answers and every minute.
    pub fn expire_limits(&self, now: u64) {
        let expired: Vec<(u32, bool)> = {
            let reg = self.reg.lock().unwrap();
            reg.threads
                .values()
                .filter(|e| e.info.status == Status::Limited && limit_of(&e.info).passed(now))
                .map(|e| (e.info.id, e.proc.is_some()))
                .collect()
        };
        for (id, alive) in expired {
            self.update(id, |i| {
                if i.status == Status::Limited {
                    i.status = if alive { Status::Idle } else { Status::Exited };
                }
            });
        }
    }

    /// Every thread's state, as the front door hands it out.
    pub fn statuses(&self) -> Vec<serde_json::Value> {
        let now = now_ms();
        self.expire_limits(now);
        let (list, alive): (Vec<_>, Vec<_>) = self.reg.lock().unwrap().threads.values().map(|e| (e.info.clone(), e.proc.is_some())).unzip();
        self.dressed(list).iter().zip(alive).map(|(i, a)| status_json(i, a, now)).collect()
    }

    /// One thread's state, as the front door hands it out.
    pub fn status(&self, id: u32) -> anyhow::Result<serde_json::Value> {
        let now = now_ms();
        self.expire_limits(now);
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        Ok(status_json(&info, self.proc_of(id).is_some(), now))
    }

    /// The thread's last report and the last thing it said, from its transcript.
    pub fn result(&self, id: u32) -> anyhow::Result<serde_json::Value> {
        let info = self.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}"))?;
        // The transcript holds the whole of a long reply; the kept events are cut.
        let config = self.settings().account(&info.account).map(|a| a.config_path());
        let last = config
            .and_then(|c| accounts::find_transcript(&c, &info.session_id))
            .and_then(|t| accounts::last_assistant_text(&t))
            .or_else(|| self.last_words(id))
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

    /// Picks the best available account for a new worker (`account: "auto"`): prefers non-limited
    /// accounts, then lowest combined utilization and active-worker load.
    pub fn pick_account(&self) -> anyhow::Result<String> {
        let view = self.usage_view();
        if view.accounts.is_empty() {
            anyhow::bail!("no accounts configured");
        }
        let now = now_ms();
        self.expire_limits(now);
        let threads = self.statuses();
        let best = view
            .accounts
            .iter()
            .enumerate()
            .min_by(|(ia, a), (ib, b)| {
                let score = |acc: &usage::AccountView| -> (u8, i64) {
                    let thread_limited = threads
                        .iter()
                        .any(|t| t["account"].as_str() == Some(acc.id.as_str()) && t["state"].as_str() == Some("limited"));
                    let five = acc.limits.as_ref().and_then(|l| l.five_hour.as_ref()).map_or(0.0, |w| w.utilization);
                    let seven = acc.limits.as_ref().and_then(|l| l.seven_day.as_ref()).map_or(0.0, |w| w.utilization);
                    let limited = thread_limited || five >= 0.99 || seven >= 0.99;
                    let active = threads
                        .iter()
                        .filter(|t| {
                            t["account"].as_str() == Some(acc.id.as_str())
                                && matches!(t["state"].as_str(), Some("working") | Some("waiting"))
                        })
                        .count();
                    let load = (five.max(seven) * 1000.0) as i64 + (active as i64) * 150;
                    (u8::from(limited), load)
                };
                score(a).cmp(&score(b)).then_with(|| ia.cmp(ib))
            })
            .map(|(_, a)| a.id.clone())
            .ok_or_else(|| anyhow::anyhow!("no accounts configured"))?;
        Ok(best)
    }

    /// Account usage, limits, active thread counts, and recommended account for the front door.
    pub fn account_usage_json(&self) -> serde_json::Value {
        let now = now_ms();
        self.expire_limits(now);
        let view = self.usage_view();
        let threads = self.statuses();
        let recommended = self.pick_account().ok();
        let accounts: Vec<serde_json::Value> = view
            .accounts
            .iter()
            .map(|a| {
                let active = threads
                    .iter()
                    .filter(|t| {
                        t["account"].as_str() == Some(a.id.as_str())
                            && matches!(t["state"].as_str(), Some("working") | Some("waiting"))
                    })
                    .count();
                let thread_limited = threads
                    .iter()
                    .any(|t| t["account"].as_str() == Some(a.id.as_str()) && t["state"].as_str() == Some("limited"));
                let five = a.limits.as_ref().and_then(|l| l.five_hour.as_ref());
                let seven = a.limits.as_ref().and_then(|l| l.seven_day.as_ref());
                let limited = thread_limited
                    || five.is_some_and(|w| w.utilization >= 0.99)
                    || seven.is_some_and(|w| w.utilization >= 0.99);
                serde_json::json!({
                    "id": a.id,
                    "label": a.label,
                    "limited": limited,
                    "activeThreads": active,
                    "fiveHour": five.map(|w| serde_json::json!({
                        "utilization": w.utilization,
                        "percent": (w.utilization * 100.0).round() as u32,
                        "resetsAt": iso(w.resets_at),
                    })),
                    "sevenDay": seven.map(|w| serde_json::json!({
                        "utilization": w.utilization,
                        "percent": (w.utilization * 100.0).round() as u32,
                        "resetsAt": iso(w.resets_at),
                    })),
                    "limitsSeenAt": a.limits.as_ref().map(|l| iso(l.seen_at)),
                    "session": a.session,
                    "month": a.month,
                })
            })
            .collect();
        serde_json::json!({
            "now": iso(now),
            "recommended": recommended,
            "refreshing": view.refreshing,
            "scanning": view.scanning,
            "accounts": accounts,
        })
    }
}

fn new_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

/// A title from a first message: its first sentence, cut at a word.
fn short_title(task: &str) -> String {
    let line = task.lines().map(|l| l.trim().trim_start_matches(['#', '-', '*', '>', ' '])).find(|l| !l.is_empty()).unwrap_or("New chat");
    let end = line.char_indices().find(|(i, c)| matches!(c, '.' | '?' | '!') && line[i + c.len_utf8()..].starts_with(' ')).map_or(line.len(), |(i, _)| i);
    let line = &line[..end];
    if line.chars().count() <= 48 {
        return line.to_string();
    }
    let cut: String = line.chars().take(48).collect();
    format!("{}…", cut.rsplit_once(' ').filter(|(a, _)| a.chars().count() > 20).map_or(cut.as_str(), |(a, _)| a))
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

// ---------------------------------------------------------------------------------------------


/// Pin the menu aliases on launch and live changes. Preserve explicit model IDs.
pub fn route_model(m: &str) -> String {
    match m.to_ascii_lowercase().as_str() {
        "opus" => "claude-opus-5-6".into(),
        "sonnet" => "claude-sonnet-5-6".into(),
        _ => m.to_string(),
    }
}

#[cfg(test)]
pub mod testing {
    //! A fake process for tests: records what was sent and what it was launched with.
    use super::*;
    use crate::chat::EventSink;

    #[derive(Default)]
    pub struct FakeProc {
        pub sent: Mutex<Vec<String>>,
        pub interrupted: Mutex<u32>,
        pub controls: Mutex<Vec<serde_json::Value>>,
        /// Messages of several blocks (with pictures).
        pub blocks: Mutex<Vec<Vec<serde_json::Value>>>,
        pub answers: Mutex<Vec<(String, serde_json::Value)>>,
        /// The last thing it wrote.
        pub said: Mutex<Option<String>>,
        pub killed: Mutex<bool>,
        pub screen: Mutex<String>,
        /// Shared, so an event is delivered without holding the lock: the core may answer an
        /// event by killing the process (a finished worker at the end of its turn), which emits
        /// `Exited` through the same sink.
        pub events: Mutex<Option<Arc<dyn Fn(ProcEvent) + Send + Sync>>>,
    }

    impl FakeProc {
        pub fn emit(&self, e: ProcEvent) {
            let sink = self.events.lock().unwrap().clone().unwrap();
            sink(e);
        }
    }

    impl Proc for FakeProc {
        fn send(&self, text: &str) -> anyhow::Result<()> {
            self.sent.lock().unwrap().push(text.to_string());
            Ok(())
        }
        fn send_blocks(&self, blocks: Vec<serde_json::Value>) -> anyhow::Result<()> {
            self.blocks.lock().unwrap().push(blocks);
            Ok(())
        }
        fn control(&self, request: serde_json::Value) -> anyhow::Result<()> {
            if request["subtype"] == "interrupt" {
                *self.interrupted.lock().unwrap() += 1;
            }
            self.controls.lock().unwrap().push(request);
            Ok(())
        }
        fn last_text(&self) -> Option<String> {
            self.said.lock().unwrap().clone()
        }
        fn detach(&self, _: &str) {}
        fn earlier(&self, _: usize, _: usize) -> (usize, Vec<serde_json::Value>) {
            (0, vec![])
        }
        fn answer(&self, ask: &str, said: serde_json::Value) -> anyhow::Result<()> {
            self.answers.lock().unwrap().push((ask.into(), said));
            Ok(())
        }
        fn kill(&self) {
            *self.killed.lock().unwrap() = true;
            let sink = self.events.lock().unwrap().clone();
            if let Some(ev) = sink {
                ev(ProcEvent::Exited(Some(1)));
            }
        }
        fn text(&self, _: usize) -> String {
            self.screen.lock().unwrap().clone()
        }
        fn attach(&self, _: &str, _: EventSinkUi) {}
    }

    #[derive(Default)]
    pub struct FakeSpawner {
        pub launched: Mutex<Vec<(LaunchSpec, Arc<FakeProc>)>>,
    }

    impl Spawner for Arc<FakeSpawner> {
        fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
            let p = Arc::new(FakeProc::default());
            *p.events.lock().unwrap() = Some(Arc::from(events));
            self.launched.lock().unwrap().push((spec.clone(), p.clone()));
            Ok(p)
        }
    }

    /// Plans by folder name: a folder whose last part is listed has those item ids.
    #[derive(Default)]
    pub struct FakePlans(pub Vec<(String, Vec<&'static str>)>);

    impl crate::items::PlanReader for FakePlans {
        fn items(&self, folder: &str) -> anyhow::Result<Vec<crate::items::Item>> {
            let name = folder.rsplit(['/', '\\']).find(|p| !p.is_empty()).unwrap_or("");
            Ok(self.0.iter().filter(|(n, _)| n == name).flat_map(|(_, ids)| ids.iter().map(|i| crate::items::Item { id: i.to_string(), name: format!("Item {i}"), status: " ".into(), ..Default::default() })).collect())
        }
    }

    pub fn core() -> (Arc<Core>, Arc<FakeSpawner>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(dir.path().to_path_buf(), Box::new(spawner.clone()));
        let mut s = core.settings();
        s.claude_path = "claude-test.exe".into();
        s.project_dir = Some(dir.path().to_string_lossy().into_owned());
        // Never this PC's real ones.
        s.codex_path = Some("codex-test.exe".into());
        s.agy_path = Some("agy-test.exe".into());
        // Accounts in the temp folder, so nothing touches the real config folders.
        s.accounts[0].config_dir = Some(dir.path().join("cfg-main").to_string_lossy().into_owned());
        s.accounts[1].config_dir = Some(dir.path().join("cfg-sub").to_string_lossy().into_owned());
        core.save_settings(s).unwrap();
        core.set_port(4321);
        core.set_plans(Arc::new(FakePlans::default()));
        (core, spawner, dir)
    }

    impl FakeSpawner {
        /// The process a thread was last given.
        pub fn of(&self, id: u32) -> Arc<FakeProc> {
            self.launched.lock().unwrap().iter().rev().find(|(s, _)| s.thread == id).unwrap().1.clone()
        }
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
    fn model_and_effort_come_from_the_request_or_the_defaults_and_switch_live() {
        let (core, spawner, _d) = core();
        core.set_defaults(&Config { model: Some("sonnet".into()), effort: Some("medium".into()), ..Default::default() }).unwrap();
        let a = worker(&core, "main", "task");
        let (spec, proc) = spawner.last();
        let at = |k: &str| spec.args.iter().position(|x| x == k).map(|i| spec.args[i + 1].clone());
        assert_eq!(at("--model").as_deref(), Some("claude-sonnet-5-6"));
        assert_eq!(route_model("Opus"), "claude-opus-5-6");
        assert_eq!(route_model("claude-sonnet-5-5"), "claude-sonnet-5-5");
        assert_eq!(at("--effort").as_deref(), Some("medium"));

        let req = SpawnReq { account: "sub".into(), task: Some("big".into()), config: Config { model: Some("opus".into()), effort: None, ..Default::default() }, ..Default::default() };
        let b = core.spawn(req).unwrap();
        let i = core.get(b).unwrap();
        assert_eq!((i.model.as_deref(), i.effort.as_deref()), (Some("opus"), Some("medium")));

        core.set_config(a, &Config { model: Some("opus".into()), effort: Some("high".into()), ..Default::default() }).unwrap();
        let c = proc.controls.lock().unwrap().clone();
        assert_eq!(c[0], serde_json::json!({ "subtype": "set_model", "model": "claude-opus-5-6" }));
        assert_eq!(c[1], serde_json::json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": "high" } }));
        let i = core.get(a).unwrap();
        assert_eq!((i.model.as_deref(), i.effort.as_deref()), (Some("opus"), Some("high")));
        // The same again sends nothing; a wrong effort is refused.
        core.set_config(a, &Config { model: Some("opus".into()), effort: None, ..Default::default() }).unwrap();
        assert_eq!(proc.controls.lock().unwrap().len(), 2);
        assert!(core.set_config(a, &Config { model: None, effort: Some("huge".into()), ..Default::default() }).is_err());
        assert!(core.spawn(SpawnReq { account: "main".into(), config: Config { model: Some("two words".into()), effort: None, ..Default::default() }, ..Default::default() }).is_err());
    }

    #[test]
    fn usage_is_kept_and_told_to_the_window_when_it_moves() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, proc) = spawner.last();
        proc.emit(ProcEvent::Usage { context: Some(30_000), window: None, cost: None });
        proc.emit(ProcEvent::Usage { context: Some(30_500), window: None, cost: None });
        assert_eq!(core.get(id).unwrap().usage.unwrap().context, 30_500, "kept even when not told");
        proc.emit(ProcEvent::Usage { context: None, window: Some(400_000), cost: Some(0.2) });
        let u = core.get(id).unwrap().usage.unwrap();
        assert_eq!((u.context, u.window, u.cost), (30_500, Some(400_000), 0.2));
        assert!(core.usage_view().days.is_empty(), "Claude's tokens are read from its transcripts, not counted here too");
        let day = |core: &Core| core.usage_view().days.iter().map(|d| d.tokens).sum::<u64>();
        core.reg.lock().unwrap().threads.get_mut(&id).unwrap().info.provider = Provider::Gemini;
        proc.emit(ProcEvent::Usage { context: Some(1_200), window: None, cost: None });
        proc.emit(ProcEvent::Usage { context: Some(300), window: None, cost: None });
        assert_eq!(day(&core), 1_500, "Gemini's turns are counted as they end");
    }

    #[test]
    fn manual_threads_get_hooks_and_the_front_door_without_instructions_and_start_ready() {
        let (core, spawner, _d) = core();
        let id = core.spawn(SpawnReq { role: Some(Role::Manual), account: "sub".into(), ..Default::default() }).unwrap();
        let (spec, proc) = spawner.last();
        assert!(spec.args.contains(&"--settings".to_string()));
        assert!(spec.args.contains(&"--mcp-config".to_string()), "for show_images");
        assert!(!spec.args.contains(&"--append-system-prompt-file".to_string()));
        assert!(proc.sent.lock().unwrap().is_empty());
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Idle);
        assert!(!i.busy);
    }

    #[test]
    fn a_message_with_a_pasted_picture_sends_it_and_starts_a_turn() {
        let (core, spawner, _d) = core();
        let id = core.spawn(SpawnReq { role: Some(Role::Manual), account: "main".into(), ..Default::default() }).unwrap();
        let (spec, proc) = spawner.last();
        assert_eq!(spec.images, Some(core.images_dir()));
        let picture = crate::images::Pasted { media_type: "image/png".into(), data: "aGk=".into() };
        core.send_with(id, "", &[picture]).unwrap();
        let blocks = proc.blocks.lock().unwrap()[0].clone();
        assert_eq!(blocks[0]["type"], "image");
        assert!(blocks[1]["text"].as_str().unwrap().starts_with(crate::images::PASTED));
        assert!(core.get(id).unwrap().busy);
        assert!(core.send_with(id, " ", &[]).is_err());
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

    // A worker that reported and ended its turn has nothing left to do: its process ends, so the
    // front door no longer says `running: true` for a done thread (#166–#177 were), and the next
    // message resumes it on the same conversation.
    #[test]
    fn a_finished_worker_is_retired_when_its_turn_ends() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, proc) = spawner.last();
        *proc.screen.lock().unwrap() = "the conversation".into();
        proc.emit(ProcEvent::Working);
        core.report(id, "done", "added foo()", None).unwrap();
        // Reported mid-turn: it may still be writing its last message.
        assert!(!*proc.killed.lock().unwrap());
        assert_eq!(core.status(id).unwrap()["running"], true);
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert!(*proc.killed.lock().unwrap(), "the finished worker's process ends");
        let s = core.status(id).unwrap();
        assert_eq!(s["running"], false);
        assert_eq!(s["state"], "done");
        assert_eq!(s["status"], "done", "the report's status is kept, not 'exited'");
        assert_eq!(s["resumable"], true);
        let i = core.get(id).unwrap();
        assert!(i.retired && !i.busy);
        assert_eq!(i.report.unwrap().summary, "added foo()");
        // What it said can still be read.
        assert!(core.screen(id, 10).unwrap().contains("the conversation"));
    }

    #[test]
    fn the_stop_hook_retires_a_finished_worker_too() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, proc) = spawner.last();
        let tok = core.token_of(id).unwrap();
        core.on_hook(&tok, HookEvent::PromptSubmitted);
        core.report(id, "blocked", "which db?", None).unwrap();
        core.on_hook(&tok, HookEvent::Stopped);
        assert!(*proc.killed.lock().unwrap());
        assert_eq!(core.get(id).unwrap().status, Status::Blocked);
        assert_eq!(core.status(id).unwrap()["running"], false);
        // A second end-of-turn signal for the same turn changes nothing.
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert_eq!(core.get(id).unwrap().status, Status::Blocked);
    }

    #[test]
    fn a_message_to_a_retired_worker_resumes_it() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, first) = spawner.last();
        core.report(id, "done", "x", None).unwrap();
        first.emit(ProcEvent::TurnEnded { error: false });
        assert_eq!(spawner.launched.lock().unwrap().len(), 1);
        let sid = core.get(id).unwrap().session_id;
        let proj = _d.path().join("cfg-main").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(format!("{sid}.jsonl")), "{}").unwrap();
        core.send(id, "one more thing").unwrap();
        assert_eq!(spawner.launched.lock().unwrap().len(), 2, "relaunched on its conversation");
        assert!(spawner.last().0.args.windows(2).any(|w| w[0] == "--resume" && w[1] == sid));
        let (spec, again) = spawner.last();
        assert!(spec.args.iter().any(|a| a == &core.get(id).unwrap().session_id));
        assert_eq!(*again.sent.lock().unwrap(), ["one more thing"]);
        let i = core.get(id).unwrap();
        assert!(!i.retired && i.busy);
        assert_eq!(i.status, Status::Running);
        let s = core.status(id).unwrap();
        assert_eq!((s["running"].clone(), s["state"].clone()), (serde_json::json!(true), serde_json::json!("working")));
        // The old process's late exit is ignored.
        first.emit(ProcEvent::Exited(Some(0)));
        assert_eq!(core.status(id).unwrap()["running"], true);
        // The follow-up turn ends with no new report: it stays open, idle, for the next message.
        again.emit(ProcEvent::TurnEnded { error: false });
        assert!(!*again.killed.lock().unwrap());
        assert_eq!(core.status(id).unwrap()["state"], "idle");
    }

    #[test]
    fn a_chat_opened_by_hand_stays_open_and_a_message_is_all_a_stopped_one_needs() {
        let (core, spawner, _d) = core();
        let m = core.spawn(SpawnReq { role: Some(Role::Manual), account: "main".into(), task: Some("hi".into()), ..Default::default() }).unwrap();
        let (_, proc) = spawner.last();
        core.update(m, |i| i.report = Some(Report { status: "done".into(), summary: "x".into(), details: None, at: now_ms() + 1 }));
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert!(!*proc.killed.lock().unwrap(), "a person's chat stays open");
        // Stopped by hand: the next message starts it again on its conversation, archived or not.
        let w = worker(&core, "main", "task");
        core.stop(w);
        assert_eq!(core.get(w).unwrap().status, Status::Exited);
        core.send(w, "go on").unwrap();
        assert_eq!(*spawner.of(w).sent.lock().unwrap(), ["go on"], "never its first task again");
        core.set_archived(w, true);
        assert!(core.send(w, "  ").is_err(), "nothing starts for an empty message");
        core.send(w, "once more").unwrap();
        assert!(!core.get(w).unwrap().archived);
    }

    #[test]
    fn process_events_exit_and_limit() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "sub", "task");
        let (_, proc) = spawner.last();
        let ev = proc.events.lock().unwrap();
        ev.as_ref().unwrap()(ProcEvent::Limited { resets_at: None });
        assert_eq!(core.get(id).unwrap().status, Status::Limited);
        ev.as_ref().unwrap()(ProcEvent::Exited(Some(0)));
        assert_eq!(core.get(id).unwrap().status, Status::Exited);
        // What it said can still be read.
        *proc.screen.lock().unwrap() = "last words".into();
        assert_eq!(core.screen(id, 10).unwrap(), "last words");
    }

    #[test]
    fn rate_limit_windows_go_to_the_threads_account() {
        let (core, spawner, _d) = core();
        worker(&core, "sub", "task");
        let (_, proc) = spawner.last();
        let now = now_ms();
        let w = |u| Some(usage::Window { utilization: u, resets_at: now + 3_600_000 });
        proc.emit(ProcEvent::Windows(usage::Limits { five_hour: w(0.4), seven_day: w(0.1), seen_at: now }));
        let v = core.usage_view();
        let sub = v.accounts.iter().find(|a| a.id == "sub").unwrap();
        assert_eq!(sub.limits.as_ref().unwrap().five_hour.as_ref().unwrap().utilization, 0.4);
        assert!(v.accounts.iter().find(|a| a.id == "main").unwrap().limits.is_none());
    }

    #[test]
    fn a_limit_is_current_until_its_reset_then_stale() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "sub", "task");
        let (_, proc) = spawner.last();
        let now = now_ms();
        let in_an_hour = now + 3_600_000;
        // The rate-limit event names the reset; the message and the turn's end that follow
        // (with a time read from text, or none) don't replace it.
        proc.emit(ProcEvent::Limited { resets_at: Some(in_an_hour) });
        proc.emit(ProcEvent::Limited { resets_at: Some(in_an_hour + 60_000) });
        proc.emit(ProcEvent::Limited { resets_at: None });
        let i = core.get(id).unwrap();
        assert_eq!(i.limit.as_ref().unwrap().resets_at, Some(in_an_hour));
        assert_eq!(state_of(&i, true, now), State::Limited);
        let st = core.status(id).unwrap();
        assert_eq!(st["state"], "limited");
        assert_eq!(st["limit"]["passed"], false);
        assert_eq!(st["limit"]["resetKnown"], true);
        assert_eq!(st["limit"]["resetsAt"], iso(in_an_hour));
        let t = iso(in_an_hour);
        assert!(t.len() == 25 && matches!(&t[19..20], "+" | "-"), "with its offset: {t}");

        // Once the reset has passed it is not limited any more, at read time and in the list.
        assert_eq!(state_of(&i, true, in_an_hour + 1), State::Idle);
        assert_eq!(state_of(&i, false, in_an_hour + 1), State::Ended);
        core.expire_limits(in_an_hour + 1);
        let i = core.get(id).unwrap();
        assert_eq!(i.status, Status::Idle, "running, so idle");
        assert!(i.limit.is_some(), "kept, now stale");
        let j = status_json(&i, true, in_an_hour + 1);
        assert_eq!((j["state"].as_str(), j["limit"]["passed"].as_bool()), (Some("idle"), Some(true)));

        // A limit that named no reset counts five hours from when it was seen.
        proc.emit(ProcEvent::Limited { resets_at: None });
        let i = core.get(id).unwrap();
        let seen = i.limit.as_ref().unwrap().seen_at;
        assert_eq!(state_of(&i, true, seen + LIMIT_GUESS_MS - 1), State::Limited);
        assert_eq!(state_of(&i, true, seen + LIMIT_GUESS_MS), State::Idle);
        assert_eq!(status_json(&i, true, seen)["limit"]["resetKnown"], false);

        // Working again ends it.
        proc.emit(ProcEvent::Working);
        let i = core.get(id).unwrap();
        assert_eq!((i.status, i.limit.is_none()), (Status::Running, true));

        // A limit with the process gone and the reset past: ended, not limited.
        proc.emit(ProcEvent::Limited { resets_at: Some(now) });
        core.stop(id);
        core.expire_limits(now + 1);
        assert_eq!(core.status(id).unwrap()["state"], "ended");
    }

    #[test]
    fn done_idle_and_ended_are_told_apart() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "sub", "task");
        let (_, proc) = spawner.last();
        let state = |c: &Core| c.status(id).unwrap()["state"].as_str().unwrap().to_string();
        assert_eq!(state(&core), "working", "started with a task");
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert_eq!(state(&core), "idle", "turn over, nothing reported");
        let tok = core.token_of(id).unwrap();
        core.on_hook(&tok, HookEvent::NeedsYou);
        assert_eq!(state(&core), "waiting");
        core.on_hook(&tok, HookEvent::Stopped);
        std::thread::sleep(Duration::from_millis(2));
        core.report(id, "blocked", "which name?", None).unwrap();
        assert_eq!(state(&core), "done");
        assert_eq!(core.status(id).unwrap()["report"]["status"], "blocked");
        // Ended after reporting: still done, its work is reported.
        core.stop(id);
        assert_eq!(core.get(id).unwrap().status, Status::Exited);
        assert_eq!(state(&core), "done");
        // Given more work after the report: no longer done.
        core.resume(id).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        core.send(id, "now rename it").unwrap();
        assert_eq!(state(&core), "working");
        let (_, proc) = spawner.last();
        proc.emit(ProcEvent::TurnEnded { error: false });
        assert_eq!(state(&core), "idle");
        core.stop(id);
        assert_eq!(state(&core), "ended", "not running, and the report is older than its last message");

        let other = worker(&core, "sub", "t");
        let j = core.status(other).unwrap();
        assert_eq!(j["running"], true);
        assert!(j["limit"].is_null() && j["report"].is_null());
        assert_eq!(worktree_of(r"C:\x\Tandem\.worktrees\thread-status\src"), Some("thread-status".into()));
        assert_eq!(worktree_of("C:/x/Make Alive"), None);
    }

    #[tokio::test]
    async fn send_message_sends_one_user_message() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        core.on_hook(&core.token_of(id).unwrap(), HookEvent::Stopped);
        core.send_message(id, "fix the test\r\nplease", &Config::default()).await.unwrap();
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
    fn saved_threads_brought_back_with_none_running_reach_the_window_and_stay_saved() {
        let (core, _s, d) = core();
        let id = worker(&core, "sub", "task");
        core.rename(id, "Parser").unwrap();
        drop(core);

        let core = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
        let seen = Arc::new(Mutex::new(Vec::<Vec<u32>>::new()));
        let s2 = seen.clone();
        core.set_listener(Box::new(move |l| s2.lock().unwrap().push(l.iter().map(|t| t.id).collect())));
        core.restore_saved(&[]).unwrap();
        assert!(seen.lock().unwrap().last().is_some_and(|l| l.contains(&id)), "the window is told the list is back");
        drop(core);
        let again = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
        assert!(again.saved().iter().any(|t| t.id == id), "and the list is saved again, not lost");
    }

    #[test]
    fn saved_threads_come_back_resumed() {
        let (core, _s, d) = core();
        let id = worker(&core, "sub", "task");
        core.rename(id, "Parser").unwrap();
        let list = core.list();
        drop(core);

        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(d.path().to_path_buf(), Box::new(spawner.clone()));
        assert_eq!(core.saved().len(), list.len());
        let other = worker_in_list(&list, id);
        core.restore_saved(&[id]).unwrap();
        let back = core.get(id).unwrap();
        assert_ne!(back.status, Status::Exited, "asked to run again");
        if let Some(o) = other {
            assert_eq!(core.get(o).unwrap().status, Status::Exited, "listed, not started");
        }
        assert_eq!(back.title, "Parser");
        assert_eq!(back.session_id, list.iter().find(|t| t.id == id).unwrap().session_id);
        // New threads number after the old ones.
        let n = worker(&core, "main", "next");
        assert_eq!(core.get(n).unwrap().number, back.number + 1);
        assert!(core.saved().is_empty());
    }

    // The stale ones from before the fix (#166–#177: done, process still up) are cleaned up at
    // the next start without killing anything live: back ended, as every restored thread, but a
    // finished worker is marked retired, so a message resumes it like any other finished one.
    #[test]
    fn finished_workers_saved_while_running_come_back_resumable() {
        let (core, _s, d) = core();
        let done = worker(&core, "sub", "task");
        core.report(done, "done", "x", None).unwrap();
        let open = worker(&core, "sub", "other task");
        drop(core);

        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(d.path().to_path_buf(), Box::new(spawner.clone()));
        core.restore_saved(&[]).unwrap();
        assert!(spawner.launched.lock().unwrap().is_empty(), "nothing relaunched (D18)");
        let s = core.status(done).unwrap();
        assert_eq!((s["status"].as_str(), s["state"].as_str(), s["running"].as_bool(), s["resumable"].as_bool()), (Some("exited"), Some("done"), Some(false), Some(true)));
        core.send(done, "follow-up").unwrap();
        assert_eq!(spawner.last().1.sent.lock().unwrap().as_slice(), ["follow-up"]);
        let before = core.get(open).unwrap().launch;
        core.send(open, "and you").unwrap();
        assert_ne!(core.get(open).unwrap().launch, before, "a launch of its own: the window opens the chat again");
        assert_eq!(spawner.of(open).sent.lock().unwrap().as_slice(), ["and you"], "an unfinished one too");
    }

    fn worker_in_list(list: &[ThreadInfo], not: u32) -> Option<u32> {
        list.iter().map(|t| t.id).find(|&i| i != not)
    }

    #[test]
    fn restored_threads_left_ended_still_show_their_transcript() {
        let (core, _s, d) = core();
        let a = worker(&core, "main", "first");
        let b = worker(&core, "main", "second");
        let sid = core.get(b).unwrap().session_id;
        let proj = d.path().join("cfg-main").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(format!("{sid}.jsonl")), r#"{"type":"user","message":{"role":"user","content":"hello"}}"#).unwrap();
        drop(core);
        let spawner = Arc::new(FakeSpawner::default());
        let core = Core::new(d.path().to_path_buf(), Box::new(spawner.clone()));
        core.restore_saved(&[a]).unwrap();
        assert_eq!(spawner.launched.lock().unwrap().len(), 1, "only the one asked for runs");
        assert_eq!(core.get(b).unwrap().status, Status::Exited);
        assert_eq!(core.screen(b, 10).unwrap(), "> hello");
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        core.attach(b, "a", Box::new(move |batch| g.lock().unwrap().extend(batch))).unwrap();
        assert_eq!(got.lock().unwrap().len(), 2, "where it starts, and the message");
    }

    #[test]
    fn claude_is_launched_with_every_channel_open() {
        let (core, spawner, d) = core();
        let id = core.open_chat(&NewChat { cwd: d.path().to_string_lossy().into(), account: Some("main".into()), text: "Hi".into(), ..Default::default() }).unwrap();
        let (spec, _) = spawner.last();
        let has = |a: &str| spec.args.iter().any(|x| x == a);
        assert!(has("--permission-prompt-tool") && has("--forward-subagent-text") && has("--dangerously-skip-permissions"));
        assert!(!has("--append-system-prompt-file"), "a plain chat is told nothing extra");
        let tools = |s: &LaunchSpec| s.args.iter().position(|a| a == "--tools").map(|i| s.args[i + 1].clone()).unwrap();
        assert_eq!(tools(&spec), "Bash,Read,Edit,Write,Grep,WebSearch,WebFetch,TaskStop,AskUserQuestion", "what the work needs, and no more");
        assert!(has("--strict-mcp-config") && !has(".mcp.json"), "no connector of the account");
        assert_eq!(core.what_is_sent(id).unwrap()["added"], "");
        // Planning only: the switch to working stays possible in the same session.
        core.set_config(id, &Config { access: Some(Access::Read), ..Default::default() }).unwrap();
        assert_eq!(spawner.of(id).controls.lock().unwrap().last().unwrap()["mode"], "plan");
        core.stop(id);
        core.resume(id).unwrap();
        let (spec, _) = spawner.last();
        assert!(spec.args.windows(2).any(|w| w == ["--permission-mode", "plan"]) && spec.args.contains(&"--allow-dangerously-skip-permissions".to_string()));
        assert!(tools(&spec).ends_with(",ExitPlanMode"));
        // The project's own servers come along, by their file.
        std::fs::write(d.path().join(".mcp.json"), r#"{"mcpServers":{"game":{"command":"python"}}}"#).unwrap();
        core.stop(id);
        core.resume(id).unwrap();
        let (spec, _) = spawner.last();
        let at = spec.args.iter().position(|a| a == "--mcp-config").unwrap();
        assert!(spec.args[at + 1].ends_with("mcp.json") && spec.args[at + 2] == d.path().join(".mcp.json").to_string_lossy() && spec.args[at + 3] == "--strict-mcp-config", "{:?}", spec.args);
        // An Orchestrator is told its place, and that alone.
        let o = core.open_chat(&NewChat { role: Some(Role::Orchestrator), cwd: d.path().to_string_lossy().into(), text: "Hi".into(), ..Default::default() }).unwrap();
        let said = core.what_is_sent(o).unwrap()["added"].as_str().unwrap().to_string();
        assert!(said.contains("start_threads") && !said.contains("{{") && !said.contains("\n\n\n"), "{said}");
        let name = d.path().file_name().unwrap().to_string_lossy().into_owned();
        assert!(said.starts_with(&format!("# You are the Orchestrator of {name}\n")) && said.contains("is only the app this chat is shown in"), "{said}");
        // The app's own project: nothing sets the two apart.
        let own = d.path().join(core.settings_file.app_name());
        std::fs::create_dir_all(&own).unwrap();
        let o2 = core.open_seat(Role::Orchestrator, &own.to_string_lossy()).unwrap();
        assert!(!core.what_is_sent(o2).unwrap()["added"].as_str().unwrap().contains("only the app"));
        assert_eq!(spawner.of(o).sent.lock().unwrap().as_slice(), ["Hi"], "the message goes as it was written");
    }

    #[test]
    fn each_seat_runs_on_its_own_choice_and_style_is_a_choice_too() {
        let (core, _s, d) = core();
        let dir = d.path().to_string_lossy().into_owned();
        core.remember_seat(Role::Evaluator, Provider::Codex, &Config { model: Some("gpt-6.3-astra".into()), effort: Some("max".into()), access: Some(Access::Read) }, None).unwrap();
        let e = core.get(core.open_seat(Role::Evaluator, &dir).unwrap()).unwrap();
        assert_eq!((e.provider, e.model.as_deref(), e.effort.as_deref(), e.access), (Provider::Codex, Some("gpt-6.3-astra"), Some("max"), Access::Read));
        let o = core.get(core.open_seat(Role::Orchestrator, &dir).unwrap()).unwrap();
        assert_eq!(o.provider, Provider::Claude, "the Evaluator's choice is its own");
        assert_eq!(core.choices()["seats"]["evaluator"]["provider"], "codex");
        assert_eq!(core.choices()["context"], 256_000);
        core.set_context(1_000_000).unwrap();
        assert_eq!((core.choices()["context"].as_u64(), core.settings().context_window), (Some(1_000_000), 1_000_000));
        core.set_context(400_000).unwrap();
        assert_eq!(core.choices()["context"], 480_000, "the size it is offered as now");
    }

    #[test]
    fn a_reset_empties_the_context_and_keeps_what_was_said_on_the_screen() {
        let (core, spawner, d) = core();
        let id = core.open_chat(&NewChat { cwd: d.path().to_string_lossy().into(), account: Some("sub".into()), text: "Remember 42".into(), ..Default::default() }).unwrap();
        let sid = core.get(id).unwrap().session_id;
        let proj = d.path().join("cfg-sub").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(format!("{sid}.jsonl")), concat!(r#"{"type":"user","message":{"role":"user","content":"Remember 42"}}"#, "\n")).unwrap();
        assert!(core.reset(id).is_err(), "not in the middle of a turn");
        spawner.of(id).emit(ProcEvent::TurnEnded { error: false });
        // Another size is taken at once by a chat that waits, on its own conversation.
        core.set_context(1_000_000).unwrap();
        let (spec, _) = spawner.last();
        assert!(spec.args.windows(2).any(|a| a[0] == "--resume" && a[1] == sid), "{:?}", spec.args);
        core.reset(id).unwrap();
        let t = core.get(id).unwrap();
        assert!(t.session_id != sid && t.usage.is_none() && t.earlier.len() == 1 && t.status == Status::Idle);
        let (spec, proc) = spawner.last();
        assert!(!spec.args.contains(&"--resume".to_string()) && proc.sent.lock().unwrap().is_empty(), "nothing goes along");
        let kept: Vec<_> = spec.history.iter().filter_map(|e| e["text"].as_str()).collect();
        assert_eq!(kept, ["Context reset"]);
        assert_eq!(spec.history.len(), 2);
        core.reset(id).unwrap();
        assert_eq!(core.get(id).unwrap().earlier.len(), 1, "nothing to empty the second time");
    }

    #[test]
    fn a_chat_goes_on_with_another_provider_and_carries_nothing_along() {
        let (core, spawner, d) = core();
        let id = core.open_chat(&NewChat { cwd: d.path().to_string_lossy().into(), account: Some("sub".into()), text: "Remember 42".into(), ..Default::default() }).unwrap();
        let sid = core.get(id).unwrap().session_id;
        let proj = d.path().join("cfg-sub").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(format!("{sid}.jsonl")), concat!(r#"{"type":"user","message":{"role":"user","content":"Remember 42"}}"#, "\n", r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"I will."}]}}"#, "\n")).unwrap();
        let to = Config { model: Some("gpt-6.2-sol".into()), effort: Some("max".into()), ..Default::default() };
        assert!(core.set_config(id, &to).is_err(), "not in the middle of a turn");
        spawner.of(id).emit(ProcEvent::TurnEnded { error: false });
        core.set_config(id, &to).unwrap();
        let t = core.get(id).unwrap();
        assert_eq!((t.provider, t.account.as_str(), t.model.as_deref(), t.earlier.len(), t.access), (Provider::Codex, "", Some("gpt-6.2-sol"), 1, Access::Write));
        let (spec, _) = spawner.last();
        let turn = spec.turns.unwrap();
        assert_eq!(turn.instructions, "", "a plain chat is told nothing, not even what was said (D41)");
        assert_eq!(spec.history.iter().filter(|e| e["type"] != "tandem").count(), 2, "what was said stays on the screen");
        // And back, with both parts still shown.
        std::fs::create_dir_all(turn.record.parent().unwrap()).unwrap();
        std::fs::write(&turn.record, "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"And 7\"}}\n").unwrap();
        core.set_config(id, &Config { model: Some("opus".into()), ..Default::default() }).unwrap();
        let t = core.get(id).unwrap();
        assert_eq!((t.provider, t.earlier.len()), (Provider::Claude, 2));
        assert_eq!(core.system_prompt(&t), "");
        assert!(core.history_of(&t).len() >= 3, "all of it stays on the screen");
    }

    #[test]
    fn a_question_is_answered_once_and_the_chat_goes_on() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "ask me");
        spawner.of(id).emit(ProcEvent::Asks("Red or blue?".into()));
        let t = core.get(id).unwrap();
        assert_eq!((t.status, t.doing.as_deref()), (Status::Attention, Some("Red or blue?")));
        core.answer(id, "r1", serde_json::json!({ "allow": true })).unwrap();
        assert_eq!(core.get(id).unwrap().status, Status::Running);
        assert_eq!(spawner.of(id).answers.lock().unwrap()[0].0, "r1");
        core.stop(id);
        assert!(core.answer(id, "r1", serde_json::json!({})).is_err());
    }

    #[test]
    fn an_effort_a_model_does_not_have_becomes_the_nearest_below() {
        let (core, _s, _d) = core();
        core.catalog.hear(Provider::Claude, vec![serde_json::json!({ "id": "haiku", "efforts": ["low", "medium", "high"] })]);
        let fit = |e: &str| core.fitting(Provider::Claude, Some("haiku"), Some(e.into()));
        assert_eq!((fit("max").as_deref(), fit("medium").as_deref()), (Some("high"), Some("medium")));
        assert_eq!(core.fitting(Provider::Claude, Some("unknown"), Some("max".into())).as_deref(), Some("max"), "an unlisted model takes what it is given");
    }

    #[test]
    fn a_title_is_the_first_sentence_cut_at_a_word() {
        assert_eq!(short_title("Fix the lamp. It flickers."), "Fix the lamp");
        assert_eq!(short_title("# Heading here\nmore"), "Heading here");
        assert_eq!(short_title("version 2.5 of the parser breaks"), "version 2.5 of the parser breaks");
        let long = short_title("Please look at everything that has to do with the lamps in the northern streets");
        assert!(long.ends_with('…') && long.chars().count() <= 49 && !long.contains("  "), "{long}");
    }

    #[test]
    fn closing_the_app_keeps_who_was_working() {
        let (core, _s, d) = core();
        let id = worker(&core, "main", "long task");
        core.stop_all();
        assert_eq!(core.get(id).unwrap().status, Status::Exited);
        drop(core);
        let core = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
        assert!(core.saved().iter().any(|t| t.id == id && t.busy), "saved as it was before the close");
    }

    #[test]
    fn archiving_ends_the_session_and_keeps_the_thread() {
        let (core, spawner, _d) = core();
        let id = worker(&core, "main", "task");
        let (_, p) = spawner.last();
        core.set_archived(id, true);
        assert!(*p.killed.lock().unwrap());
        let i = core.get(id).unwrap();
        assert!(i.archived && !i.busy);
        core.set_archived(id, false);
        assert!(!core.get(id).unwrap().archived);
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
    fn items_a_new_thread_belongs_to_an_item_of_its_folders_plan() {
        let (core, _s, d) = core();
        let a = d.path().join("A");
        let wt = a.join(".worktrees").join("w");
        let plain = d.path().join("Plain");
        for f in [&wt, &plain] {
            std::fs::create_dir_all(f).unwrap();
        }
        core.set_plans(Arc::new(FakePlans(vec![("A".into(), vec!["S001", "S003"])])));
        let (a, wt, plain) = (a.to_string_lossy().into_owned(), wt.to_string_lossy().into_owned(), plain.to_string_lossy().into_owned());
        let check = |f: &str, i: Option<&str>, n: Option<&str>| core.item_title(f, i, n, Some("# S003: thread items, projects\nbody"));
        assert_eq!(check(&a, Some("S003"), Some("Projects")).unwrap(), (Some("S003".into()), Some("S003 Projects".into())));
        assert_eq!(check(&a, Some("S003"), None).unwrap().1.as_deref(), Some("S003 Thread items"), "named from the task");
        assert!(check(&a, None, Some("x")).unwrap_err().to_string().contains("item"));
        assert!(check(&a, Some("S002"), Some("x")).unwrap_err().to_string().contains("S002"));
        assert!(check(&a, Some("S003"), Some("a b c d e")).is_err());
        assert_eq!(check(&wt, Some("S001"), Some("x")).unwrap().0.as_deref(), Some("S001"), "a worktree counts its project's plan");
        assert_eq!(check(&plain, None, Some("any title at all, long")).unwrap(), (None, Some("any title at all, long".into())));
        assert!(check(&plain, Some("S001"), Some("x")).is_err());

        let id = core.spawn(SpawnReq { account: "main".into(), cwd: Some(wt), item: Some("S001".into()), title: Some("S001 Kit".into()), ..Default::default() }).unwrap();
        let t = core.get(id).unwrap();
        assert_eq!((t.item.as_deref(), t.project.as_deref().map(|p| p.ends_with("A"))), (Some("S001"), Some(true)));
        core.rename(id, "Better kit").unwrap();
        assert_eq!(core.get(id).unwrap().title, "S001 Better kit", "a rename keeps the item");
        let st = core.status(id).unwrap();
        assert_eq!(st["item"], "S001");
        assert!(st["project"].as_str().unwrap().ends_with("A"));
    }

    #[test]
    fn fixes_a_new_thread_may_work_under_one() {
        let (core, _s, d) = core();
        let a = d.path().join("A");
        let wt = a.join(".worktrees").join("w");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(a.join("project.toml"), "name = \"A\"\n").unwrap();
        std::fs::write(a.join("FIXES.md"), "## [~] F002 · City textured\n").unwrap();
        core.set_plans(Arc::new(FakePlans(vec![("A".into(), vec!["S001"])])));
        let (a, wt) = (a.to_string_lossy().into_owned(), wt.to_string_lossy().into_owned());
        let check = |f: &str, i: &str, n: Option<&str>| core.item_title(f, Some(i), n, Some("no heading here"));
        assert_eq!(check(&a, "F002", Some("City textured")).unwrap(), (Some("F002".into()), Some("F002 City textured".into())));
        assert_eq!(check(&wt, "F002", Some("F002 City")).unwrap().1.as_deref(), Some("F002 City"), "a worktree counts its project's fixes");
        assert!(check(&a, "F002", None).unwrap().1.unwrap().starts_with("F002 "));
        let e = check(&a, "F009", Some("x")).unwrap_err().to_string();
        assert!(e.contains("F009") && e.contains("add it to FIXES.md first"), "{e}");
        assert!(check(&a, "F002", Some("a b c d e")).is_err());
    }

    #[test]
    fn fixes_the_list_files_an_already_filed_thread_again_once() {
        let (core, _s, d) = core();
        let old = |id: u32, title: &str, item: &str, session: &str| {
            serde_json::json!({ "id": id, "number": id, "role": "worker", "account": "main", "title": title, "item": item, "sorted": true,
                "cwd": "C:/G/A", "sessionId": session, "status": "idle", "startedAt": 1, "statusAt": 1 })
        };
        let list = serde_json::json!({ "threads": [ old(34, "S025 Combat feel", "S025", "aaa"), old(36, "S028 City fully textured", "S028", "bbb"), old(37, "S028 Reused id", "S028", "ccc") ] });
        std::fs::write(d.path().join("threads.json"), list.to_string()).unwrap();
        drop(core);
        let entry = |id: u32, session: &str, item: &str, title: &str| {
            serde_json::json!({ "id": id, "sessionId": session, "oldFolder": "C:/G/A", "project": "C:/G/A", "item": item, "title": title, "refile": true })
        };
        let inherit = serde_json::json!({ "threads": [ entry(34, "aaa", "F001", "Ragdolls rest"), entry(36, "bbb", "F002", "City textured"), entry(37, "other", "F003", "Not it") ] });
        let open = || {
            let core = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
            core.set_inheritance(crate::inherit::Inheritance::parse(&inherit.to_string()).unwrap());
            core
        };
        let core = open();
        let got: Vec<_> = core.saved().into_iter().map(|t| (t.item.unwrap(), t.title, t.old_title)).collect();
        assert_eq!(got[0], ("F001".into(), "F001 Ragdolls rest".into(), Some("S025 Combat feel".into())));
        assert_eq!(got[1], ("F002".into(), "F002 City textured".into(), Some("S028 City fully textured".into())));
        assert_eq!(got[2], ("S028".into(), "S028 Reused id".into(), None), "another conversation: untouched");
        // Once: renamed by hand afterwards, the next start leaves it.
        core.restore_saved(&[]).unwrap();
        core.rename(34, "F001 By hand").unwrap();
        drop(core);
        assert_eq!(open().saved().into_iter().find(|t| t.id == 34).unwrap().title, "F001 By hand");
    }

    #[test]
    fn items_saved_threads_are_sorted_once_with_the_old_title_kept() {
        let (core, _s, d) = core();
        let sid = "11111111-0000-0000-0000-000000000001";
        let proj = d.path().join("cfg-main").join("projects").join("C--p");
        std::fs::create_dir_all(&proj).unwrap();
        let lines = [
            r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"S999"}}"#,
            r##"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"# Roof access\nfor S014"}]}}"##,
        ];
        std::fs::write(proj.join(format!("{sid}.jsonl")), lines.join("\n")).unwrap();
        let old = |id: u32, title: &str, task: serde_json::Value, session: &str| {
            serde_json::json!({ "id": id, "number": id, "role": "worker", "account": "main", "title": title, "cwd": "C:\\G\\A", "task": task,
                "sessionId": session, "status": "idle", "startedAt": 1, "statusAt": 1 })
        };
        let list = serde_json::json!({ "threads": [
            old(1, "New thread", serde_json::Value::Null, sid),
            old(2, "Lamps", serde_json::json!("# Street lamps for S007"), "none"),
            old(3, "Mouse look", serde_json::json!("fix it"), "none"),
        ] });
        std::fs::write(d.path().join("threads.json"), list.to_string()).unwrap();
        drop(core);
        let open = || Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
        let core = open();
        let got: Vec<_> = core.saved().into_iter().map(|t| (t.item, t.title, t.old_title)).collect();
        assert_eq!(got[0], (Some("S014".into()), "S014 Roof access".into(), Some("New thread".into())));
        assert_eq!(got[1], (Some("S007".into()), "S007 Lamps".into(), Some("Lamps".into())));
        assert_eq!(got[2], (None, "Mouse look".into(), None), "Unsorted");
        // An item assigned by hand (the inheritance list) is used when the title names none.
        let fresh = open();
        std::fs::write(d.path().join("threads.json"), list.to_string()).unwrap();
        drop(fresh);
        let given = open();
        let inherit = serde_json::json!({ "threads": [ { "id": 3, "oldFolder": "C:/G/A", "project": "C:/G/B", "item": "S001" } ] });
        given.set_inheritance(crate::inherit::Inheritance::parse(&inherit.to_string()).unwrap());
        let t = given.saved().into_iter().find(|t| t.id == 3).unwrap();
        assert_eq!((t.item.as_deref(), t.title.as_str(), t.old_title.as_deref()), (Some("S001"), "S001 Mouse look", Some("Mouse look")));
        drop(given);
        std::fs::write(d.path().join("threads.json"), list.to_string()).unwrap();
        let core = open();
        // Once: renamed by hand afterwards, the next start leaves it.
        core.restore_saved(&[]).unwrap();
        core.rename(3, "S001 by hand").unwrap();
        drop(core);
        let t = open().saved().into_iter().find(|t| t.id == 3).unwrap();
        assert_eq!((t.item, t.title.as_str()), (None, "S001 by hand"));
    }

    #[test]
    fn items_a_listed_name_wins_once() {
        let (core, _s, d) = core();
        let old = |id: u32, title: &str| {
            serde_json::json!({ "id": id, "number": id, "role": "worker", "account": "main", "title": title, "cwd": "C:/G/A", "task": "# Street lamps",
                "sessionId": "none", "status": "idle", "startedAt": 1, "statusAt": 1 })
        };
        let list = serde_json::json!({ "threads": [ old(1, "New thread"), old(2, "New thread"), old(3, "New thread") ] });
        std::fs::write(d.path().join("threads.json"), list.to_string()).unwrap();
        drop(core);
        let inherit = serde_json::json!({ "threads": [
            { "id": 1, "oldFolder": "C:/G/A", "project": "C:/G/A", "title": "Mouse look fix" },
            { "id": 3, "oldFolder": "C:/G/A", "project": "C:/G/A", "title": "Shop facade test", "item": "S009" },
            { "id": 2, "oldFolder": "C:/G/Other", "project": "C:/G/Other", "title": "Not this one" } ] });
        let open = || {
            let core = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
            core.set_inheritance(crate::inherit::Inheritance::parse(&inherit.to_string()).unwrap());
            core
        };
        let core = open();
        let got: Vec<_> = core.saved().into_iter().map(|t| (t.item, t.title, t.old_title)).collect();
        assert_eq!(got[0], (None, "Mouse look fix".into(), Some("New thread".into())), "the listed name, not the prompt's heading");
        assert_eq!(got[1], (None, "Street lamps".into(), Some("New thread".into())), "listed for another folder: untouched");
        assert_eq!(got[2], (Some("S009".into()), "S009 Shop facade test".into(), Some("New thread".into())));
        // Sorted once: renamed by hand afterwards, the list doesn't rename it again.
        core.restore_saved(&[]).unwrap();
        core.rename(1, "By hand").unwrap();
        drop(core);
        assert_eq!(open().saved().into_iter().find(|t| t.id == 1).unwrap().title, "By hand");
    }

    #[test]
    fn items_a_thread_shows_in_one_project() {
        let (core, _s, d) = core();
        let dirs: Vec<String> = ["A", "B", "Tandem", "Loose"].iter().map(|n| {
            let p = d.path().join(n);
            std::fs::create_dir_all(&p).unwrap();
            p.to_string_lossy().into_owned()
        }).collect();
        core.settings_file.update(|m| { m.insert("projects".into(), serde_json::json!([{ "name": "A", "path": dirs[0] }])); }).unwrap();
        core.set_inheritance(crate::inherit::Inheritance::parse(&serde_json::json!({ "threads": [ { "id": 2, "oldFolder": dirs[2], "project": dirs[1] } ] }).to_string()).unwrap());
        let spawn = |c: &str| core.spawn(SpawnReq { account: "main".into(), cwd: Some(c.into()), ..Default::default() }).unwrap();
        let sub = std::path::Path::new(&dirs[0]).join("src");
        std::fs::create_dir_all(&sub).unwrap();
        let a = spawn(&sub.to_string_lossy());
        let b = spawn(&dirs[2]);
        let c = spawn(&dirs[3]);
        let of = |id| core.get(id).unwrap().project.unwrap();
        assert_eq!(of(a), dirs[0]);
        assert_eq!(of(b), dirs[1], "inherited");
        assert_eq!(of(c), dirs[3], "its own folder");
    }

    #[test]
    fn a_thread_whose_folder_was_taken_in_by_another_project_goes_on_there() {
        let (core, spawner, d) = core();
        let at = |n: &str| d.path().join("G").join(n);
        std::fs::create_dir_all(at("Shell")).unwrap();
        std::fs::write(at("Shell").join("a.txt"), "a").unwrap();
        let old = at("Shell").to_string_lossy().into_owned();
        core.settings_file.update(|m| { m.insert("projects".into(), serde_json::json!([{ "name": "Shell", "path": old }])); }).unwrap();
        let id = core.spawn(SpawnReq { account: "main".into(), cwd: Some(old.clone()), task: Some("x".into()), ..Default::default() }).unwrap();
        assert_eq!(core.get(id).unwrap().project.as_deref(), Some(old.as_str()));
        let sid = core.get(id).unwrap().session_id;
        let proj = d.path().join("cfg-main").join("projects");
        std::fs::create_dir_all(proj.join("C--old")).unwrap();
        std::fs::write(proj.join("C--old").join(format!("{sid}.jsonl")), "{}\n").unwrap();
        core.stop(id);
        spawner.of(id).emit(ProcEvent::Exited(None));
        std::fs::remove_dir_all(at("Shell")).unwrap();
        std::fs::create_dir_all(at("Work").join("Desktop/Shell/.git")).unwrap();
        let new = at("Work").to_string_lossy().into_owned();
        assert_eq!(core.get(id).unwrap().project.as_deref(), Some(new.as_str()));
        core.resume(id).unwrap();
        let (spec, _) = spawner.last();
        assert_eq!(spec.cwd, at("Work"));
        assert!(spec.args.contains(&"--resume".to_string()));
        let name: String = new.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        assert!(proj.join(name).join(format!("{sid}.jsonl")).is_file(), "where Claude Code looks for it");
    }

    #[test]
    fn spawn_refuses_unknown_account_and_missing_folder() {
        let (core, _s, _d) = core();
        assert!(core.spawn(SpawnReq { account: "nope".into(), ..Default::default() }).is_err());
        assert!(core.spawn(SpawnReq { account: "main".into(), cwd: Some("Z:\\nowhere\\at\\all".into()), ..Default::default() }).is_err());
        assert!(core.list().is_empty());
    }

    /// The real claude.exe on the sub account (default config folder), cheap models. Run by hand:
    /// `cargo test live_ -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_model_and_effort_switch_mid_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::new(dir.path().to_path_buf(), Box::new(crate::chat::CliSpawner));
        let mut s = core.settings();
        s.accounts[1].config_dir = None;
        s.project_dir = Some(dir.path().to_string_lossy().into_owned());
        core.save_settings(s).unwrap();
        let wait_idle = |id: u32| {
            for _ in 0..600 {
                let i = core.get(id).unwrap();
                if !i.busy && i.status != Status::Running && i.status != Status::Starting {
                    return i;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("no end of turn: {}", core.screen(id, 40).unwrap());
        };
        let config = Config { model: Some("haiku".into()), effort: Some("low".into()), ..Default::default() };
        let id = core.spawn(SpawnReq { role: Some(Role::Manual), account: "sub".into(), config, ..Default::default() }).unwrap();
        core.send(id, "Reply with exactly: one").unwrap();
        let i = wait_idle(id);
        println!("turn 1: {:?} usage {:?}", i.status, i.usage);
        assert!(i.usage.as_ref().is_some_and(|u| u.context > 0 && u.window.is_some()));

        core.set_config(id, &Config { model: Some("sonnet".into()), effort: Some("high".into()), ..Default::default() }).unwrap();
        core.send(id, "Reply with exactly: two").unwrap();
        wait_idle(id);
        core.send(id, "/model").unwrap();
        wait_idle(id);
        let text = core.screen(id, 200).unwrap();
        println!("{text}");
        assert!(text.contains("one") && text.contains("two"));
        let low = text.to_lowercase();
        assert!(low.contains("sonnet") && low.contains("effort: high"), "the switch took: {text}");
        core.stop_all();
    }
}
