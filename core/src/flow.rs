//! How work moves between chats. The Orchestrator proposes workers on a **card**; the person presses
//! Run; the workers start, wave by wave; each one's end goes to the Evaluator when the card asks
//! for a review, then to the chat that proposed it, as a notice. A **wake** continues a chat at a
//! time: by itself when a usage limit it hit has reset, or when someone asked for it.
//!
//! Everything is looked at again every few seconds (`Core::tick`) from the threads' own state and
//! kept on disk (`cards.json`, `wakes.json`), so a restart in the middle loses nothing.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::catalog::{Access, Provider};
use crate::threads::{Config, Core, Role, SpawnReq, Status, ThreadInfo, iso, now_ms, truncate};

/// A message no person wrote starts with this; the window draws it as a notice.
pub const NOTICE: &str = "[Workstation] ";
/// A worker that stops without a report is given this long to go on by itself.
const QUIET_MS: u64 = 15_000;
/// A limited chat continues this long after its limit resets.
const AFTER_RESET_MS: u64 = 65_000;
pub const GO_ON: &str = "The usage limit has reset. Continue from where you left off, and finish as you were asked to.";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Review {
    /// asked, pass, changes or unverified.
    pub verdict: String,
    pub findings: String,
    pub at: u64,
}

/// One worker of a card.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    pub title: String,
    pub brief: String,
    pub provider: Provider,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Claude only: an account, or none for the one with most room.
    pub account: Option<String>,
    pub access: Access,
    /// The files it owns, from the project's folder.
    pub files: Vec<String>,
    /// Waves start one after another; the workers of one run side by side.
    pub wave: u32,
    /// The thread it became.
    pub thread: Option<u32>,
    pub review: Option<Review>,
    /// How it ended: done, blocked, failed or stopped.
    pub ended: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Card {
    pub id: u32,
    /// The chat that proposed it.
    pub thread: u32,
    pub project: String,
    pub summary: String,
    /// pending, running, done or cancelled.
    pub status: String,
    /// The Evaluator checks each worker's result.
    pub review: bool,
    pub workers: Vec<Plan>,
    pub at: u64,
    /// Proposed in words (a `dispatch` block) rather than with the tool: what it was made from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Why the next wave waits for the person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Wake {
    pub id: u32,
    pub thread: u32,
    pub at: u64,
    pub prompt: String,
    pub why: String,
    /// Threads that must have finished first.
    pub after: Vec<u32>,
    /// Made by itself for a limit.
    pub auto: bool,
}

/// A list kept in a file, each entry with its number.
pub struct Kept<T> {
    file: PathBuf,
    pub list: Mutex<Vec<T>>,
}

impl<T: Serialize + for<'a> Deserialize<'a> + Clone> Kept<T> {
    pub fn open(file: PathBuf) -> Kept<T> {
        let list = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Kept { file, list: Mutex::new(list) }
    }
    pub fn all(&self) -> Vec<T> {
        self.list.lock().unwrap().clone()
    }
    /// Changes the list and writes it.
    pub fn change<R>(&self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
        let mut list = self.list.lock().unwrap();
        let r = f(&mut list);
        let tmp = self.file.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(&*list).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
        r
    }
}

