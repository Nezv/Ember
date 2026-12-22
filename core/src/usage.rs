//! Usage for the Quotas panel: how much of each account's limits is used, how many tokens it went
//! through and what they would cost at the API's prices; and every provider's tokens per day.
//!
//! - Limits: the CLI's stream carries a `rate_limit_event` with `unifiedWindows` (the 5-hour and
//!   the weekly window, how full each is, when each resets). The latest per account is kept with
//!   the time it came. A refresh asks for one (`probe_args`: one tiny Haiku call), only on a click.
//! - Tokens and price: each account's saved conversations (`<config>/projects/**/*.jsonl`), read
//!   incrementally (`FileMark`: how far each file was read). A message is counted once, by its id,
//!   across files and accounts; files are read oldest first, so a conversation copied to the other
//!   account (moving a thread) stays with the account it ran on. Totals per local day, and the
//!   last six hours message by message for the 5-hour window. Prices: `prices.json`.
//! - Codex's tokens come from its own records (`<codex home>/sessions/**/*.jsonl`), read the same
//!   way; Gemini's are counted as its turns end here (`Tracker::count`), as it keeps no readable
//!   count. Neither has a price in the table: the days they share with Claude are in tokens.
//!
//! The `Tracker` does the reading off the window's thread and tells the window (`usage` event)
//! only when what it shows changes, at most every `EMIT_EVERY_MS`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::accounts::EnvPlan;

const PRICES: &str = include_str!("prices.json");
const HOUR_MS: u64 = 3_600_000;
const FIVE_HOURS_MS: u64 = 5 * HOUR_MS;
/// Messages kept one by one (for the 5-hour window).
const RECENT_MS: u64 = 6 * HOUR_MS;
/// Codex's id among the sources `scan` reads (the others are Claude's accounts).
pub const CODEX: &str = "codex";
/// Days the heatmap shows.
pub const HEATMAP_DAYS: i64 = 16 * 7;
/// The window hears of changes at most this often (a refresh the person asked for goes at once).
pub const EMIT_EVERY_MS: u64 = 15_000;

// ---------------------------------------------------------------------------------------------
// Prices.

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    /// The first rate whose `match` is part of the model's name applies.
    #[serde(rename = "match")]
    pub matches: String,
    pub input: f64,
    pub output: f64,
    pub write5m: f64,
    pub write1h: f64,
    pub read: f64,
    /// Longer prompts cost `long_factor` times as much (Haiku 5.5 above 100K tokens).
    pub long_above: Option<u64>,
    pub long_factor: Option<f64>,
}

#[derive(Deserialize)]
struct PriceTable {
    models: Vec<Rate>,
}

pub fn rates() -> &'static [Rate] {
    static R: OnceLock<Vec<Rate>> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str::<PriceTable>(PRICES).map(|t| t.models).unwrap_or_default())
}

pub fn rate(model: &str) -> Option<&'static Rate> {
    rates().iter().find(|r| model.contains(&r.matches))
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
    pub cache_creation: Option<CacheCreation>,
    pub speed: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CacheCreation {
    pub ephemeral_5m_input_tokens: u64,
    pub ephemeral_1h_input_tokens: u64,
}

/// What one message would cost at the API's prices, in dollars (0 for a model not in the table).
pub fn price(model: &str, u: &Usage) -> f64 {
    let Some(r) = rate(model) else { return 0.0 };
    let w1h = u.cache_creation.as_ref().map_or(0, |c| c.ephemeral_1h_input_tokens).min(u.cache_creation_input_tokens);
    let w5m = u.cache_creation_input_tokens - w1h;
    let prompt = u.input_tokens + u.cache_creation_input_tokens + u.cache_read_input_tokens;
    let long = match (r.long_above, r.long_factor) {
        (Some(above), Some(f)) if prompt > above => f,
        _ => 1.0,
    };
    let fast = if u.speed.as_deref() == Some("fast") { 2.0 } else { 1.0 };
    let micro = u.input_tokens as f64 * r.input
        + u.output_tokens as f64 * r.output
        + w5m as f64 * r.write5m
        + w1h as f64 * r.write1h
        + u.cache_read_input_tokens as f64 * r.read;
    micro / 1e6 * long * fast
}

// ---------------------------------------------------------------------------------------------
// Totals.

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Totals {
    pub input: u64,
    pub output: u64,
    pub cache_write: u64,
    pub cache_read: u64,
    pub cost: f64,
}

impl Totals {
    pub fn of(model: &str, u: &Usage) -> Totals {
        Totals {
            input: u.input_tokens,
            output: u.output_tokens,
            cache_write: u.cache_creation_input_tokens,
            cache_read: u.cache_read_input_tokens,
            cost: price(model, u),
        }
    }

    pub fn add(&mut self, o: &Totals) {
        self.input += o.input;
        self.output += o.output;
        self.cache_write += o.cache_write;
        self.cache_read += o.cache_read;
        self.cost += o.cost;
    }

