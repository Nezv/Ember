//! What a chat can do in Workstation. Two things: its own part (show pictures; a worker reports), and, for a
//! project's Orchestrator, the project's threads. This is the whole set, and every word of it is in the chat from
//! its first message, so it is kept small: seven tools for an Orchestrator, two for a worker, one for the rest.
//! Which of Claude Code's own tools a chat has is `claude_tools`.
//!
//! An Orchestrator sees and changes **its own project's** threads only, by the number the person sees (`#200`), under
//! the divisions the person sees. (The outside door for scripts is another list: `mcp.rs`.)

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::catalog::Access;
use crate::divisions::{self, Division};
use crate::flow::{GO_ON, Wake};
use crate::threads::{Config, Core, Role, State, Status, ThreadInfo, iso, now_ms, state_of, truncate};

/// The name the tools come under: `mcp__threads__list_threads`.
pub const SERVER: &str = "threads";

/// Claude Code's own tools a chat gets. Its other thirty (subagents, workflows, schedules, skills, task lists, look-ups
/// …) cost every chat 20 thousand tokens and went unused; a thread of its own does what a subagent would.
pub fn claude_tools(role: Role, access: Access) -> String {
    let mut list = vec!["Bash", "Read", "Edit", "Write", "Grep", "WebSearch", "WebFetch", "TaskStop"];
    // A worker's question would wait for someone who is not looking: it reports `blocked` instead.
    if role != Role::Worker {
        list.push("AskUserQuestion");
    }
    // How a chat that may only plan asks to start.
    if access == Access::Read {
        list.push("ExitPlanMode");
    }
    list.join(",")
}

fn numbers(what: &str) -> Value {
    json!({ "type": "array", "minItems": 1, "items": { "type": "integer" }, "description": what })
}

fn tool(name: &str, about: &str, properties: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": about, "inputSchema": { "type": "object", "properties": properties, "required": required } })
}

pub fn list(core: &Core, t: &ThreadInfo) -> Vec<Value> {
    let show = tool(
        "show_images",
        "Show the person pictures, large, in the chat. Use it for whatever you made or changed that they should look at, and when they ask to see something. (Reading a picture shows them only a thumbnail.)",
        json!({
            "images": { "type": "array", "minItems": 1, "maxItems": crate::images::MOST, "items": { "type": "object", "properties": {
                "path": { "type": "string", "description": "png, jpg, gif, webp, bmp or svg; absolute or from your folder." },
                "caption": { "type": "string", "description": "What to look at, in a few words." }
            }, "required": ["path"] } },
            "title": { "type": "string" }
        }),
        &["images"],
    );
    match t.role {
        Role::Manual | Role::Evaluator => vec![show],
        Role::Worker => vec![
            show,
            tool(
                "report_result",
                "Your report, once, when you are finished or stuck; then stop. done: complete and checked. blocked: you need a decision or something you cannot get. failed: it cannot be done.",
                json!({
                    "status": { "type": "string", "enum": ["done", "blocked", "failed"] },
                    "summary": { "type": "string", "description": "A few lines, read first: what you changed, how you checked it, what is left." },
                    "details": { "type": "string", "description": "Longer notes, if any." }
                }),
                &["status", "summary"],
            ),
        ],
        Role::Orchestrator => orchestrators(core, show),
    }
}