fn text(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// A worker as a model or the window wrote it, made whole: the provider follows from the model
/// when it is not named, and what does not fit the provider is dropped.
pub fn plan(v: &Value) -> anyhow::Result<Plan> {
    let brief = text(v, "brief").or_else(|| text(v, "task")).ok_or_else(|| anyhow::anyhow!("every worker needs a brief"))?;
    let model = text(v, "model").filter(|m| m != "default");
    let provider = match text(v, "provider") {
        Some(p) => Provider::parse(&p).ok_or_else(|| anyhow::anyhow!("the provider is claude, codex or gemini, not '{p}'"))?,
        None => model.as_deref().and_then(Provider::of_model).unwrap_or_default(),
    };
    let access = text(v, "access").or_else(|| text(v, "sandbox"));
    let access = match access {
        Some(a) => Access::parse(&a).ok_or_else(|| anyhow::anyhow!("access is full, write or read, not '{a}'"))?,
        None if provider.is_claude() => Access::Full,
        None => Access::Write,
    };
    Ok(Plan {
        title: truncate(&text(v, "title").unwrap_or_else(|| brief.lines().next().unwrap_or("Worker").to_string()), 60),
        brief,
        provider,
        model,
        effort: text(v, "effort"),
        account: text(v, "account").filter(|a| provider.is_claude() && a != "auto"),
        // Claude Code has no in-between: it plans, or it works.
        access: if provider.is_claude() && access == Access::Write { Access::Full } else { access },
        files: v["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).filter(|f| !f.is_empty()).collect(),
        wave: v["wave"].as_u64().unwrap_or(1).clamp(1, 20) as u32,
        ..Default::default()
    })
}

/// The first `dispatch` block in a reply (how a model without the tool proposes workers) and what
/// follows it.
fn block(said: &str) -> Option<(&str, &str)> {
    let body = &said[said.find(BLOCK)? + BLOCK.len()..];
    let to = body.find("```")?;
    Some((body[..to].trim(), &body[to + 3..]))
}

pub const BLOCK: &str = "```dispatch";

/// What a block's card is found by: the thread and FNV-1a of its text (`dispatch.ts` works out the same).
pub fn block_key(thread: u32, body: &str) -> String {
    let h = body.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    format!("{thread}:{h:08x}")
}

impl Core {
    /// Takes a card on: from the tool, or from a block in a reply (`key`).
    pub fn propose(&self, from: u32, args: &Value, key: Option<String>) -> anyhow::Result<Card> {
        let t = self.get(from).ok_or_else(|| anyhow::anyhow!("no thread {from}"))?;
        let workers = args["workers"].as_array().filter(|w| !w.is_empty()).ok_or_else(|| anyhow::anyhow!("workers must list at least one worker"))?;
        let workers = workers.iter().map(plan).collect::<anyhow::Result<Vec<_>>>()?;
        let accounts = self.settings();
        if let Some(a) = workers.iter().filter_map(|w| w.account.as_ref()).find(|a| accounts.account(a).is_none()) {
            anyhow::bail!("no account '{a}'");
        }
        let card = self.cards.change(|l| {
            let card = Card {
                id: l.iter().map(|c| c.id).max().unwrap_or(0) + 1,
                thread: from,
                project: t.project.clone().unwrap_or(t.cwd.clone()),
                summary: text(args, "summary").unwrap_or_default(),
                status: "pending".into(),
                review: args["review"].as_bool().unwrap_or(true),
                workers,
                at: now_ms(),
                key,
                held: None,
            };
            l.push(card.clone());
            // The last few hundred: what a conversation still shows.
            let over = l.len().saturating_sub(400);
            l.drain(..over);
            card
        });
        self.tell_card(&card);
        Ok(card)
    }

    fn tell_card(&self, card: &Card) {
        self.emit("cards", json!([card]));
    }

    pub fn card(&self, id: u32) -> Option<Card> {
        self.cards.list.lock().unwrap().iter().find(|c| c.id == id).cloned()
    }

    fn change_card(&self, id: u32, f: impl FnOnce(&mut Card)) -> Option<Card> {
        let card = self.cards.change(|l| {
            let c = l.iter_mut().find(|c| c.id == id)?;
            f(c);
            Some(c.clone())
        })?;
        self.tell_card(&card);
        Some(card)
    }

    /// The person's changes to a card that waits: its workers, the review.
    pub fn edit_card(&self, id: u32, workers: Option<&Value>, review: Option<bool>) -> anyhow::Result<()> {
        let workers = workers.and_then(Value::as_array).map(|w| w.iter().map(plan).collect::<anyhow::Result<Vec<_>>>()).transpose()?;
        if self.card(id).is_none_or(|c| c.status != "pending") {
            anyhow::bail!("this card is no longer waiting");
        }
        self.change_card(id, |c| {
            if let Some(w) = workers {
                c.workers = w;
            }
            c.review = review.unwrap_or(c.review);
            if c.workers.is_empty() {
                c.status = "cancelled".into();
            }
        });
        Ok(())
    }

    pub fn cancel_card(&self, id: u32) -> anyhow::Result<()> {
        let card = self.card(id).ok_or_else(|| anyhow::anyhow!("no card {id}"))?;
        for t in card.workers.iter().filter(|w| w.ended.is_none()).filter_map(|w| w.thread) {
            // Not to be told about later as something that stopped by itself.
            self.touch(t, |i| i.told_at = now_ms().max(i.prompt_at));
            self.stop(t);
        }
        self.change_card(id, |c| {
            c.status = "cancelled".into();
            c.held = None;
        });
        Ok(())
    }

    /// Run: the first wave starts (of a card that waits for the person, the next one).
    pub fn run_card(&self, id: u32) -> anyhow::Result<()> {
        let card = self.card(id).ok_or_else(|| anyhow::anyhow!("no card {id}"))?;
        if card.status != "pending" && card.held.is_none() {
            anyhow::bail!("this card has already been run");
        }
        self.change_card(id, |c| {
            c.status = "running".into();
            c.held = None;
        });
        self.start_wave(id);
        Ok(())
    }

    /// Starts the next workers that have not run yet: all of the lowest wave.
    fn start_wave(&self, id: u32) {
        let Some(card) = self.card(id) else { return };
        let waits = |w: &Plan| w.thread.is_none() && w.error.is_none();
        let Some(wave) = card.workers.iter().filter(|w| waits(w)).map(|w| w.wave).min() else { return };
        for (n, w) in card.workers.iter().enumerate().filter(|(_, w)| w.wave == wave && waits(w)) {
            let started = self.start_worker(&card, w);
            self.change_card(id, |c| match &started {
                Ok(t) => c.workers[n].thread = Some(*t),
                Err(e) => {
                    c.workers[n].error = Some(e.to_string());
                    c.workers[n].ended = Some("failed".into());
                }
            });
        }
    }

    fn start_worker(&self, card: &Card, w: &Plan) -> anyhow::Result<u32> {
        let mut task = w.brief.clone();
        if !w.files.is_empty() {
            task.push_str(&format!("\n\nYour files: {}. Others may be working on the rest of the folder now: leave it as it is, and say in your report what should change there.", w.files.join(", ")));
        }
        let account = match (&w.account, w.provider) {
            (_, Provider::Codex | Provider::Gemini) => String::new(),
            (Some(a), _) => a.clone(),
            (None, _) => self.pick_account()?,
        };
        self.spawn(SpawnReq {
            role: Some(Role::Worker),
            provider: Some(w.provider),
            account,
            parent: Some(card.thread),
            card: Some(card.id),
            title: Some(w.title.clone()),
            task: Some(task),
            cwd: Some(card.project.clone()),
            config: Config { model: w.model.clone(), effort: w.effort.clone(), access: Some(w.access) },
            ..Default::default()
        })
    }

    /// The `dispatch` blocks of a reply become cards, once each; the window finds each block's card
    /// by its key. Only an Orchestrator proposes. One that can't be read goes back to its writer.
    pub fn read_blocks(&self, id: u32, said: &str) {
        if self.get(id).is_none_or(|t| t.role != Role::Orchestrator) {
            return;
        }
        let mut rest = said;
        while let Some((body, after)) = block(rest) {
            rest = after;
            let key = block_key(id, body);
            if self.cards.list.lock().unwrap().iter().any(|c| c.key.as_deref() == Some(&key)) {
                continue;
            }
            let made = serde_json::from_str::<Value>(body).map_err(anyhow::Error::from).and_then(|args| self.propose(id, &args, Some(key)));
            if let Err(e) = made {
                self.notify(id, &format!("Your dispatch block could not be read ({e}). Write it again, as one JSON object."));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Endings.

    /// Looks at what ended, what is due and what waits. Called every few seconds.
    pub fn tick(&self) {
        let now = now_ms();
        self.expire_limits(now);
        self.limits(now);
        self.endings(now);
        self.wakes_due(now);
    }

    fn endings(&self, now: u64) {
        for t in self.list() {
            let Some(parent) = t.parent.filter(|_| t.role == Role::Worker) else { continue };
            let Some(how) = ended(&t, now) else { continue };
            self.touch(t.id, |i| i.told_at = now.max(i.prompt_at));
            let at = t.card.and_then(|c| self.card(c)).and_then(|c| c.workers.iter().position(|w| w.thread == Some(t.id)).map(|n| (c, n)));
            // Gemini has no way to report: its last words are the report.
            let how = if how == "stopped" && t.provider == Provider::Gemini && t.status == Status::Idle { "done" } else { how };
            if let Some((card, n)) = &at {
                self.change_card(card.id, |c| c.workers[*n].ended = Some(how.into()));
                if card.review && how == "done" && self.ask_review(card, *n, &t).is_ok() {
                    self.change_card(card.id, |c| c.workers[*n].review = Some(Review { verdict: "asked".into(), at: now, ..Default::default() }));
                    continue;
                }
            }
            self.notify(parent, &self.ending_text(&t, how, None));
            if let Some((card, _)) = at {
                self.advance(card.id);
            }
        }
        self.reviews_left(now);
    }

    fn ending_text(&self, t: &ThreadInfo, how: &str, review: Option<&Review>) -> String {
        let said = match &t.report {
            Some(r) if r.at >= t.prompt_at => [Some(r.summary.clone()), r.details.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n\n"),
            _ => self.last_words(t.id).unwrap_or_else(|| "(it said nothing)".into()),
        };
        let what = match how {
            "done" => "is done",
            "blocked" => "is blocked and needs a decision",
            "failed" => "failed",
            _ => "stopped without a report",
        };
        let review = match review {
            Some(r) if r.verdict == "pass" => format!("\n\nThe Evaluator passed it:\n{}", r.findings),
            Some(r) if r.verdict == "changes" => format!("\n\nThe Evaluator asks for changes:\n{}", r.findings),
            Some(r) => format!("\n\nThe Evaluator could not confirm it:\n{}", r.findings),
            None => String::new(),
        };
        format!("Thread #{} \"{}\" {what}.\n\n{}{}", t.number, t.title, truncate(&said, 8000), truncate(&review, 6000))
    }

    /// Tells a chat something that happened; it goes on with it at once, or after its turn.
    pub fn notify(&self, id: u32, what: &str) {
        let Some(t) = self.get(id) else { return };
        if t.archived {
            return;
        }
        if let Err(e) = self.send(id, &format!("{NOTICE}{what}")) {
            eprintln!("notice to thread {id}: {e}");
        }
    }

    fn ask_review(&self, card: &Card, n: usize, t: &ThreadInfo) -> anyhow::Result<()> {
        let w = &card.workers[n];
        let message = format!(
            "{NOTICE}Review Thread #{} \"{}\" (thread_id {}).\n\nWhat it was asked:\n{}\n\nWhat it says it did:\n{}\n\nCheck the work itself, then call `verdict` for thread_id {}.",
            t.number,
            t.title,
            t.id,
            truncate(&w.brief, 8000),
            truncate(&self.ending_text(t, "done", None), 8000),
            t.id
        );
        let id = match self.seat(Role::Evaluator, &card.project) {
            Some(id) => id,
            None => self.open_seat(Role::Evaluator, &card.project)?,
        };
        self.send(id, &message)
    }

    /// The Evaluator's word on a worker (its `verdict` tool).
    pub fn verdict(&self, thread: u32, verdict: &str, findings: &str) -> anyhow::Result<()> {
        if !["pass", "changes", "unverified"].contains(&verdict) {
            anyhow::bail!("verdict must be pass, changes or unverified, not '{verdict}'");
        }
        let t = self.get(thread).ok_or_else(|| anyhow::anyhow!("no thread {thread}"))?;
        let review = Review { verdict: verdict.into(), findings: findings.into(), at: now_ms() };
        let card = t.card.and_then(|c| self.change_card(c, |c| {
            if let Some(w) = c.workers.iter_mut().find(|w| w.thread == Some(thread)) {
                w.review = Some(review.clone());
            }
        }));
        if let Some(parent) = t.parent {
            self.notify(parent, &self.ending_text(&t, "done", Some(&review)));
        }
        if let Some(c) = card {
            self.advance(c.id);
        }
        Ok(())
    }

    /// Reviews the Evaluator ended its turn on without a verdict: its last words stand for one.
    fn reviews_left(&self, now: u64) {
        for card in self.cards.all().into_iter().filter(|c| c.status == "running") {
            for w in card.workers.iter().filter(|w| w.review.as_ref().is_some_and(|r| r.verdict == "asked")) {
                let (Some(thread), Some(asked)) = (w.thread, w.review.as_ref().map(|r| r.at)) else { continue };
                let seat = self.seat(Role::Evaluator, &card.project).and_then(|id| self.get(id));
                let over = seat.as_ref().is_none_or(|s| !s.busy && s.status != Status::Limited && s.status_at > asked && now.saturating_sub(s.status_at) > QUIET_MS);
                if over && now.saturating_sub(asked) > QUIET_MS {
                    let said = seat.and_then(|s| self.last_words(s.id)).unwrap_or_else(|| "It gave no verdict.".into());
                    let _ = self.verdict(thread, "unverified", &said);
                }
            }
        }
    }

    /// The next wave, when everything before it went well; else it waits for the person.
    fn advance(&self, id: u32) {
        let Some(card) = self.card(id).filter(|c| c.status == "running" && c.held.is_none()) else { return };
        let begun: Vec<&Plan> = card.workers.iter().filter(|w| w.thread.is_some() || w.error.is_some()).collect();
        let open = |w: &&Plan| w.ended.is_none() || w.review.as_ref().is_some_and(|r| r.verdict == "asked");
        if begun.iter().any(|w| open(&w)) {
            return;
        }
        let left = card.workers.len() - begun.len();
        if left == 0 {
            self.change_card(id, |c| c.status = "done".into());
            return;
        }
        let bad: Vec<&str> = begun
            .iter()
            .filter(|w| w.ended.as_deref() != Some("done") || w.review.as_ref().is_some_and(|r| r.verdict == "changes"))
            .map(|w| w.title.as_str())
            .collect();
        if bad.is_empty() {
            self.start_wave(id);
            return;
        }
        let why = format!("{} did not finish as asked", bad.join(", "));
        self.change_card(id, |c| c.held = Some(why.clone()));
        self.notify(card.thread, &format!("The next wave of card {id} waits: {why}. The person can start it anyway on the card."));
    }

    // -----------------------------------------------------------------------------------------
    // Limits and wakes.

    /// A chat that hit its account's limit goes on by itself: a worker on the other account when
    /// the settings say so and it has room, everything else when the limit resets.
    fn limits(&self, now: u64) {
        let s = self.settings();
        if !s.resume_after_limit {
            return;
        }
        for t in self.list() {
            if t.archived || t.status != Status::Limited || !t.busy_before_limit {
                continue;
            }
            let known = self.wakes.list.lock().unwrap().iter().any(|w| w.thread == t.id);
            if known {
                continue;
            }
            if s.move_when_limited && t.role == Role::Worker && t.provider.is_claude() && t.origin.is_none() {
                let to = s.other_account(&t.account).map(|a| a.id.clone()).filter(|a| self.has_room(a));
                if let Some(to) = to {
                    if self.move_to(t.id, &to).is_ok() && self.send(t.id, "You were moved to the other account because this one hit its limit. Continue from where you left off, and finish as you were asked to.").is_ok() {
                        continue;
                    }
                }
            }
            let resets = t.limit.as_ref().map_or(now + crate::threads::LIMIT_GUESS_MS, |l| l.resets());
            self.add_wake(Wake { thread: t.id, at: resets.max(now) + AFTER_RESET_MS, prompt: GO_ON.into(), why: "its usage limit resets".into(), auto: true, ..Default::default() });
        }
    }

    /// An account below its limits with a good part of the 5-hour window left.
    pub fn has_room(&self, account: &str) -> bool {
        let v = self.usage_view();
        let Some(l) = v.accounts.iter().find(|a| a.id == account).map(|a| a.limits.clone()) else { return false };
        let used = |w: Option<&crate::usage::Window>| w.map_or(0.0, |w| w.utilization);
        l.is_none_or(|l| used(l.five_hour.as_ref()) < 0.85 && used(l.seven_day.as_ref()) < 0.98)
    }

    /// Sets a wake; a chat has one at a time, so an earlier one is replaced.
    pub fn add_wake(&self, mut w: Wake) -> Wake {
        let all = self.wakes.change(|l| {
            w.id = l.iter().map(|w| w.id).max().unwrap_or(0) + 1;
            l.retain(|o| o.thread != w.thread);
            l.push(w.clone());
            l.clone()
        });
        self.emit("wakes", json!(all));
        w
    }

    pub fn cancel_wake(&self, thread: u32) {
        let (had, all) = self.wakes.change(|l| {
            let n = l.len();
            l.retain(|w| w.thread != thread);
            (l.len() != n, l.clone())
        });
        if had {
            self.emit("wakes", json!(all));
        }
    }

    fn wakes_due(&self, now: u64) {
        for w in self.wakes.all() {
            let Some(t) = self.get(w.thread).filter(|t| !t.archived) else {
                self.cancel_wake(w.thread);
                continue;
            };
            if w.at > now || w.after.iter().any(|id| self.get(*id).is_some_and(|d| d.busy || d.status == Status::Limited)) {
                continue;
            }
            // It went on by other means, or the person did it.
            if t.busy || (w.auto && t.status != Status::Limited && t.limit.is_none()) {
                self.cancel_wake(w.thread);
                continue;
            }
            self.cancel_wake(w.thread);
            if let Err(e) = self.send(w.thread, &w.prompt) {
                eprintln!("wake of thread {}: {e}", w.thread);
            }
        }
    }

    /// The wakes, for a model: times it can read.
    pub fn wakes_text(&self) -> Value {
        self.wakes.all().iter().map(|w| json!({ "thread_id": w.thread, "at": iso(w.at), "why": w.why, "after": w.after, "prompt": w.prompt })).collect()
    }
}

/// How a worker's latest work ended, once it is sure; None while it may still go on, waits for the
/// person or for a limit, or was already told.
fn ended(t: &ThreadInfo, now: u64) -> Option<&'static str> {
    if t.busy || t.prompt_at == 0 || t.told_at >= t.prompt_at {
        return None;
    }
    if let Some(r) = t.report.as_ref().filter(|r| r.at >= t.prompt_at) {
        return Some(match r.status.as_str() {
            "blocked" => "blocked",
            "failed" => "failed",
            _ => "done",
        });
    }
    let quiet = now.saturating_sub(t.status_at.max(t.activity_at)) > QUIET_MS;
    (matches!(t.status, Status::Idle | Status::Exited) && t.background == 0 && quiet).then_some("stopped")
}

/// Open the stores of a data folder.
pub fn open(dir: &Path) -> (Kept<Card>, Kept<Wake>) {
    (Kept::open(dir.join("cards.json")), Kept::open(dir.join("wakes.json")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ProcEvent;
    use crate::threads::testing;

    fn seat(core: &Core, dir: &Path) -> u32 {
        core.open_seat(Role::Orchestrator, &dir.to_string_lossy()).unwrap()
    }

    fn two_waves() -> Value {
        json!({ "summary": "Split it", "review": false, "workers": [
            { "title": "Parser", "brief": "Write the parser", "model": "sonnet", "effort": "high", "account": "sub", "files": ["a.rs"] },
            { "title": "Docs", "brief": "Write the docs", "model": "gpt-6.2-sol", "account": "main", "wave": 2 },
        ] })
    }

    #[test]
    fn a_plan_is_made_whole_for_its_provider() {
        let p = plan(&json!({ "brief": "Do it\nmore", "model": "gpt-6.2-sol", "account": "main" })).unwrap();
        assert_eq!((p.provider, p.title.as_str(), p.account, p.access), (Provider::Codex, "Do it", None, Access::Write), "Codex has no accounts here");
        let p = plan(&json!({ "brief": "x", "sandbox": "workspace-write", "account": "auto" })).unwrap();
        assert_eq!((p.provider, p.access, p.account, p.wave), (Provider::Claude, Access::Full, None, 1));
        assert!(plan(&json!({ "title": "x" })).is_err());
        assert!(plan(&json!({ "brief": "x", "provider": "nope" })).is_err());
    }

    #[test]
    fn nothing_starts_before_run_then_the_waves_follow_each_other_and_the_proposer_is_told() {
        let (core, spawner, d) = testing::core();
        let o = seat(&core, d.path());
        let card = core.propose(o, &two_waves(), None).unwrap();
        let count = || spawner.launched.lock().unwrap().len();
        let before = count();
        core.tick();
        assert_eq!(count(), before, "a card waits for the person");
        core.run_card(card.id).unwrap();
        assert!(core.run_card(card.id).is_err(), "once");
        assert_eq!(count(), before + 1, "the first wave only");
        let first = core.card(card.id).unwrap().workers[0].thread.unwrap();
        let t = core.get(first).unwrap();
        assert_eq!((t.account.as_str(), t.parent, t.card, t.model.as_deref()), ("sub", Some(o), Some(card.id), Some("sonnet")));
        let (_, p) = spawner.last();
        assert!(p.sent.lock().unwrap()[0].contains("Your files: a.rs"));
        core.report(first, "done", "Parsed.", None).unwrap();
        p.emit(ProcEvent::TurnEnded { error: false });
        core.tick();
        let c = core.card(card.id).unwrap();
        assert_eq!((c.workers[0].ended.as_deref(), c.status.as_str()), (Some("done"), "running"));
        let second = core.get(c.workers[1].thread.expect("the second wave started")).unwrap();
        assert_eq!((second.provider, second.account.as_str()), (Provider::Codex, ""));
        let told = spawner.of(o).sent.lock().unwrap().clone();
        assert!(told.iter().any(|m| m.starts_with(NOTICE) && m.contains("is done") && m.contains("Parsed.")), "{told:?}");
        core.tick();
        assert_eq!(spawner.of(o).sent.lock().unwrap().len(), told.len(), "told once");
        core.report(second.id, "done", "Written.", None).unwrap();
        core.tick();
        assert_eq!(core.card(card.id).unwrap().status, "done");
    }

    #[test]
    fn a_wave_waits_for_the_person_when_the_one_before_did_not_go_well() {
        let (core, _s, d) = testing::core();
        let o = seat(&core, d.path());
        let card = core.propose(o, &two_waves(), None).unwrap();
        core.run_card(card.id).unwrap();
        let first = core.card(card.id).unwrap().workers[0].thread.unwrap();
        core.report(first, "blocked", "Which format?", None).unwrap();
        core.tick();
        let c = core.card(card.id).unwrap();
        assert!(c.held.as_ref().unwrap().contains("Parser") && c.workers[1].thread.is_none());
        core.run_card(card.id).unwrap();
        assert!(core.card(card.id).unwrap().workers[1].thread.is_some(), "started anyway by the person");
    }

    #[test]
    fn a_reviewed_worker_goes_to_the_evaluator_first() {
        let (core, spawner, d) = testing::core();
        let o = seat(&core, d.path());
        let mut args = two_waves();
        args["review"] = true.into();
        args["workers"].as_array_mut().unwrap().pop();
        let card = core.propose(o, &args, None).unwrap();
        core.run_card(card.id).unwrap();
        let w = core.card(card.id).unwrap().workers[0].thread.unwrap();
        core.report(w, "done", "Parsed.", None).unwrap();
        core.tick();
        let e = core.seat(Role::Evaluator, &d.path().to_string_lossy()).expect("the Evaluator's chat opened");
        assert!(spawner.of(e).sent.lock().unwrap()[0].contains("Write the parser"));
        assert!(spawner.of(o).sent.lock().unwrap().is_empty(), "nothing to the Orchestrator yet");
        assert!(core.verdict(w, "maybe", "").is_err());
        core.verdict(w, "changes", "No tests.").unwrap();
        let told = spawner.of(o).sent.lock().unwrap().clone();
        assert!(told[0].contains("asks for changes") && told[0].contains("No tests."));
        assert_eq!(core.card(card.id).unwrap().status, "done");
    }

    #[test]
    fn a_limited_chat_wakes_after_the_reset_and_only_if_it_was_working() {
        let (core, spawner, d) = testing::core();
        let id = seat(&core, d.path());
        core.send(id, "go").unwrap();
        let p = spawner.of(id);
        p.emit(ProcEvent::Limited { resets_at: Some(now_ms() + 60_000) });
        core.tick();
        let w = core.wakes.all();
        assert_eq!((w.len(), w[0].thread, w[0].auto), (1, id, true));
        assert!(w[0].at > now_ms() + 100_000);
        core.tick();
        assert_eq!(core.wakes.all().len(), 1, "one per chat");
        let sent = p.sent.lock().unwrap().len();
        core.wakes_due(w[0].at + 1);
        assert_eq!(p.sent.lock().unwrap().len(), sent + 1);
        assert!(p.sent.lock().unwrap().last().unwrap().contains("Continue from where you left off"));
        assert!(core.wakes.all().is_empty());
    }

    #[test]
    fn a_dispatch_block_in_a_reply_becomes_one_card() {
        let (core, spawner, d) = testing::core();
        let o = seat(&core, d.path());
        let said = "Here is the split.\n```dispatch\n{\"summary\":\"s\",\"workers\":[{\"brief\":\"b\"}]}\n```\nPress Run.";
        core.read_blocks(o, said);
        core.read_blocks(o, said);
        let cards = core.cards.all();
        assert_eq!(cards.len(), 1, "read again, the same card");
        assert_eq!(cards[0].key.as_deref(), Some(block_key(o, "{\"summary\":\"s\",\"workers\":[{\"brief\":\"b\"}]}").as_str()));
        assert_eq!(block_key(7, "abc"), "7:1a47e90b", "the window's sum is the same");
        core.read_blocks(o, "```dispatch\nnope\n```");
        assert!(spawner.of(o).sent.lock().unwrap()[0].contains("could not be read"));
        let w = core.spawn(SpawnReq { account: "main".into(), task: Some("t".into()), ..Default::default() }).unwrap();
        core.read_blocks(w, "```dispatch\n{\"workers\":[{\"brief\":\"other\"}]}\n```");
        assert_eq!(core.cards.all().len(), 1, "a worker proposes nothing");
    }

    #[test]
    fn cards_and_wakes_are_read_back() {
        let (core, _s, d) = testing::core();
        let o = seat(&core, d.path());
        core.propose(o, &two_waves(), None).unwrap();
        core.add_wake(Wake { thread: o, at: 5, ..Default::default() });
        let (cards, wakes) = open(d.path());
        assert_eq!((cards.all()[0].workers.len(), wakes.all()[0].thread), (2, o));
    }
}