    pub fn tokens(&self) -> u64 {
        self.input + self.output + self.cache_write + self.cache_read
    }
}

// ---------------------------------------------------------------------------------------------
// Limits.

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// 0..1
    pub utilization: f64,
    /// ms since the epoch.
    pub resets_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    /// When the CLI said so (ms).
    pub seen_at: u64,
}

fn epoch_ms(v: &Value) -> Option<u64> {
    v.as_f64().filter(|t| *t > 0.0).map(|t| if t < 1e11 { (t * 1000.0) as u64 } else { t as u64 })
}

/// The windows in a `rate_limit_event`'s `rate_limit_info`, if it has any.
pub fn limits_from(info: &Value, now: u64) -> Option<Limits> {
    let w = &info["unifiedWindows"];
    let one = |k: &str| {
        let x = &w[k];
        Some(Window { utilization: x["utilization"].as_f64()?, resets_at: epoch_ms(&x["resetsAt"])? })
    };
    let l = Limits { five_hour: one("five_hour"), seven_day: one("seven_day"), seen_at: now };
    (l.five_hour.is_some() || l.seven_day.is_some()).then_some(l)
}

/// A line of the CLI's output, if it is a `rate_limit_event` with windows.
pub fn limits_from_line(line: &str, now: u64) -> Option<Limits> {
    if !line.contains("rate_limit_event") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    (v["type"] == "rate_limit_event").then(|| limits_from(&v["rate_limit_info"], now)).flatten()
}

// ---------------------------------------------------------------------------------------------
// The book: what was counted, kept in `<data>/usage.json`.

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FileMark {
    pub len: u64,
    /// Bytes read (always at the end of a whole line).
    pub read: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountBook {
    /// Local date ("2026-12-03") → totals.
    pub days: BTreeMap<String, Totals>,
    /// The last six hours, message by message: (ms, totals).
    pub recent: Vec<(u64, Totals)>,
    pub limits: Option<Limits>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Book {
    pub accounts: BTreeMap<String, AccountBook>,
    pub files: HashMap<String, FileMark>,
    /// Messages counted (hashed ids).
    pub seen: HashSet<u64>,
}

fn id_hash(s: &str) -> u64 {
    // FNV-1a: the same on every run (the std hasher is not).
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    message: Option<Msg>,
}

#[derive(Deserialize)]
struct Msg {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Usage>,
}

/// One message read from a transcript.
struct Counted {
    id: u64,
    at: u64,
    day: String,
    totals: Totals,
}

fn parse_line(line: &[u8]) -> Option<Counted> {
    let has = |pat: &[u8]| line.windows(pat.len()).any(|w| w == pat);
    if !has(b"\"usage\"") || !has(b"\"assistant\"") {
        return None;
    }
    let l: Line = serde_json::from_slice(line).ok()?;
    if l.kind.as_deref() != Some("assistant") {
        return None;
    }
    let m = l.message?;
    let model = m.model.unwrap_or_default();
    if model.starts_with('<') {
        return None;
    }
    let u = m.usage?;
    let id = m.id.or(l.request_id)?;
    let t = chrono::DateTime::parse_from_rfc3339(l.timestamp.as_deref()?).ok()?;
    let at = t.timestamp_millis().max(0) as u64;
    let day = t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string();
    Some(Counted { id: id_hash(&id), at, day, totals: Totals::of(&model, &u) })
}

/// Where Codex keeps its records.
pub fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME").filter(|h| !h.is_empty()).map_or_else(|| crate::accounts::home().join(".codex"), PathBuf::from)
}

fn local_day(at: u64) -> String {
    chrono::DateTime::from_timestamp_millis(at as i64).unwrap_or_default().with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()
}

/// One call to the model in Codex's records. The count is said again when only the limits moved,
/// and by a session that takes up another: its id is the running total with the call's own numbers.
fn parse_codex_line(line: &[u8]) -> Option<Counted> {
    let pat = b"\"token_count\"";
    if !line.windows(pat.len()).any(|w| w == pat) {
        return None;
    }
    let v: Value = serde_json::from_slice(line).ok()?;
    let p = &v["payload"];
    if p["type"] != "token_count" {
        return None;
    }
    let last = &p["info"]["last_token_usage"];
    let total = p["info"]["total_token_usage"]["total_tokens"].as_u64()?;
    let n = |k: &str| last[k].as_u64().unwrap_or(0);
    let (input, cached, output) = (n("input_tokens"), n("cached_input_tokens"), n("output_tokens"));
    let at = chrono::DateTime::parse_from_rfc3339(v["timestamp"].as_str()?).ok()?.timestamp_millis().max(0) as u64;
    let totals = Totals { input: input.saturating_sub(cached), output, cache_read: cached, ..Default::default() };
    Some(Counted { id: id_hash(&format!("codex {total} {input} {cached} {output}")), at, day: local_day(at), totals })
}

/// Every transcript under `<root>/<folder>`, subagents' too.
fn transcripts(root: &Path, folder: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() && depth < 6 => walk(&p, out, depth + 1),
                Ok(t) if t.is_file() && p.extension().is_some_and(|x| x == "jsonl") => out.push(p),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    walk(&root.join(folder), &mut out, 0);
    out
}

/// Reads a file's new whole lines from `from`; returns the messages and where it stopped.
fn read_new(path: &Path, from: u64, parse: fn(&[u8]) -> Option<Counted>) -> std::io::Result<(Vec<Counted>, u64)> {
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(from))?;
    let mut r = BufReader::with_capacity(1 << 16, f);
    let mut pos = from;
    let mut buf = Vec::new();
    let mut out = vec![];
    loop {
        buf.clear();
        let n = r.read_until(b'\n', &mut buf)?;
        if n == 0 || buf.last() != Some(&b'\n') {
            // The end, or a line still being written: read it next time.
            break;
        }
        pos += n as u64;
        if let Some(c) = parse(&buf) {
            out.push(c);
        }
    }
    Ok((out, pos))
}