fn orchestrators(core: &Core, show: Value) -> Vec<Value> {
    let number = json!({ "type": "integer", "description": "Its #number." });
    let effort = json!({ "type": "string", "enum": crate::threads::EFFORTS });
    let section = "Where it belongs in the reports: a section, `D01 S01`, or a division, `D01`.";
    vec![
        tool(
            "list_threads",
            "The project's threads as the person sees them at the left: by division (`No division` for the rest), with their #number, name, state and last activity; also how much of each account's limits is used. Ended and archived ones (the person's `History`) are only counted unless you ask for them.",
            json!({
                "division": { "type": "string", "description": "Only this one: `D01`, or `none` for No division." },
                "history": { "type": "boolean", "description": "Also the ended and archived ones. Default false." }
            }),
            &[],
        ),
        tool(
            "read_thread",
            "One thread: its state, its report, and the last thing it said, or the last lines of its conversation.",
            json!({ "thread": number, "lines": { "type": "integer", "description": "This many last lines of the conversation (up to 400) instead of the last message." } }),
            &["thread"],
        ),
        tool(
            "start_threads",
            "Start threads that work in the project's folder, each a chat of its own. They start at once, and you are told when each one ends: do not wait or look in between.",
            json!({
                "summary": { "type": "string", "description": "What they do together, in a line." },
                "threads": { "type": "array", "minItems": 1, "items": { "type": "object", "properties": {
                    "title": { "type": "string", "description": "A short name in plain words, no ids." },
                    "brief": { "type": "string", "description": "The whole task: goal, files, limits, how to check it. The thread sees nothing else." },
                    "section": { "type": "string", "description": section },
                    "model": { "type": "string", "description": format!("One of: {}. Default: {}.", models_line(core), crate::catalog::WORKER_MODEL) },
                    "effort": { "type": "string", "description": "low, medium, high, xhigh or max. Default: the person's last choice." },
                    "account": { "type": "string", "description": "Claude only, when the person names one. Default: the one with most room." },
                    "access": { "type": "string", "enum": ["full", "write", "read"], "description": "Default: full." },
                    "files": { "type": "array", "items": { "type": "string" }, "description": "The files it owns, when others work beside it." },
                    "wave": { "type": "integer", "description": "2 starts by itself when all of 1 went well, and so on. Default 1." }
                }, "required": ["title", "brief"] } },
                "ask": { "type": "boolean", "description": "true: only put them on a card, and the person starts them with Run. For when they want to look first. Default false." }
            }),
            &["threads"],
        ),
        tool(
            "send_to_thread",
            "Write to a thread: a follow-up, a correction, an answer. It wakes one that ended, and waits for the turn of one at work. With `at` or `after` it is sent then, by itself.",
            json!({
                "thread": number,
                "message": { "type": "string", "description": "Default, with `at` or `after`: to go on from where it was." },
                "at": { "type": "string", "description": "A time with its offset: 2026-12-22T15:30:00-03:00." },
                "after": { "type": "array", "items": { "type": "integer" }, "description": "The #numbers that must have finished first." }
            }),
            &["thread"],
        ),
        tool(
            "change_threads",
            "Change threads of the project: put them in a division, rename, stop, archive or unarchive them, change what they run on, or take back a message that was to be sent later (`unschedule`).",
            json!({
                "threads": numbers("Their #numbers."),
                "do": { "type": "string", "enum": ["stop", "archive", "unarchive", "unschedule"] },
                "section": { "type": "string", "description": format!("{section} `none` takes them out.") },
                "title": { "type": "string", "description": "A new name, for one thread." },
                "model": { "type": "string" },
                "effort": effort,
                "account": { "type": "string", "description": "Move Claude threads to this account." }
            }),
            &["threads"],
        ),
        tool(
            "delete_threads",
            "Delete threads from the project for good: they leave the list and History. Only when the person asks to delete them; to put them away, archive. One at work is left alone: stop it first.",
            json!({ "threads": numbers("Their #numbers, from list_threads (with history: true for the ended ones).") }),
            &["threads"],
        ),
        show,
    ]
}

/// Every provider's models by id.
fn models_line(core: &Core) -> String {
    let v = core.catalog.view(&core.settings());
    let per = v["providers"].as_array().into_iter().flatten().filter(|p| p["found"] == true).map(|p| {
        let ids: Vec<&str> = p["models"].as_array().into_iter().flatten().filter(|m| m["older"] != true).filter_map(|m| m["id"].as_str()).collect();
        format!("{} ({})", ids.join(", "), p["id"].as_str().unwrap_or_default())
    });
    per.collect::<Vec<_>>().join("; ")
}

pub async fn call(core: &Arc<Core>, t: &ThreadInfo, name: &str, args: &Value) -> anyhow::Result<String> {
    // A thread by its key has no project worked out yet.
    let t = &core.get(t.id).ok_or_else(|| anyhow::anyhow!("this chat was closed"))?;
    if !list(core, t).iter().any(|x| x["name"] == name) {
        anyhow::bail!("unknown tool '{name}'");
    }
    match name {
        "show_images" => core.show_images(t.id, args),
        "report_result" => {
            core.report(t.id, text(args, "status").unwrap_or_default(), text(args, "summary").unwrap_or_default(), text(args, "details").map(String::from))?;
            Ok("Reported. Stop here unless you are sent more.".into())
        }
        "list_threads" => threads(core, t, args),
        "read_thread" => read(core, t, args),
        "start_threads" => start(core, t, args),
        "send_to_thread" => send(core, t, args),
        "change_threads" => change(core, t, args),
        "delete_threads" => delete(core, t, args),
        _ => anyhow::bail!("unknown tool '{name}'"),
    }
}

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().map(str::trim).filter(|v| !v.is_empty())
}

fn root(t: &ThreadInfo) -> &str {
    t.project.as_deref().unwrap_or(&t.cwd)
}

fn name_of(path: &str) -> &str {
    path.split(['/', '\\']).rfind(|p| !p.is_empty()).unwrap_or("this project")
}

/// The threads of the caller's project, as the window lists them: its two seats have their own place.
fn mine(core: &Core, t: &ThreadInfo) -> Vec<ThreadInfo> {
    let here = crate::inherit::norm(root(t));
    core.list().into_iter().filter(|x| !matches!(x.role, Role::Orchestrator | Role::Evaluator) && crate::inherit::norm(root(x)) == here).collect()
}

/// The threads named, all of them the caller's own.
fn named(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<Vec<ThreadInfo>> {
    let asked: Vec<u64> = args["threads"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
    if asked.is_empty() {
        anyhow::bail!("threads must list their #numbers");
    }
    let all = mine(core, t);
    let (mut found, mut missing) = (vec![], vec![]);
    for n in asked {
        match all.iter().find(|x| u64::from(x.number) == n) {
            Some(x) if !found.iter().any(|f: &ThreadInfo| f.id == x.id) => found.push(x.clone()),
            Some(_) => {}
            None => missing.push(format!("#{n}")),
        }
    }
    if !missing.is_empty() {
        anyhow::bail!("{} has no thread {}; nothing was changed. list_threads shows them (with history: true the ended ones too)", name_of(root(t)), missing.join(", "));
    }
    Ok(found)
}

fn one(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<ThreadInfo> {
    let n = args["thread"].as_u64().ok_or_else(|| anyhow::anyhow!("thread must be a #number"))?;
    Ok(named(core, t, &json!({ "threads": [n] }))?.remove(0))
}

/// The division a thread is listed under, as the window works it out (`ui/projects.ts` `divisionOf`): its own
/// section's, else the one whose report it wrote most of.
fn division_of<'a>(t: &ThreadInfo, all: &'a [Division]) -> Option<&'a str> {
    let own = t.section.as_deref().and_then(|s| s.get(..3));
    if let Some(d) = all.iter().find(|d| Some(d.tag.as_str()) == own) {
        return Some(&d.tag);
    }
    let mut best: (usize, Option<&str>) = (0, None);
    for d in all {
        let n = d.sections.iter().filter(|s| s.by == Some(t.number)).count();
        if n > best.0 {
            best = (n, Some(&d.tag));
        }
    }
    best.1
}

/// Only History has it (`ui/projects.ts` `isEnded`).
fn is_ended(t: &ThreadInfo) -> bool {
    t.archived || t.status == Status::Exited
}

fn last_at(t: &ThreadInfo) -> u64 {
    [t.activity_at, t.prompt_at, t.status_at, t.started_at, t.report.as_ref().map_or(0, |r| r.at)].into_iter().max().unwrap_or(0)
}

/// `21:10` today, else `22 Dec 21:10`.
fn when(ms: u64) -> String {
    use chrono::TimeZone;
    let Some(at) = chrono::Local.timestamp_millis_opt(ms as i64).single() else { return String::new() };
    at.format(if at.date_naive() == chrono::Local::now().date_naive() { "%H:%M" } else { "%-d %b %H:%M" }).to_string()
}

fn line(core: &Core, t: &ThreadInfo) -> String {
    let state = match state_of(t, core.running(t.id), now_ms()) {
        _ if t.archived => "archived",
        // Reported: done, blocked or failed.
        State::Done => t.report.as_ref().map_or("done", |r| r.status.as_str()),
        State::Working => "working",
        State::Waiting => "waits for the person",
        State::Limited => "hit its usage limit",
        State::Idle => "open",
        State::Ended => "ended",
    };
    let model = t.model.as_deref().unwrap_or("").trim_start_matches("claude-");
    let doing = t.doing.as_deref().filter(|_| t.busy).map(|d| format!(" ({})", truncate(d, 60))).unwrap_or_default();
    let on: Vec<&str> = [model, t.account.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    format!("#{} {} · {state}{doing} · {} · {}", t.number, truncate(&t.title, 60), when(last_at(t)), on.join(" "))
}

/// Each account's limits, in a line.
fn limits(core: &Core) -> String {
    let v = core.usage_view();
    let each = v.accounts.iter().map(|a| {
        let part = |name: &str, w: Option<&crate::usage::Window>| w.map(|w| format!("{:.0}% of its {name} (until {})", w.utilization * 100.0, when(w.resets_at)));
        let l = a.limits.as_ref();
        let both: Vec<String> = [part("5 hours", l.and_then(|l| l.five_hour.as_ref())), part("week", l.and_then(|l| l.seven_day.as_ref()))].into_iter().flatten().collect();
        format!("{} ({}) {}", a.label, a.id, if both.is_empty() { "not known yet".into() } else { both.join(", ") })
    });
    format!("Used of the accounts: {}.", each.collect::<Vec<_>>().join("; "))
}

fn threads(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    core.expire_limits(now_ms());
    let divisions = divisions::of(Path::new(root(t)));
    let history = args["history"].as_bool().unwrap_or(false);
    let only = match text(args, "division") {
        None => None,
        Some(d) if d.eq_ignore_ascii_case("none") || d.eq_ignore_ascii_case("no division") => Some(None),
        Some(d) => Some(Some(divisions.iter().find(|x| d.get(..3).is_some_and(|p| p.eq_ignore_ascii_case(&x.tag))).map(|x| x.tag.as_str()).ok_or_else(|| {
            anyhow::anyhow!("{} has no division '{d}': it has {}", name_of(root(t)), divisions.iter().map(|d| format!("{} {}", d.tag, d.name)).collect::<Vec<_>>().join(", "))
        })?)),
    };
    let mut all = mine(core, t);
    all.sort_by_key(|x| (is_ended(x), std::cmp::Reverse(last_at(x)), std::cmp::Reverse(x.number)));
    let ended = all.iter().filter(|x| is_ended(x)).count();
    let mut out = vec![format!("{}: {} open, {ended} in History.", name_of(root(t)), all.len() - ended), limits(core)];
    let groups = divisions.iter().map(|d| (Some(d.tag.as_str()), format!("{} {}", d.tag, d.name))).chain([(None, "No division".to_string())]);
    for (tag, name) in groups.filter(|(tag, _)| only.is_none_or(|o| o == *tag)) {
        let of: Vec<&ThreadInfo> = all.iter().filter(|x| division_of(x, &divisions) == tag).collect();
        let hidden = if history { 0 } else { of.iter().filter(|x| is_ended(x)).count() };
        out.push(format!("\n{name}{}", if hidden > 0 { format!(" · {hidden} more in History") } else if of.is_empty() { " · none".into() } else { String::new() }));
        out.extend(of.iter().filter(|x| history || !is_ended(x)).map(|x| line(core, x)));
    }
    let ids: Vec<u32> = all.iter().map(|x| x.id).chain([t.id]).collect();
    let later: Vec<String> = core.wakes.all().iter().filter(|w| ids.contains(&w.thread)).filter_map(|w| Some(format!("#{} at {} ({})", core.get(w.thread)?.number, when(w.at), if w.why.is_empty() { "asked for" } else { &w.why }))).collect();
    if !later.is_empty() {
        out.push(format!("\nGo on by themselves: {}.", later.join(", ")));
    }
    Ok(out.join("\n"))
}

fn read(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    let x = one(core, t, args)?;
    let mut out = vec![line(core, &x)];
    if let Some(s) = &x.section {
        out.push(format!("Section: {s}"));
    }
    if let Some(r) = &x.report {
        out.push(format!("\nReport ({}, {}):\n{}", r.status, when(r.at), r.summary));
        out.extend(r.details.clone());
    }
    match args["lines"].as_u64() {
        Some(n) => out.push(format!("\nThe end of the conversation:\n{}", core.screen(x.id, n.clamp(1, 400) as usize)?)),
        None => out.extend(core.result(x.id)?["lastMessage"].as_str().map(|m| format!("\nIts last message:\n{m}"))),
    }
    Ok(out.join("\n"))
}

fn start(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    let card = core.propose(t.id, &json!({ "summary": args["summary"], "workers": args["threads"] }), None)?;
    // The window finds the card by this line, now and when the conversation is read again.
    let head = format!("ember-card {}", card.id);
    if args["ask"].as_bool().unwrap_or(false) {
        return Ok(format!("{head}\nThe person has the card with {} to start. Nothing runs before they press Run; you will be told how each one ends.", card.workers.len()));
    }
    core.run_card(card.id)?;
    let card = core.card(card.id).unwrap_or(card);
    let mut out = vec![head];
    for w in &card.workers {
        out.push(match (w.thread.and_then(|id| core.get(id)), &w.error) {
            (Some(x), _) => format!("Started {}", line(core, &x)),
            (None, Some(e)) => format!("Not started, {}: {e}", w.title),
            (None, None) => format!("Later, {}: wave {} starts by itself when the one before went well", w.title, w.wave),
        });
    }
    out.push(format!("{} You will be told how each one ends.", limits(core)));
    Ok(out.join("\n"))
}

fn send(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    // It may set a time for itself too.
    let x = if args["thread"].as_u64() == Some(u64::from(t.number)) { t.clone() } else { one(core, t, args)? };
    let message = text(args, "message");
    let after: Vec<u64> = args["after"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
    let at = text(args, "at");
    if at.is_none() && after.is_empty() {
        if x.id == t.id {
            anyhow::bail!("that is this chat: name a time (`at`) or threads to wait for (`after`)");
        }
        core.send(x.id, message.ok_or_else(|| anyhow::anyhow!("message is required"))?)?;
        return Ok(format!("Sent to #{} {}.", x.number, x.title));
    }
    let at = match at {
        Some(a) => chrono::DateTime::parse_from_rfc3339(a).map_err(|_| anyhow::anyhow!("'{a}' is not a time like 2026-12-22T15:30:00-03:00"))?.timestamp_millis().max(0) as u64,
        None => now_ms(),
    };
    let after = if after.is_empty() { vec![] } else { named(core, t, &json!({ "threads": after }))?.iter().map(|x| x.id).collect() };
    let first = if after.is_empty() { "" } else { ", once the others have finished" };
    let w = core.add_wake(Wake { thread: x.id, at, prompt: message.unwrap_or(GO_ON).into(), after, why: "the Orchestrator set it".into(), ..Default::default() });
    Ok(format!("It goes to #{} {} at {}{first}.", x.number, x.title, iso(w.at)))
}

fn change(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    let list = named(core, t, args)?;
    let title = text(args, "title");
    if title.is_some() && list.len() > 1 {
        anyhow::bail!("a title is for one thread");
    }
    let section = match text(args, "section") {
        None => None,
        Some(s) if s.eq_ignore_ascii_case("none") => Some(None),
        Some(s) => Some(Some(place(root(t), s)?)),
    };
    let config = Config { model: text(args, "model").map(String::from), effort: text(args, "effort").map(String::from), access: None };
    let account = text(args, "account").map(|a| a.to_lowercase());
    if let Some(a) = account.as_ref().filter(|a| core.settings().account(a).is_none()) {
        anyhow::bail!("no account '{a}'");
    }
    let act = text(args, "do");
    if title.is_none() && section.is_none() && account.is_none() && act.is_none() && config.model.is_none() && config.effort.is_none() {
        anyhow::bail!("say what to change");
    }
    let ids: Vec<u32> = list.iter().map(|x| x.id).collect();
    if let Some(s) = &section {
        core.set_section(&ids, s.as_deref());
    }
    match act {
        Some("archive") => core.archive(&ids, true),
        Some("unarchive") => core.archive(&ids, false),
        Some("stop") => ids.iter().for_each(|id| core.stop(*id)),
        Some("unschedule") => ids.iter().for_each(|id| core.cancel_wake(*id)),
        Some(other) => anyhow::bail!("do is stop, archive, unarchive or unschedule, not '{other}'"),
        None => {}
    }
    let mut failed = vec![];
    for x in &list {
        let done = (|| {
            if let Some(n) = title {
                core.rename(x.id, n)?;
            }
            if config.model.is_some() || config.effort.is_some() {
                core.set_config(x.id, &config)?;
            }
            match &account {
                Some(a) if x.provider.is_claude() && *a != x.account => core.move_to(x.id, a).map(|_| ()),
                _ => Ok(()),
            }
        })();
        if let Err(e) = done {
            failed.push(format!("#{}: {e}", x.number));
        }
    }
    let now: Vec<String> = list.iter().filter_map(|x| core.get(x.id)).map(|x| format!("#{}", x.number)).collect();
    let where_ = section.map(|s| s.map_or(" They are under no division now.".into(), |s| format!(" They are under {s} now."))).unwrap_or_default();
    Ok(if failed.is_empty() { format!("Changed {}.{where_}", now.join(", ")) } else { format!("Not all of it: {}", failed.join("; ")) })
}

/// `D01` or `D01 S01`, of a division the project has.
fn place(root: &str, text: &str) -> anyhow::Result<String> {
    let place = divisions::place_of(text).ok_or_else(|| anyhow::anyhow!("'{text}' is not a section like `D01 S01` or a division like `D01`"))?;
    let all = divisions::of(Path::new(root));
    if !all.iter().any(|d| place.starts_with(&d.tag)) {
        anyhow::bail!("{} has no division {}: it has {}", name_of(root), &place[..3], all.iter().map(|d| format!("{} {}", d.tag, d.name)).collect::<Vec<_>>().join(", "));
    }
    Ok(place)
}

fn delete(core: &Core, t: &ThreadInfo, args: &Value) -> anyhow::Result<String> {
    let list = named(core, t, args)?;
    let (busy, idle): (Vec<_>, Vec<_>) = list.into_iter().partition(|x| x.busy || x.background > 0);
    let gone = core.delete(&idle.iter().map(|x| x.id).collect::<Vec<_>>())?;
    let mut out = vec![format!("Deleted {} thread{}.", gone, if gone == 1 { "" } else { "s" })];
    if !busy.is_empty() {
        out.push(format!("Left alone, still at work: {}.", busy.iter().map(|x| format!("#{} {}", x.number, x.title)).collect::<Vec<_>>().join(", ")));
    }
    let left = mine(core, t);
    out.push(format!("{} has {} left, {} of them in History.", name_of(root(t)), left.len(), left.iter().filter(|x| is_ended(x)).count()));
    Ok(out.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ProcEvent;
    use crate::threads::SpawnReq;
    use crate::threads::testing::{self, FakeSpawner};

    /// A home with two projects, the first with two divisions and its Orchestrator.
    fn setup() -> (Arc<Core>, Arc<FakeSpawner>, tempfile::TempDir, ThreadInfo) {
        let (core, spawner, d) = testing::core();
        let (a, b) = (d.path().join("Game"), d.path().join("Other"));
        std::fs::create_dir_all(a.join("reports")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("reports/D01_zombies.md"), "# D01 · Zombies\n\n## S01 · Models\n> 2026-12-23 · #90\n\nx\n").unwrap();
        std::fs::write(a.join("reports/D02_city.md"), "# D02 · City\n").unwrap();
        let o = core.open_seat(Role::Orchestrator, &a.to_string_lossy()).unwrap();
        let o = core.get(o).unwrap();
        (core, spawner, d, o)
    }

    fn worker(core: &Core, spawner: &FakeSpawner, dir: &Path, title: &str, section: Option<&str>) -> ThreadInfo {
        let id = core
            .spawn(SpawnReq { account: "sub".into(), title: Some(title.into()), section: section.map(String::from), task: Some("t".into()), cwd: Some(dir.to_string_lossy().into()), ..Default::default() })
            .unwrap();
        core.report(id, "done", &format!("{title} is ready."), None).unwrap();
        spawner.of(id).emit(ProcEvent::TurnEnded { error: false });
        core.get(id).unwrap()
    }

    async fn ask(core: &Arc<Core>, o: &ThreadInfo, name: &str, args: Value) -> Result<String, String> {
        call(core, o, name, &args).await.map_err(|e| e.to_string())
    }

    #[test]
    fn each_chat_gets_only_what_it_needs() {
        let (core, _s, _d, o) = setup();
        let of = |role: Role| list(&core, &ThreadInfo { role, ..o.clone() }).iter().map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(of(Role::Orchestrator), ["list_threads", "read_thread", "start_threads", "send_to_thread", "change_threads", "delete_threads", "show_images"]);
        assert_eq!(of(Role::Worker), ["show_images", "report_result"]);
        assert_eq!((of(Role::Manual), of(Role::Evaluator)), (vec!["show_images".to_string()], vec!["show_images".to_string()]));
        // Every chat pays for every word, from its first message to its last.
        let size = |role: Role| Value::Array(list(&core, &ThreadInfo { role, ..o.clone() })).to_string().len();
        assert!(size(Role::Orchestrator) < 7_500 && size(Role::Worker) < 2_000, "{} {}", size(Role::Orchestrator), size(Role::Worker));
        assert_eq!(claude_tools(Role::Worker, Access::Read), "Bash,Read,Edit,Write,Grep,WebSearch,WebFetch,TaskStop,ExitPlanMode", "a worker reports instead of asking");
    }

    #[tokio::test]
    async fn the_list_is_the_one_the_person_sees_of_this_project_only() {
        let (core, s, d, o) = setup();
        let game = d.path().join("Game");
        let (z, loose, old) = (worker(&core, &s, &game, "Zombie models", Some("D01 S01")), worker(&core, &s, &game, "Loose one", None), worker(&core, &s, &game, "Old one", None));
        core.archive(&[old.id], true);
        let other = worker(&core, &s, &d.path().join("Other"), "Elsewhere", None);
        let text = ask(&core, &o, "list_threads", json!({})).await.unwrap();
        assert!(text.starts_with("Game: 2 open, 1 in History."), "{text}");
        let at = |what: &str| text.find(what).unwrap_or_else(|| panic!("{what} in {text}"));
        assert!(at("D01 Zombies") < at(&format!("#{} Zombie models · done", z.number)) && at("Zombie models") < at("D02 City · none"), "{text}");
        assert!(at("No division · 1 more in History") < at(&format!("#{} Loose one", loose.number)), "{text}");
        assert!(!text.contains("Old one") && !text.contains("Elsewhere") && !text.contains("Orchestrator"), "{text}");
        let text = ask(&core, &o, "list_threads", json!({ "division": "none", "history": true })).await.unwrap();
        assert!(text.contains(&format!("#{} Old one · archived", old.number)) && text.contains("Loose one") && !text.contains("Zombie models"), "{text}");
        assert!(ask(&core, &o, "list_threads", json!({ "division": "D09" })).await.unwrap_err().contains("D01 Zombies, D02 City"));
        // Another project's is not there, for any tool.
        for (name, args) in [("read_thread", json!({ "thread": other.number })), ("send_to_thread", json!({ "thread": other.number, "message": "hi" })), ("change_threads", json!({ "threads": [other.number], "do": "archive" }))] {
            assert!(ask(&core, &o, name, args).await.unwrap_err().contains("Game has no thread"), "{name}");
        }
        assert!(ask(&core, &o, "read_thread", json!({ "thread": z.number })).await.unwrap().contains("Zombie models is ready."));
    }

    #[tokio::test]
    async fn deleting_takes_them_off_for_good_and_nothing_else() {
        let (core, s, d, o) = setup();
        let game = d.path().join("Game");
        let (keep, a, b) = (worker(&core, &s, &game, "Keep", Some("D01")), worker(&core, &s, &game, "A", None), worker(&core, &s, &game, "B", None));
        core.archive(&[b.id], true);
        let other = worker(&core, &s, &d.path().join("Other"), "Elsewhere", None);
        let err = ask(&core, &o, "delete_threads", json!({ "threads": [a.number, other.number] })).await.unwrap_err();
        assert!(err.contains(&format!("#{}", other.number)) && core.get(a.id).is_some(), "one wrong number changes nothing: {err}");
        assert!(ask(&core, &o, "delete_threads", json!({ "threads": [o.number] })).await.is_err(), "not itself");
        let busy = core.spawn(SpawnReq { account: "sub".into(), title: Some("Busy".into()), task: Some("t".into()), cwd: Some(game.to_string_lossy().into()), ..Default::default() }).unwrap();
        core.add_wake(Wake { thread: a.id, at: now_ms() + 99_000, ..Default::default() });
        core.await_evaluation(&game.to_string_lossy(), &[a.id], &[]);
        let said = ask(&core, &o, "delete_threads", json!({ "threads": [a.number, b.number, busy] })).await.unwrap();
        assert!(said.starts_with("Deleted 2 threads. Left alone, still at work:") && said.contains("Busy") && said.contains("Game has 2 left"), "{said}");
        assert!(core.get(a.id).is_none() && core.get(b.id).is_none() && core.get(keep.id).is_some() && core.get(other.id).is_some());
        assert!(core.wakes.all().is_empty() && core.evals.all().is_empty(), "nothing waits for it");
        let kept: Vec<String> = crate::persist::load(&d.path().join("deleted.json")).into_iter().map(|t| t.title).collect();
        assert_eq!(kept, ["A", "B"], "a mistake can be mended");
        assert!(!crate::persist::load(&d.path().join("threads.json")).iter().any(|t| t.id == a.id));
        // Its number is not given to another after a restart.
        core.delete(&[busy]).unwrap();
        let again = Core::new(d.path().to_path_buf(), Box::new(Arc::new(FakeSpawner::default())));
        again.restore_saved(&[]).unwrap();
        let n = again.spawn(SpawnReq { account: "sub".into(), task: Some("t".into()), ..Default::default() }).unwrap();
        assert!(n > busy, "{n} {busy}");
    }

    #[tokio::test]
    async fn it_starts_threads_by_itself_or_leaves_them_to_the_person() {
        let (core, s, _d, o) = setup();
        let one = json!({ "summary": "Faces", "threads": [
            { "title": "Faces", "brief": "Make the faces", "section": "D01", "account": "sub" },
            { "title": "Check", "brief": "Check the faces", "wave": 2 },
        ] });
        let said = ask(&core, &o, "start_threads", one.clone()).await.unwrap();
        let card = core.cards.all().pop().unwrap();
        assert!(said.starts_with(&format!("ember-card {}\n", card.id)) && said.contains("Started #") && said.contains("Later, Check: wave 2"), "{said}");
        let t = core.get(card.workers[0].thread.expect("no Run needed")).unwrap();
        assert_eq!((card.status.as_str(), t.section.as_deref(), t.parent), ("running", Some("D01"), Some(o.id)));
        assert_eq!(*s.of(t.id).sent.lock().unwrap(), ["Make the faces"]);
        let mut look = one;
        look["ask"] = true.into();
        let said = ask(&core, &o, "start_threads", look).await.unwrap();
        let card = core.cards.all().pop().unwrap();
        assert!(card.status == "pending" && card.workers[0].thread.is_none() && said.contains("Nothing runs before they press Run"), "{said}");
    }

    #[tokio::test]
    async fn it_files_archives_and_writes_later() {
        let (core, s, d, o) = setup();
        let game = d.path().join("Game");
        let (a, b) = (worker(&core, &s, &game, "A", None), worker(&core, &s, &game, "B", None));
        let both = json!([a.number, b.number]);
        ask(&core, &o, "change_threads", json!({ "threads": both, "section": "d02", "do": "archive" })).await.unwrap();
        let (a, b) = (core.get(a.id).unwrap(), core.get(b.id).unwrap());
        assert!(a.archived && b.archived && a.section.as_deref() == Some("D02") && b.section.as_deref() == Some("D02"));
        assert!(ask(&core, &o, "change_threads", json!({ "threads": both, "section": "D07 S01" })).await.unwrap_err().contains("D02 City"));
        assert!(ask(&core, &o, "change_threads", json!({ "threads": both })).await.is_err(), "nothing to change");
        ask(&core, &o, "change_threads", json!({ "threads": [a.number], "title": "Lamps", "section": "none", "do": "unarchive" })).await.unwrap();
        let a = core.get(a.id).unwrap();
        assert_eq!((a.title.as_str(), a.section.as_deref(), a.archived), ("Lamps", None, false));
        // Later: at a time, or once others have finished; to itself too, but not now.
        ask(&core, &o, "send_to_thread", json!({ "thread": a.number, "message": "Go", "at": "2030-01-01T10:00:00-03:00", "after": [b.number] })).await.unwrap();
        let w = core.wakes.all().pop().unwrap();
        assert_eq!((w.thread, w.prompt.as_str(), w.after), (a.id, "Go", vec![b.id]));
        assert!(ask(&core, &o, "list_threads", json!({})).await.unwrap().contains(&format!("Go on by themselves: #{}", a.number)));
        ask(&core, &o, "change_threads", json!({ "threads": [a.number], "do": "unschedule" })).await.unwrap();
        assert!(core.wakes.all().is_empty());
        assert!(ask(&core, &o, "send_to_thread", json!({ "thread": o.number, "message": "x" })).await.is_err());
        ask(&core, &o, "send_to_thread", json!({ "thread": o.number, "at": "2030-01-01T10:00:00-03:00" })).await.unwrap();
        assert_eq!(core.wakes.all()[0].thread, o.id);
    }

    /// A real Orchestrator (it uses a little of the account's limits), in a data folder and a project of its own:
    /// `cargo test a_real_orchestrator -- --ignored --nocapture`. `ORCHESTRATOR_SAYS`: its messages, split by `|`;
    /// `ORCHESTRATOR_MODEL`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn a_real_orchestrator() {
        let d = tempfile::tempdir().unwrap();
        let game = d.path().join("home/Make Alive");
        for p in ["home/Make Alive/reports", "home/Workstation", "home/Paths", "data"] {
            std::fs::create_dir_all(d.path().join(p)).unwrap();
        }
        std::fs::write(game.join("reports/D01_zombies.md"), "# D01 · Zombies & Enemy Groups\n\n## S01 · Models\n> 2026-12-23 · #2\n\nFine.\n").unwrap();
        std::fs::write(game.join("reports/D02_city.md"), "# D02 · City & Points of Interest\n").unwrap();
        let entry = |id: u32, title: &str, section: Option<&str>, archived: bool| {
            json!({ "id": id, "number": id, "role": "worker", "account": "sub", "title": title, "section": section, "sorted": true, "cwd": game.to_string_lossy(), "sessionId": format!("s{id}"),
                "status": "done", "startedAt": 1_797_900_000_000u64, "statusAt": 1_797_900_000_000u64, "archived": archived, "report": { "status": "done", "summary": "Long. ".repeat(400), "at": 1_797_900_000_000u64 } })
        };
        let mut threads = vec![entry(1, "Farm fields", Some("D02 S01"), false), entry(2, "Zombie models", None, true)];
        threads.extend((3..40).map(|n| entry(n, &format!("Worker {n}"), None, n > 6)));
        std::fs::write(d.path().join("data/threads.json"), json!({ "threads": threads }).to_string()).unwrap();
        let file = shell_contract::SettingsFile::open(d.path().join("data/settings.json"), "Workstation", &[]);
        let core = Core::with_settings(d.path().join("data"), file, Box::new(crate::chat::CliSpawner));
        core.restore_saved(&[]).unwrap();
        crate::mcp::serve(core.clone(), None).await.unwrap();
        let model = std::env::var("ORCHESTRATOR_MODEL").unwrap_or("opus".into());
        core.remember_seat(Role::Orchestrator, crate::catalog::Provider::Claude, &Config { model: Some(model), effort: Some("medium".into()), access: None }, Some("sub".into())).unwrap();
        let o = core.open_seat(Role::Orchestrator, &game.to_string_lossy()).unwrap();
        println!("{}\n", core.what_is_sent(o).unwrap()["added"].as_str().unwrap());
        let says = std::env::var("ORCHESTRATOR_SAYS").unwrap_or("Delete all chats under \"No division\". No attachment. We'll populate the Divisions one by one.".into());
        for m in says.split('|') {
            core.send(o, m).unwrap();
            for _ in 0..300 {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                core.tick();
                if core.list().iter().all(|t| !t.busy && t.background == 0) && core.cards.all().iter().all(|c| c.status == "done") {
                    break;
                }
            }
        }
        println!("{}", core.screen(o, 400).unwrap());
        println!("\nleft: {:?}", core.list().iter().map(|t| format!("#{} {}", t.number, t.title)).collect::<Vec<_>>());
        println!("context: {}", core.what_is_sent(o).unwrap()["context"]["categories"]);
        core.stop_all();
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    }
}