impl Book {
    pub fn load(path: &Path) -> Book {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Takes a scan's findings. Returns whether anything was added.
    fn merge(&mut self, found: Vec<(String, String, FileMark, Vec<Counted>)>, now: u64) -> bool {
        let mut added = false;
        for (account, file, mark, msgs) in found {
            let acc = self.accounts.entry(account).or_default();
            for c in msgs {
                if !self.seen.insert(c.id) {
                    continue;
                }
                added = true;
                acc.days.entry(c.day).or_default().add(&c.totals);
                if c.at + RECENT_MS >= now {
                    acc.recent.push((c.at, c.totals));
                }
            }
            self.files.insert(file, mark);
        }
        for acc in self.accounts.values_mut() {
            acc.recent.retain(|(at, _)| at + RECENT_MS >= now);
            acc.recent.sort_by_key(|(at, _)| *at);
        }
        added
    }
}

/// Reads what is new in the accounts' transcripts into the book. The book is only locked to look
/// and to add, never while reading files.
pub fn scan(book: &Mutex<Book>, accounts: &[(String, PathBuf)], now: u64) -> bool {
    let (marks, mut seen) = {
        let b = book.lock().unwrap();
        (b.files.clone(), b.seen.clone())
    };
    // Oldest first: a copy (a moved thread) comes after its original.
    let mut files: Vec<(std::time::SystemTime, String, PathBuf, u64)> = vec![];
    for (id, config) in accounts {
        for p in transcripts(config, if id == CODEX { "sessions" } else { "projects" }) {
            let Ok(md) = std::fs::metadata(&p) else { continue };
            let key = p.to_string_lossy().into_owned();
            let len = md.len();
            let old = marks.get(&key).cloned().unwrap_or_default();
            if old.len == len && old.read == len {
                continue;
            }
            let from = if old.read > len { 0 } else { old.read };
            let born = md.created().or_else(|_| md.modified()).unwrap_or(std::time::UNIX_EPOCH);
            files.push((born, id.clone(), p, from));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
    let mut found = vec![];
    for (_, account, path, from) in files {
        let Ok((mut msgs, read)) = read_new(&path, from, if account == CODEX { parse_codex_line } else { parse_line }) else { continue };
        // The same message on several lines (or files) counts once; a later file loses.
        msgs.retain(|c| seen.insert(c.id));
        // A line still being written is read again next time (the length differs from `read`).
        found.push((account, path.to_string_lossy().into_owned(), FileMark { len: read, read }, msgs));
    }
    let mut b = book.lock().unwrap();
    let recent = |b: &Book| b.accounts.values().map(|a| a.recent.len()).sum::<usize>();
    let before = recent(&b);
    let read_any = !found.is_empty();
    b.merge(found, now);
    read_any || before != recent(&b)
}

// ---------------------------------------------------------------------------------------------
// What the window shows.

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: String,
    pub tokens: u64,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub label: String,
    /// Windows whose reset has passed show 0.
    pub limits: Option<Limits>,
    /// The current 5-hour window: from when, and its totals.
    pub session_from: u64,
    pub session: Totals,
    pub month: Totals,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageView {
    pub accounts: Vec<AccountView>,
    /// Every provider's tokens in the last `HEATMAP_DAYS` days, oldest first (days with nothing are left out).
    pub days: Vec<Day>,
    /// Accounts whose limits are being asked for.
    pub refreshing: Vec<String>,
    /// The first reading of the transcripts is still going.
    pub scanning: bool,
}

/// Where the current 5-hour window starts: its reset minus five hours while it runs; once its
/// reset has passed, a new one starts with the next message (never more than 5 hours back).
pub fn session_from(limits: Option<&Limits>, now: u64) -> u64 {
    // To the minute, so the view doesn't change (and redraw) at every look.
    let floor = now.saturating_sub(FIVE_HOURS_MS) / 60_000 * 60_000;
    match limits.and_then(|l| l.five_hour.as_ref()) {
        Some(w) if w.resets_at > now => w.resets_at.saturating_sub(FIVE_HOURS_MS),
        Some(w) => w.resets_at.max(floor),
        None => floor,
    }
}

/// A limit whose reset has passed reads 0.
pub fn fresh_limits(l: &Limits, now: u64) -> Limits {
    let f = |w: &Option<Window>| w.as_ref().map(|w| Window { utilization: if w.resets_at <= now { 0.0 } else { w.utilization }, resets_at: w.resets_at });
    Limits { five_hour: f(&l.five_hour), seven_day: f(&l.seven_day), seen_at: l.seen_at }
}

pub fn view_of(book: &Book, accounts: &[(String, String)], now: u64) -> Vec<AccountView> {
    let local = chrono::DateTime::from_timestamp_millis(now as i64).unwrap_or_default().with_timezone(&chrono::Local);
    let month = local.format("%Y-%m").to_string();
    let empty = AccountBook::default();
    accounts
        .iter()
        .map(|(id, label)| {
            let a = book.accounts.get(id).unwrap_or(&empty);
            let from = session_from(a.limits.as_ref(), now);
            let mut session = Totals::default();
            for (_, t) in a.recent.iter().filter(|(at, _)| *at >= from && *at <= now) {
                session.add(t);
            }
            let mut m = Totals::default();
            for (_, t) in a.days.range(month.clone()..).filter(|(d, _)| d.starts_with(&month)) {
                m.add(t);
            }
            AccountView {
                id: id.clone(),
                label: label.clone(),
                limits: a.limits.as_ref().map(|l| fresh_limits(l, now)),
                session_from: from,
                session,
                month: m,
            }
        })
        .collect()
}

/// The heatmap's days, all accounts and providers together.
pub fn days_of(book: &Book, now: u64) -> Vec<Day> {
    let local = chrono::DateTime::from_timestamp_millis(now as i64).unwrap_or_default().with_timezone(&chrono::Local);
    let first = (local - chrono::Duration::days(HEATMAP_DAYS - 1)).format("%Y-%m-%d").to_string();
    let mut days: BTreeMap<&str, Totals> = BTreeMap::new();
    for (d, t) in book.accounts.values().flat_map(|a| a.days.range(first.clone()..)) {
        days.entry(d).or_default().add(t);
    }
    days.into_iter().map(|(d, t)| Day { date: d.to_string(), tokens: t.tokens(), cost: t.cost }).collect()
}

// ---------------------------------------------------------------------------------------------
// The tracker: the book, the reading, the window.

pub type UsageListener = Box<dyn Fn(UsageView) + Send + Sync>;

pub struct Tracker {
    path: PathBuf,
    book: Mutex<Book>,
    scan_lock: Mutex<()>,
    listener: Mutex<Option<UsageListener>>,
    /// The last view sent and when.
    sent: Mutex<(u64, Option<UsageView>)>,
    refreshing: Mutex<Vec<String>>,
    scanning: std::sync::atomic::AtomicBool,
    dirty: std::sync::atomic::AtomicBool,
}

impl Tracker {
    pub fn new(path: PathBuf) -> Tracker {
        Tracker {
            book: Mutex::new(Book::load(&path)),
            path,
            scan_lock: Mutex::new(()),
            listener: Mutex::new(None),
            sent: Mutex::new((0, None)),
            refreshing: Mutex::new(vec![]),
            scanning: std::sync::atomic::AtomicBool::new(false),
            dirty: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn set_listener(&self, f: UsageListener) {
        *self.listener.lock().unwrap() = Some(f);
    }

    /// The latest windows the CLI gave for an account.
    pub fn on_limits(&self, account: &str, l: Limits) {
        let mut b = self.book.lock().unwrap();
        let acc = b.accounts.entry(account.to_string()).or_default();
        if acc.limits.as_ref().is_none_or(|old| old.seen_at <= l.seen_at) {
            acc.limits = Some(l);
            self.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Tokens of a turn that ended here, for a provider without records to read.
    pub fn count(&self, provider: &str, tokens: u64, now: u64) {
        let mut b = self.book.lock().unwrap();
        b.accounts.entry(provider.to_string()).or_default().days.entry(local_day(now)).or_default().add(&Totals { input: tokens, ..Default::default() });
        self.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_refreshing(&self, account: &str) -> bool {
        self.refreshing.lock().unwrap().iter().any(|a| a == account)
    }

    pub fn set_refreshing(&self, account: &str, on: bool) {
        let mut r = self.refreshing.lock().unwrap();
        r.retain(|a| a != account);
        if on {
            r.push(account.to_string());
        }
    }

    /// Reads new transcript lines (one reading at a time).
    pub fn scan(&self, accounts: &[(String, PathBuf)], now: u64) -> bool {
        let _one = self.scan_lock.lock().unwrap();
        let changed = scan(&self.book, accounts, now);
        if changed {
            self.dirty.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        changed
    }

    pub fn set_scanning(&self, on: bool) {
        self.scanning.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn view(&self, accounts: &[(String, String)], now: u64) -> UsageView {
        let (accounts, days) = {
            let b = self.book.lock().unwrap();
            (view_of(&b, accounts, now), days_of(&b, now))
        };
        UsageView {
            accounts,
            days,
            refreshing: self.refreshing.lock().unwrap().clone(),
            scanning: self.scanning.load(std::sync::atomic::Ordering::SeqCst),
        }
    }

    /// Saves the book if it changed, and tells the window if what it shows changed, at most every
    /// `EMIT_EVERY_MS` unless `now_please`. Returns whether it told the window.
    pub fn publish(&self, accounts: &[(String, String)], now: u64, now_please: bool) -> bool {
        if self.dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let b = self.book.lock().unwrap().clone();
            let _ = b.save(&self.path);
        }
        let view = self.view(accounts, now);
        let mut sent = self.sent.lock().unwrap();
        if sent.1.as_ref() == Some(&view) || (!now_please && sent.0 + EMIT_EVERY_MS > now) {
            return false;
        }
        *sent = (now, Some(view.clone()));
        drop(sent);
        if let Some(f) = self.listener.lock().unwrap().as_ref() {
            f(view);
        }
        true
    }
}

// ---------------------------------------------------------------------------------------------
// The refresh: one tiny call on an account, only for its `rate_limit_event`.

/// The arguments of the refresh call: Haiku, one turn, no tools, no MCP servers, no hooks, nothing
/// saved. The one-word prompt goes in on stdin.
pub fn probe_args() -> Vec<String> {
    [
        "-p",
        "--model",
        "haiku",
        "--max-turns",
        "1",
        "--output-format",
        "stream-json",
        "--verbose",
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--settings",
        r#"{"disableAllHooks":true}"#,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Runs the refresh call and returns the windows it reported (waits at most `timeout`).
pub fn probe_limits(program: &str, env: &EnvPlan, cwd: &Path, timeout: std::time::Duration) -> anyhow::Result<Option<Limits>> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(program);
    cmd.args(probe_args()).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for k in &env.remove {
        cmd.env_remove(k);
    }
    for (k, v) in &env.set {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| anyhow::anyhow!("can't start {program}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"hi\n");
    }
    let stdout = child.stdout.take().ok_or_else(|| anyhow::anyhow!("no output"))?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut found = None;
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Some(l) = limits_from_line(&line, crate::threads::now_ms()) {
                found = Some(l);
            }
        }
        let _ = tx.send(found);
    });
    let got = rx.recv_timeout(timeout).ok().flatten();
    let _ = child.kill();
    let _ = child.wait();
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::io::Write;

    fn ms(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> u64 {
        chrono::Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap().timestamp_millis() as u64
    }

    fn iso(t: u64) -> String {
        chrono::DateTime::from_timestamp_millis(t as i64).unwrap().to_rfc3339()
    }

    fn line(id: &str, at: u64, model: &str, input: u64, output: u64, read: u64, write: u64) -> String {
        serde_json::json!({
            "type": "assistant", "timestamp": iso(at), "requestId": format!("req_{id}"),
            "message": { "id": id, "model": model, "content": [{"type": "text", "text": "x"}],
                "usage": { "input_tokens": input, "output_tokens": output, "cache_read_input_tokens": read,
                    "cache_creation_input_tokens": write, "cache_creation": { "ephemeral_1h_input_tokens": write, "ephemeral_5m_input_tokens": 0 } } }
        })
        .to_string()
    }

    fn config_with(files: &[(&str, Vec<String>)]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for (name, lines) in files {
            let p = d.path().join("projects").join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        d
    }

    #[test]
    fn prices_match_the_clis_own_cost() {
        // A real session (main account, 2026-12-03): the CLI's `total_cost_usd` was 0.195492.
        let msgs = [(2, 105, 15083, 16254), (2, 138, 31337, 4443), (2, 42, 35780, 969)];
        let total: f64 = msgs
            .iter()
            .map(|&(i, o, r, w)| {
                let u = Usage { input_tokens: i, output_tokens: o, cache_read_input_tokens: r, cache_creation_input_tokens: w, cache_creation: Some(CacheCreation { ephemeral_1h_input_tokens: w, ephemeral_5m_input_tokens: 0 }), speed: None };
                price("claude-opus-5-5", &u)
            })
            .sum();
        assert!((total - 0.195492).abs() < 1e-9, "{total}");
    }

    #[test]
    fn price_table_is_whole_and_consistent() {
        assert!(rates().len() >= 10, "prices.json did not load");
        for r in rates() {
            assert!((r.write5m - r.input * 1.25).abs() < 1e-9, "{}: 5-minute write is 1.25x input", r.matches);
            assert!((r.write1h - r.input * 2.0).abs() < 1e-9, "{}: 1-hour write is 2x input", r.matches);
            assert!(r.read < r.input && r.output > r.input, "{}", r.matches);
        }
        assert_eq!(rate("claude-opus-5-5").unwrap().input, 4.0);
        assert_eq!(rate("claude-opus-5").unwrap().input, 5.0);
        let o56 = rate("claude-opus-5-6").unwrap();
        assert_eq!((o56.input, o56.output, o56.read), (4.0, 20.0, 0.20), "Opus 5.6 is priced as published, not as Opus 5");
        assert_eq!(rate("claude-sonnet-5-6").unwrap().read, 0.10);
        assert_eq!(rate("claude-fable-5-2").unwrap().input, 8.0);
        assert_eq!(rate("claude-fable-5").unwrap().read, 1.0);
        assert_eq!(rate("claude-sonnet-5-5").unwrap().read, 0.10);
        assert_eq!(rate("claude-haiku-5-5").unwrap().output, 0.5);
        assert!(rate("<synthetic>").is_none());
        // 5-minute writes, fast mode and Haiku's long prompts.
        let u = Usage { cache_creation_input_tokens: 1_000_000, ..Default::default() };
        assert!((price("claude-sonnet-5-5", &u) - 2.5).abs() < 1e-9);
        let fast = Usage { output_tokens: 1_000_000, speed: Some("fast".into()), ..Default::default() };
        assert!((price("claude-opus-5-5", &fast) - 40.0).abs() < 1e-9);
        let long = Usage { input_tokens: 200_000, ..Default::default() };
        assert!((price("claude-haiku-5-5", &long) - 0.1).abs() < 1e-9);
    }

    #[test]
    fn a_message_counts_once_across_lines_files_and_accounts() {
        let now = ms(2026, 12, 3, 12, 0);
        let t = now - 60_000;
        let a = line("m1", t, "claude-opus-5-5", 10, 100, 1000, 0);
        let b = line("m2", t, "claude-opus-5-5", 5, 50, 0, 0);
        // m1 streams as two lines; a forked session repeats it; the other account has a copy.
        let main = config_with(&[("p/s1.jsonl", vec![a.clone(), a.clone(), b.clone()]), ("p/s2.jsonl", vec![a.clone()])]);
        let sub = config_with(&[("p/s1.jsonl", vec![a.clone(), b.clone()])]);
        let book = Mutex::new(Book::default());
        let accounts = vec![("main".to_string(), main.path().to_path_buf()), ("sub".to_string(), sub.path().to_path_buf())];
        assert!(scan(&book, &accounts, now));
        let b = book.lock().unwrap();
        let d = b.accounts["main"].days.values().next().unwrap();
        assert_eq!((d.input, d.output, d.cache_read), (15, 150, 1000));
        assert!(b.accounts.get("sub").is_none_or(|s| s.days.values().all(|t| t.tokens() == 0)), "the copy is not counted again");
    }

    #[test]
    fn reading_is_incremental_and_waits_for_whole_lines() {
        let now = ms(2026, 12, 3, 12, 0);
        let cfg = config_with(&[("p/s.jsonl", vec![line("m1", now - 1000, "claude-sonnet-5-5", 1, 10, 0, 0)])]);
        let accounts = vec![("sub".to_string(), cfg.path().to_path_buf())];
        let book = Mutex::new(Book::default());
        assert!(scan(&book, &accounts, now));
        assert!(!scan(&book, &accounts, now), "nothing new: nothing read");
        let path = cfg.path().join("projects").join("p").join("s.jsonl");
        let half = line("m2", now - 500, "claude-sonnet-5-5", 2, 20, 0, 0);
        let (head, tail) = half.split_at(40);
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(head.as_bytes()).unwrap();
        scan(&book, &accounts, now);
        let out = |b: &Mutex<Book>| b.lock().unwrap().accounts["sub"].days.values().map(|t| t.output).sum::<u64>();
        assert_eq!(out(&book), 10, "half a line waits");
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(format!("{tail}\n").as_bytes()).unwrap();
        assert!(scan(&book, &accounts, now));
        assert_eq!(out(&book), 30);
        let key = path.to_string_lossy().into_owned();
        let mark = book.lock().unwrap().files[&key].clone();
        assert_eq!(mark.read, std::fs::metadata(&path).unwrap().len());

        // Kept on disk and taken up again.
        let file = cfg.path().join("usage.json");
        book.lock().unwrap().save(&file).unwrap();
        let again = Mutex::new(Book::load(&file));
        assert!(!scan(&again, &accounts, now));
        assert_eq!(out(&again), 30);
    }

    #[test]
    fn every_provider_goes_into_one_heatmap() {
        let now = ms(2026, 12, 3, 12, 0);
        let main = config_with(&[("p/s.jsonl", vec![line("m1", now - 1000, "claude-opus-5-5", 10, 100, 0, 0)])]);
        let sub = config_with(&[("p/s.jsonl", vec![line("m2", now - 1000, "claude-opus-5-5", 5, 50, 0, 0)])]);
        let codex = tempfile::tempdir().unwrap();
        let day = codex.path().join("sessions").join("2026").join("12").join("03");
        std::fs::create_dir_all(&day).unwrap();
        let turn = |total: u64, input: u64, cached: u64, output: u64| {
            serde_json::json!({ "timestamp": iso(now - 1000), "type": "event_msg", "payload": { "type": "token_count", "info": {
                "total_token_usage": { "total_tokens": total },
                "last_token_usage": { "input_tokens": input, "cached_input_tokens": cached, "output_tokens": output, "total_tokens": input + output } } } })
            .to_string()
        };
        let empty = serde_json::json!({ "timestamp": iso(now), "type": "event_msg", "payload": { "type": "token_count", "info": null } }).to_string();
        // Codex says a count again when only its limits moved, and a session taken up again starts by repeating it.
        std::fs::write(day.join("a.jsonl"), format!("{empty}\n{}\n{}\n{}\n", turn(1000, 900, 600, 100), turn(3000, 1900, 0, 100), turn(3000, 1900, 0, 100))).unwrap();
        std::fs::write(day.join("b.jsonl"), format!("{}\n", turn(3000, 1900, 0, 100))).unwrap();
        let book = Mutex::new(Book::default());
        let sources = vec![("main".to_string(), main.path().to_path_buf()), ("sub".to_string(), sub.path().to_path_buf()), (CODEX.to_string(), codex.path().to_path_buf())];
        assert!(scan(&book, &sources, now));
        let t = *book.lock().unwrap().accounts[CODEX].days.values().next().unwrap();
        assert_eq!((t.input, t.cache_read, t.output), (2200, 600, 200));
        assert!(!scan(&book, &sources, now));

        let dir = tempfile::tempdir().unwrap();
        let tracker = Tracker::new(dir.path().join("usage.json"));
        *tracker.book.lock().unwrap() = book.into_inner().unwrap();
        tracker.count("gemini", 1000, now);
        let v = tracker.view(&[("main".into(), "Main".into()), ("sub".into(), "Sub".into())], now);
        assert_eq!(v.accounts.len(), 2, "only Claude's accounts have their limits here");
        assert_eq!(v.days.iter().map(|d| (d.date.as_str(), d.tokens)).collect::<Vec<_>>(), [("2026-12-03", 165 + 3000 + 1000)]);
    }

    #[test]
    fn month_and_heatmap_follow_local_days() {
        let now = ms(2026, 12, 1, 0, 30);
        let cfg = config_with(&[(
            "p/s.jsonl",
            vec![
                line("late", ms(2026, 11, 30, 23, 59), "claude-opus-5-5", 0, 100, 0, 0),
                line("early", ms(2026, 12, 1, 0, 1), "claude-opus-5-5", 0, 7, 0, 0),
                line("old", ms(2026, 6, 1, 12, 0), "claude-opus-5-5", 0, 1000, 0, 0),
            ],
        )]);
        let book = Mutex::new(Book::default());
        scan(&book, &[("main".into(), cfg.path().to_path_buf())], now);
        let v = view_of(&book.lock().unwrap(), &[("main".into(), "Main".into())], now);
        assert_eq!(v[0].month.output, 7, "November's last minute is not December");
        let days = days_of(&book.lock().unwrap(), now);
        let dates: Vec<&str> = days.iter().map(|d| d.date.as_str()).collect();
        assert_eq!(dates, ["2026-11-30", "2026-12-01"], "June is older than the heatmap");
        assert!((days[0].cost - 100.0 * 20.0 / 1e6).abs() < 1e-12);
    }

    #[test]
    fn session_is_the_current_five_hour_window() {
        let now = ms(2026, 12, 3, 12, 0);
        let resets = now + 2 * HOUR_MS; // the window started at 9:00
        let cfg = config_with(&[(
            "p/s.jsonl",
            vec![
                line("before", now - 3 * HOUR_MS - 60_000, "claude-opus-5-5", 0, 1, 0, 0),
                line("inside", now - 3 * HOUR_MS + 60_000, "claude-opus-5-5", 0, 10, 0, 0),
                line("now", now - 1000, "claude-opus-5-5", 0, 100, 0, 0),
            ],
        )]);
        let book = Mutex::new(Book::default());
        scan(&book, &[("main".into(), cfg.path().to_path_buf())], now);
        let accounts = [("main".to_string(), "Main".to_string())];
        // No limits known yet: the last five hours.
        assert_eq!(view_of(&book.lock().unwrap(), &accounts, now)[0].session.output, 111);
        book.lock().unwrap().accounts.get_mut("main").unwrap().limits =
            Some(Limits { five_hour: Some(Window { utilization: 0.5, resets_at: resets }), seven_day: None, seen_at: now });
        let v = view_of(&book.lock().unwrap(), &accounts, now);
        assert_eq!(v[0].session_from, now - 3 * HOUR_MS);
        assert_eq!(v[0].session.output, 110);
        // After the reset, a new window: only what came after it.
        let later = resets + 60_000;
        assert_eq!(view_of(&book.lock().unwrap(), &accounts, later)[0].session.output, 0);
    }

    #[test]
    fn a_passed_limit_reads_zero() {
        let now = ms(2026, 12, 3, 12, 0);
        let info = serde_json::json!({"status":"allowed","resetsAt":(now/1000 + 60),"unifiedWindows":{
            "five_hour":{"utilization":0.53,"resetsAt":(now/1000 + 60),"status":"allowed"},
            "seven_day":{"utilization":0.14,"resetsAt":(now/1000 + 86400),"status":"allowed"}}});
        let l = limits_from(&info, now).unwrap();
        assert_eq!(l.five_hour.as_ref().unwrap().utilization, 0.53);
        assert_eq!(l.five_hour.as_ref().unwrap().resets_at, (now / 1000 + 60) * 1000);
        let later = fresh_limits(&l, now + 120_000);
        assert_eq!(later.five_hour.unwrap().utilization, 0.0);
        assert_eq!(later.seven_day.unwrap().utilization, 0.14);
        assert_eq!(later.seen_at, now, "its age stays");
        let line = serde_json::json!({"type":"rate_limit_event","rate_limit_info":info}).to_string();
        assert_eq!(limits_from_line(&line, now), Some(l));
        assert_eq!(limits_from_line(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#, now), None);
    }

    #[test]
    fn tracker_tells_the_window_only_on_change_and_not_too_often() {
        let d = tempfile::tempdir().unwrap();
        let t = Tracker::new(d.path().join("usage.json"));
        let got = std::sync::Arc::new(Mutex::new(0));
        let g = got.clone();
        t.set_listener(Box::new(move |_| *g.lock().unwrap() += 1));
        let accounts = [("main".to_string(), "Main".to_string())];
        let now = ms(2026, 12, 3, 12, 0);
        assert!(t.publish(&accounts, now, false));
        assert!(!t.publish(&accounts, now + 20_000, false), "nothing changed");
        let l = Limits { five_hour: Some(Window { utilization: 0.2, resets_at: now + HOUR_MS }), seven_day: None, seen_at: now + 21_000 };
        t.on_limits("main", l.clone());
        assert!(t.publish(&accounts, now + 22_000, false), "15 s after the first");
        t.on_limits("main", Limits { seen_at: now + 23_000, ..l.clone() });
        assert!(!t.publish(&accounts, now + 25_000, false), "too soon after the last");
        assert!(t.publish(&accounts, now + 25_000, true), "unless asked");
        assert!(!t.publish(&accounts, now + 50_000, false), "nothing new since");
        assert_eq!(*got.lock().unwrap(), 3);
        assert!(d.path().join("usage.json").is_file(), "saved");
        // An older reading doesn't replace a newer one.
        t.on_limits("main", Limits { seen_at: now, ..l.clone() });
        assert_eq!(t.view(&accounts, now + 51_000).accounts[0].limits.as_ref().unwrap().seen_at, now + 23_000);
    }

    /// Reads this PC's real transcripts (both accounts, Codex) and writes the view to `$USAGE_VIEW_OUT`.
    /// `cargo test real_transcripts -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_transcripts() {
        let s = crate::accounts::Settings::default();
        let mut dirs: Vec<(String, PathBuf)> = s.accounts.iter().map(|a| (a.id.clone(), a.config_path())).collect();
        dirs.push((CODEX.into(), codex_home()));
        let labels: Vec<(String, String)> = s.accounts.iter().map(|a| (a.id.clone(), a.label.clone())).collect();
        let book = Mutex::new(Book::default());
        let t0 = std::time::Instant::now();
        scan(&book, &dirs, crate::threads::now_ms());
        let first = t0.elapsed();
        let t1 = std::time::Instant::now();
        scan(&book, &dirs, crate::threads::now_ms());
        println!("first scan {first:?}, second {:?}", t1.elapsed());
        let v = view_of(&book.lock().unwrap(), &labels, crate::threads::now_ms());
        for a in &v {
            println!("{}: month {:?}
  session {:?}", a.id, a.month, a.session);
        }
        let days = days_of(&book.lock().unwrap(), crate::threads::now_ms());
        println!("{} days, codex {:?}", days.len(), book.lock().unwrap().accounts.get(CODEX).map(|c| &c.days));
        let size = serde_json::to_vec(&*book.lock().unwrap()).unwrap().len();
        println!("book {size} bytes");
        if let Ok(out) = std::env::var("USAGE_VIEW_OUT") {
            std::fs::write(out, serde_json::to_string_pretty(&UsageView { accounts: v, days, ..Default::default() }).unwrap()).unwrap();
        }
    }

    #[test]
    fn refresh_call_is_tiny() {
        let a = probe_args();
        let pair = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].as_str());
        assert_eq!(pair("--model"), Some("haiku"));
        assert_eq!(pair("--max-turns"), Some("1"));
        assert_eq!(pair("--tools"), Some(""));
        assert_eq!(pair("--output-format"), Some("stream-json"));
        assert!(a.contains(&"--no-session-persistence".to_string()) && a.contains(&"--strict-mcp-config".to_string()));
    }
}
