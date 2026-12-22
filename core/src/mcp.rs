//! The app's local HTTP server on 127.0.0.1:<random port>:
//! - `POST /mcp`: an MCP server (Streamable HTTP transport, JSON responses, no sessions). The
//!   bearer token says who calls: a worker thread (it gets `report_result`) or the outside key
//!   from `external.json` (a Claude chat: start a worker, message it, list, read results).
//! - `POST /hook/<token>`: Claude Code hooks (see hooks.rs).

use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Value, json};

use crate::hooks;
use crate::threads::{Core, Role, SpawnReq, ThreadInfo};

/// Who is calling.
pub enum Caller {
    Worker(ThreadInfo),
    External,
}

pub fn router(core: Arc<Core>) -> Router {
    Router::new()
        .route("/mcp", post(mcp_post).get(not_allowed).delete(not_allowed))
        .route("/hook/{token}", post(hook_post))
        .with_state(core)
}

/// Starts the server, on `preferred` when it is free (the port kept between runs), else on a
/// free port, and tells the core which.
pub async fn serve(core: Arc<Core>, preferred: Option<u16>) -> anyhow::Result<u16> {
    let listener = match preferred {
        Some(p) => match tokio::net::TcpListener::bind(("127.0.0.1", p)).await {
            Ok(l) => l,
            Err(_) => tokio::net::TcpListener::bind("127.0.0.1:0").await?,
        },
        None => tokio::net::TcpListener::bind("127.0.0.1:0").await?,
    };
    let port = listener.local_addr()?.port();
    core.set_port(port);
    let app = router(core);
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(port)
}

async fn not_allowed() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

async fn hook_post(State(core): State<Arc<Core>>, Path(token): Path<String>, body: Bytes) -> StatusCode {
    if core.on_hook(&token, hooks::parse(&body)) { StatusCode::OK } else { StatusCode::UNAUTHORIZED }
}

async fn mcp_post(State(core): State<Arc<Core>>, headers: HeaderMap, body: Bytes) -> Response {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    let caller = if core.is_external_key(token) {
        Caller::External
    } else if let Some(t) = core.by_token(token) {
        Caller::Worker(t)
    } else {
        return (StatusCode::UNAUTHORIZED, "unknown caller").into_response();
    };
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return json_response(rpc_error(Value::Null, -32700, "parse error"));
    };
    // Notifications and responses get no answer.
    let Some(id) = msg.get("id").cloned().filter(|_| msg.get("method").is_some()) else {
        return StatusCode::ACCEPTED.into_response();
    };
    let method = msg["method"].as_str().unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let reply = match method {
        "initialize" => rpc_result(
            id,
            json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "tandem", "version": env!("CARGO_PKG_VERSION") },
                "instructions": SHOW_TEXT,
            }),
        ),
        "ping" => rpc_result(id, json!({})),
        "tools/list" => rpc_result(id, json!({ "tools": tools_for(&caller, &core) })),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("").to_string();
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let out = match call_tool(&core, &caller, &name, &args).await {
                Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e.to_string() }], "isError": true }),
            };
            rpc_result(id, out)
        }
        _ => rpc_error(id, -32601, "method not found"),
    };
    json_response(reply)
}

fn json_response(v: Value) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], v.to_string()).into_response()
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools_for(caller: &Caller, core: &Core) -> Value {
    if let Caller::Worker(t) = caller {
        let show = json!({
            "name": "show_images",
            "description": SHOW_TEXT,
            "inputSchema": { "type": "object", "properties": {
                "images": { "type": "array", "minItems": 1, "maxItems": crate::images::MOST, "items": { "type": "object", "properties": {
                    "path": { "type": "string", "description": "The picture file (png, jpg, gif, webp, bmp, svg): absolute, or from your working folder." },
                    "caption": { "type": "string", "description": "A few words under it: what to look at." }
                }, "required": ["path"] } },
                "title": { "type": "string", "description": "What the pictures are, in a few words." }
            }, "required": ["images"] }
        });
        // A thread started from the window is nobody's worker: it has nothing to report to.
        if t.role == Role::Manual {
            return json!([show]);
        }
        if t.role.seat() {
            let mut list = seat_tools(t.role, core);
            list.push(show);
            return Value::Array(list);
        }
        return json!([show, {
            "name": "report_result",
            "description": "Tell whoever started you that you are finished (or stuck). Call it once at the end of the task, then stop. Use status 'done' when the task is complete and checked, 'blocked' when you need a decision or something you cannot get, 'failed' when it cannot be done. The summary is what they read first: what you changed (files, functions), how you checked it, anything left.",
            "inputSchema": { "type": "object", "properties": {
                "status": { "type": "string", "enum": ["done", "blocked", "failed"] },
                "summary": { "type": "string", "description": "A few lines: what was done and how it was checked." },
                "details": { "type": "string", "description": "Optional: longer notes, test output, open questions." }
            }, "required": ["status", "summary"] }
        }]);
    }
    let mut accounts: Vec<String> = core.settings().accounts.iter().map(|a| a.id.clone()).collect();
    accounts.push("auto".into());
    let id = json!({ "type": "integer", "description": "The thread's id (from spawn_thread or list_threads)." });
    let model = json!({ "type": "string", "description": "The model: opus, sonnet, haiku, or a full model name. Default: the one last chosen in the app (Opus 5.6 unless changed)." });
    let effort = json!({ "type": "string", "enum": crate::threads::EFFORTS, "description": "How hard it thinks. Default: the one last chosen in the app (medium unless changed)." });
    json!([
        { "name": "list_threads",
          "description": STATUS_TEXT_LIST,
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "thread_status",
          "description": "One thread's state, the same fields as one entry of list_threads.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "account_usage",
          "description": "Live 5-hour and 7-day rate limits, session/month usage, active worker counts, and the recommended account across all configured Claude accounts. Pass refresh ('main', 'sub', or 'all') to trigger a fresh limit probe.",
          "inputSchema": { "type": "object", "properties": {
              "refresh": { "type": "string", "description": "Optional account id or 'all' to trigger a tiny Haiku limit probe in the background." }
          } } },
        { "name": "list_plan_items",
          "description": "List valid plan items (S### from PROGRESS.md) and fixes (F### from FIXES.md) for a project folder.",
          "inputSchema": { "type": "object", "properties": {
              "cwd": { "type": "string", "description": "Project folder; default: the app's current project folder." }
          } } },
        { "name": "spawn_thread",
          "description": "Start a worker thread: a new Claude Code session that gets `task` as its first prompt and starts working at once. Shows live in Shell/Ember under its account. Use account 'auto' to pick the least-loaded non-limited account. Ends by calling report_result. Returns JSON with threadId, number, title, account, model, effort, cwd, and message.",
          "inputSchema": { "type": "object", "properties": {
              "task": { "type": "string", "description": "The whole brief: goal, files, constraints, how to check it. The worker knows nothing else." },
              "item": { "type": "string", "description": "Optional: the item of the folder's PROGRESS.md (e.g. S023) or a fix of FIXES.md (e.g. F002) it works under; the project's map shows it there." },
              "title": { "type": "string", "description": "A short name, at most 4 words when paired with an item; default: from the task." },
              "account": { "type": "string", "enum": accounts, "description": "Which account runs it ('main', 'sub', or 'auto')." },
              "cwd": { "type": "string", "description": "Folder to work in; default: the app's project folder." },
              "model": model,
              "effort": effort
          }, "required": ["task", "account"] } },
        { "name": "wait_for_threads",
          "description": "Block until every listed thread settles (done, blocked, failed, idle, waiting, limited, or ended) or timeout_seconds elapses. Returns JSON with allSettled and per-thread status and reports.",
          "inputSchema": { "type": "object", "properties": {
              "thread_ids": { "type": "array", "minItems": 1, "items": { "type": "integer" }, "description": "Thread ids to wait on." },
              "timeout_seconds": { "type": "integer", "description": "Max seconds to wait (default 300, max 1800)." }
          }, "required": ["thread_ids"] } },
        { "name": "send_to_thread",
          "description": "Send a thread a message: a follow-up, a correction, an answer to its question. If it is busy the message is queued after its current turn. Pass resume: true to auto-resume an ended thread first.",
          "inputSchema": { "type": "object", "properties": {
              "thread_id": id,
              "message": { "type": "string" },
              "model": { "type": "string", "description": "Switch the thread to this model first (it keeps its conversation). Default: unchanged." },
              "effort": { "type": "string", "enum": crate::threads::EFFORTS, "description": "Switch its effort first. Default: unchanged." },
              "resume": { "type": "boolean", "description": "If true and the thread is ended, resume it before sending." }
          }, "required": ["thread_id", "message"] } },
        { "name": "get_thread_result",
          "description": "A thread's status, its last report_result and the last message it wrote (from its transcript).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "read_thread_output",
          "description": "The last lines of a thread's conversation as text: what a person would see (its messages, `● Tool(...)` calls with `⎿` results, a question, an error).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "lines": { "type": "integer", "description": "Default 80, max 400." } }, "required": ["thread_id"] } },
        { "name": "interrupt_thread",
          "description": "Interrupt a running thread's current turn without ending its session.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "stop_thread",
          "description": "Stop a thread's process cleanly; the thread stays listed and resumable.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "resume_thread",
          "description": "Resume an ended or archived thread on its saved conversation.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "move_thread",
          "description": "Move a thread to the other Claude account (main <-> sub): copies its transcript, stops the old process, and resumes on the other account.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "set_thread_config",
          "description": "Switch a thread's model and/or effort without sending a message.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "model": model, "effort": effort }, "required": ["thread_id"] } },
        { "name": "rename_thread",
          "description": "Rename or refile a thread (leading S### or F### refiles it).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "title": { "type": "string" } }, "required": ["thread_id", "title"] } },
        { "name": "archive_thread",
          "description": "Archive a thread (ends its session, hides from active list) or unarchive it.",
          "inputSchema": { "type": "object", "properties": {
              "thread_id": id,
              "archived": { "type": "boolean", "description": "Default true." }
          }, "required": ["thread_id"] } },
        { "name": "close_thread",
          "description": "End a thread's process and remove it from the list.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
    ])
}

/// What the Orchestrator and the Evaluator have besides Claude Code's own tools: a view of the
/// project's other chats, and their own part in the work (`flow.rs`).
fn seat_tools(role: Role, core: &Core) -> Vec<Value> {
    const LOOK: [&str; 5] = ["list_threads", "thread_status", "get_thread_result", "read_thread_output", "account_usage"];
    const STEER: [&str; 6] = ["send_to_thread", "interrupt_thread", "stop_thread", "set_thread_config", "rename_thread", "archive_thread"];
    let mut list: Vec<Value> = tools_for(&Caller::External, core)
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| {
            let name = t["name"].as_str().unwrap_or_default();
            LOOK.contains(&name) || (role == Role::Orchestrator && STEER.contains(&name))
        })
        .cloned()
        .collect();
    let thread = json!({ "type": "integer", "description": "The thread's id (thread_id, not its #number)." });
    if role == Role::Evaluator {
        list.push(json!({
            "name": "verdict",
            "description": "Your word on a worker you were asked to review. The Orchestrator and the person read it.",
            "inputSchema": { "type": "object", "properties": {
                "thread_id": thread,
                "verdict": { "type": "string", "enum": ["pass", "changes", "unverified"], "description": "pass: it does what was asked and you saw it work. changes: something must be fixed. unverified: you could not check it." },
                "findings": { "type": "string", "description": "What you checked and how; for changes, what is wrong, where, and how you saw it." }
            }, "required": ["thread_id", "verdict", "findings"] }
        }));
        return list;
    }
    list.push(json!({
        "name": "propose_workers",
        "description": "Put a card in front of the person with workers to start: each becomes its own chat with its own model, working in the project's folder. They press Run (or edit it first); nothing starts before that, and you are told when each one ends.",
        "inputSchema": { "type": "object", "properties": {
            "summary": { "type": "string", "description": "The split in a line or two, for the top of the card." },
            "review": { "type": "boolean", "description": "The Evaluator checks each result before you hear of it. Default true." },
            "workers": { "type": "array", "minItems": 1, "items": { "type": "object", "properties": {
                "title": { "type": "string", "description": "A short name." },
                "brief": { "type": "string", "description": "The whole task, to stand alone: goal, files, limits, how to check it. The worker sees nothing else." },
                "provider": { "type": "string", "enum": ["claude", "codex", "gemini"], "description": "Default: the one the model belongs to, else claude." },
                "model": { "type": "string", "description": format!("One of: {}. Default: the person's last choice.", models_line(core)) },
                "effort": { "type": "string", "description": "low, medium, high, xhigh or max; some Codex models also ultra. Default: the person's last choice." },
                "account": { "type": "string", "description": "Claude only: an account's id. Leave it out for the one with most room." },
                "access": { "type": "string", "enum": ["full", "write", "read"], "description": "How far it may reach: everything, its folder, or reading only. Default: full for Claude, write for the others." },
                "files": { "type": "array", "items": { "type": "string" }, "description": "The files it owns, when others work beside it." },
                "wave": { "type": "integer", "description": "1 starts at Run; 2 starts by itself when all of 1 went well, and so on. Default 1." }
            }, "required": ["title", "brief"] } }
        }, "required": ["summary", "workers"] }
    }));
    list.push(json!({
        "name": "wake_thread",
        "description": "Have a chat go on at a time, by itself, even with nobody at the PC. (A chat that hits its usage limit does so already when the limit resets.) Replaces the wake it had.",
        "inputSchema": { "type": "object", "properties": {
            "thread_id": thread,
            "at": { "type": "string", "description": "When: ISO 8601 with its offset, like 2026-12-22T15:30:00-03:00." },
            "prompt": { "type": "string", "description": "What it is told then. Default: to continue from where it left off." },
            "after": { "type": "array", "items": { "type": "integer" }, "description": "Thread ids that must have finished first." }
        }, "required": ["thread_id", "at"] }
    }));
    list.push(json!({ "name": "list_wakes", "description": "The chats that will go on by themselves, and when.", "inputSchema": { "type": "object", "properties": {} } }));
    list.push(json!({ "name": "cancel_wake", "description": "Take a chat's wake away.", "inputSchema": { "type": "object", "properties": { "thread_id": thread }, "required": ["thread_id"] } }));
    list
}

/// Every provider's models by id, for the card tool.
fn models_line(core: &Core) -> String {
    let v = core.catalog.view(&core.settings());
    let per = v["providers"].as_array().into_iter().flatten().filter(|p| p["found"] == true).map(|p| {
        let ids: Vec<&str> = p["models"].as_array().into_iter().flatten().filter(|m| m["older"] != true).filter_map(|m| m["id"].as_str()).collect();
        format!("{} ({})", ids.join(", "), p["id"].as_str().unwrap_or_default())
    });
    per.collect::<Vec<_>>().join("; ")
}

async fn call_seat(core: &Arc<Core>, t: &ThreadInfo, name: &str, args: &Value) -> anyhow::Result<String> {
    let known = seat_tools(t.role, core).iter().any(|x| x["name"] == name);
    if !known {
        anyhow::bail!("unknown tool '{name}'");
    }
    let id = || args["thread_id"].as_u64().map(|n| n as u32).ok_or_else(|| anyhow::anyhow!("thread_id must be a number"));
    match name {
        "propose_workers" => {
            let card = core.propose(t.id, args, None)?;
            // The window finds the card by this line, now and when the conversation is read again.
            Ok(format!("ember-card {}\nThe person has the card with {} worker(s). Nothing has started: they press Run, or change it first. You will be told how each one ends.", card.id, card.workers.len()))
        }
        "verdict" => {
            core.verdict(id()?, args["verdict"].as_str().unwrap_or_default(), args["findings"].as_str().unwrap_or_default())?;
            Ok("Passed on to the Orchestrator and the person.".into())
        }
        "wake_thread" => {
            let at = args["at"].as_str().unwrap_or_default();
            let when = chrono::DateTime::parse_from_rfc3339(at).map_err(|_| anyhow::anyhow!("'{at}' is not a time like 2026-12-22T15:30:00-03:00"))?;
            let after = args["after"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as u32)).collect();
            let thread = id()?;
            core.get(thread).ok_or_else(|| anyhow::anyhow!("no thread {thread}"))?;
            let prompt = args["prompt"].as_str().filter(|p| !p.trim().is_empty()).unwrap_or(crate::flow::GO_ON).to_string();
            let w = core.add_wake(crate::flow::Wake { thread, at: when.timestamp_millis() as u64, prompt, after, why: "the Orchestrator set it".into(), ..Default::default() });
            Ok(format!("It goes on at {}.", crate::threads::iso(w.at)))
        }
        "list_wakes" => Ok(serde_json::to_string_pretty(&core.wakes_text())?),
        "cancel_wake" => {
            core.cancel_wake(id()?);
            Ok("Taken away.".into())
        }
        "list_threads" => {
            // The project's own chats, newest first: two hundred of every project say nothing.
            let mut list: Vec<Value> = core.statuses().into_iter().filter(|s| s["project"].as_str().map(crate::inherit::norm) == t.project.as_deref().map(crate::inherit::norm) || t.project.is_none()).collect();
            list.sort_by(|a, b| b["lastActivity"].as_str().cmp(&a["lastActivity"].as_str()));
            list.truncate(40);
            for v in &mut list {
                if let Some(o) = v.as_object_mut() {
                    for k in ["usage", "now", "cwd", "worktree", "project", "archived", "resumable"] {
                        o.remove(k);
                    }
                }
            }
            Ok(serde_json::to_string(&list)?)
        }
        _ => call_external(core, name, args).await,
    }
}

const SHOW_TEXT: &str = "Show the person pictures: large, in the middle of the chat, with < and > between them when there are several. Use it whenever you have made or changed something they should look at (a render, a screenshot, a chart, a mock-up), and when they ask to see a picture. Reading a file only shows them a small thumbnail.";

const STATUS_TEXT_LIST: &str = "Every thread in the app, as data (from what the app tracks, not from its screen): id, number, title, account, state (working; waiting = for a person; done = reported done, blocked or failed and given nothing since, see report; idle = running, its turn over; ended = its process is not running; limited = usage limit hit and its reset not come yet), status (the app's own word), running, busy, limit (when one was hit: resetsAt, ISO with offset; resetKnown = Claude Code named it, else 5 hours after seenAt; passed = the reset has come, so the limit is stale), lastActivity (ISO), model, effort, context (used tokens, window, cost in USD), cwd, worktree, report (status, summary, at), now.";

fn config_of(args: &Value) -> crate::threads::Config {
    let s = |k: &str| args[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    crate::threads::Config { model: s("model"), effort: s("effort"), access: s("access").and_then(|a| crate::catalog::Access::parse(&a)) }
}

fn target(core: &Core, args: &Value) -> anyhow::Result<ThreadInfo> {
    let id = args["thread_id"].as_u64().ok_or_else(|| anyhow::anyhow!("thread_id must be a number"))? as u32;
    core.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}; list_threads shows them"))
}

pub async fn call_tool(core: &Arc<Core>, caller: &Caller, name: &str, args: &Value) -> anyhow::Result<String> {
    let t = match caller {
        Caller::Worker(t) => t,
        Caller::External => return call_external(core, name, args).await,
    };
    if name == "show_images" {
        return core.show_images(t.id, args);
    }
    if t.role.seat() {
        let mut t = t.clone();
        t.project = core.get(t.id).and_then(|t| t.project);
        return call_seat(core, &t, name, args).await;
    }
    if name != "report_result" || t.role == Role::Manual {
        anyhow::bail!("unknown tool '{name}'");
    }
    let status = args["status"].as_str().unwrap_or("");
    let summary = args["summary"].as_str().unwrap_or("").to_string();
    let details = args["details"].as_str().map(String::from);
    core.report(t.id, status, &summary, details)?;
    Ok("Reported. Whoever started you has it; stop here unless they send you more.".into())
}

async fn call_external(core: &Arc<Core>, name: &str, args: &Value) -> anyhow::Result<String> {
    match name {
        "list_threads" => Ok(serde_json::to_string_pretty(&core.statuses())?),
        "thread_status" => {
            let t = target(core, args)?;
            Ok(serde_json::to_string_pretty(&core.status(t.id)?)?)
        }
        "account_usage" => {
            if let Some(who) = args["refresh"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                if who == "all" {
                    for acc in core.settings().accounts {
                        let _ = core.refresh_usage(&acc.id);
                    }
                } else {
                    core.refresh_usage(who)?;
                }
            }
            Ok(serde_json::to_string_pretty(&core.account_usage_json())?)
        }
        "list_plan_items" => {
            let cwd = args["cwd"].as_str().map(String::from).filter(|c| !c.is_empty()).unwrap_or_else(|| core.default_cwd());
            let c = core.clone();
            let folder = cwd.clone();
            let (items, fixes, next_fix) = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
                let items = c.plan_items(&folder)?;
                let fixes = crate::items::fixes_of(&folder);
                let next_fix = crate::items::next_fix(&folder);
                Ok((items, fixes, next_fix))
            })
            .await??;
            Ok(serde_json::to_string_pretty(&json!({
                "cwd": cwd,
                "hasPlan": !items.is_empty(),
                "items": items,
                "fixes": fixes,
                "nextFix": next_fix,
            }))?)
        }
        "spawn_thread" => {
            let task = args["task"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("task is required"))?;
            let requested = args["account"].as_str().unwrap_or("").trim();
            let account = if requested.eq_ignore_ascii_case("auto") {
                core.pick_account()?
            } else {
                requested.to_string()
            };
            let cwd = args["cwd"].as_str().map(String::from).filter(|c| !c.is_empty()).unwrap_or_else(|| core.default_cwd());
            let allow_unsorted = args["item"].as_str().is_none_or(|i| i.trim().is_empty() || i.trim().eq_ignore_ascii_case("unsorted"));
            let (item, title) = if allow_unsorted {
                let raw = args["title"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
                (None, raw)
            } else {
                let c = core.clone();
                let (item, name, text, folder) = (
                    args["item"].as_str().map(String::from),
                    args["title"].as_str().map(String::from),
                    task.to_string(),
                    cwd.clone(),
                );
                tokio::task::spawn_blocking(move || c.item_title(&folder, item.as_deref(), name.as_deref(), Some(&text))).await??
            };
            let id = core.spawn(SpawnReq {
                role: Some(Role::Worker),
                origin: Some(account.clone()),
                account,
                title,
                item,
                task: Some(task.to_string()),
                cwd: Some(cwd),
                config: config_of(args),
                ..Default::default()
            })?;
            let t = core.get(id).unwrap();
            let message = format!(
                "Started Thread #{} '{}' (thread_id {}) on the {} account, {} at {} effort.",
                t.number,
                t.title,
                t.id,
                t.account,
                t.model.as_deref().unwrap_or("the default model"),
                t.effort.as_deref().unwrap_or("default")
            );
            Ok(serde_json::to_string_pretty(&json!({
                "threadId": t.id,
                "number": t.number,
                "title": t.title,
                "item": t.item,
                "account": t.account,
                "model": t.model,
                "effort": t.effort,
                "cwd": t.cwd,
                "message": message,
            }))?)
        }
        "wait_for_threads" => {
            let ids: Vec<u32> = args["thread_ids"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("thread_ids must be a non-empty array of integers"))?
                .iter()
                .map(|v| v.as_u64().map(|n| n as u32).ok_or_else(|| anyhow::anyhow!("thread_ids must contain integers")))
                .collect::<anyhow::Result<Vec<_>>>()?;
            if ids.is_empty() {
                anyhow::bail!("thread_ids must not be empty");
            }
            let secs = args["timeout_seconds"].as_u64().unwrap_or(300).clamp(1, 1800);
            let items = core.wait(&ids, std::time::Duration::from_secs(secs)).await;
            let all_settled = items.iter().all(|i| i.settled);
            Ok(serde_json::to_string_pretty(&json!({
                "allSettled": all_settled,
                "threads": items,
            }))?)
        }
        "send_to_thread" => {
            let t = target(core, args)?;
            let message = args["message"].as_str().filter(|m| !m.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("message is required"))?;
            if args["resume"].as_bool().unwrap_or(false) {
                core.resume(t.id)?;
            }
            core.send_message(t.id, message, &config_of(args)).await?;
            Ok(format!("Sent to Thread #{}.", t.number))
        }
        "get_thread_result" => {
            let t = target(core, args)?;
            Ok(serde_json::to_string_pretty(&core.result(t.id)?)?)
        }
        "read_thread_output" => {
            let t = target(core, args)?;
            let lines = args["lines"].as_u64().unwrap_or(80).clamp(1, 400) as usize;
            core.screen(t.id, lines)
        }
        "interrupt_thread" => {
            let t = target(core, args)?;
            core.interrupt(t.id)?;
            Ok(format!("Interrupted Thread #{}.", t.number))
        }
        "stop_thread" => {
            let t = target(core, args)?;
            core.stop(t.id);
            Ok(format!("Stopped Thread #{}.", t.number))
        }
        "resume_thread" => {
            let t = target(core, args)?;
            core.resume(t.id)?;
            Ok(format!("Resumed Thread #{}.", t.number))
        }
        "move_thread" => {
            let t = target(core, args)?;
            let to = core.move_to_other(t.id)?;
            Ok(serde_json::to_string_pretty(&json!({
                "threadId": t.id,
                "number": t.number,
                "from": t.account,
                "to": to,
                "message": format!("Moved Thread #{} from {} to {}.", t.number, t.account, to),
            }))?)
        }
        "set_thread_config" => {
            let t = target(core, args)?;
            let cfg = config_of(args);
            core.set_config(t.id, &cfg)?;
            let updated = core.get(t.id).unwrap();
            Ok(serde_json::to_string_pretty(&json!({
                "threadId": updated.id,
                "model": updated.model,
                "effort": updated.effort,
            }))?)
        }
        "rename_thread" => {
            let t = target(core, args)?;
            let title = args["title"].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("title is required"))?;
            core.rename(t.id, title)?;
            let updated = core.get(t.id).unwrap();
            Ok(serde_json::to_string_pretty(&json!({
                "threadId": updated.id,
                "item": updated.item,
                "title": updated.title,
            }))?)
        }
        "archive_thread" => {
            let t = target(core, args)?;
            let archived = args["archived"].as_bool().unwrap_or(true);
            core.set_archived(t.id, archived);
            Ok(format!("{} Thread #{}.", if archived { "Archived" } else { "Unarchived" }, t.number))
        }
        "close_thread" => {
            let t = target(core, args)?;
            core.close(t.id);
            Ok(format!("Closed Thread #{}.", t.number))
        }
        _ => anyhow::bail!("unknown tool '{name}'"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::testing;
    use crate::threads::{SpawnReq, Status};

    struct Client {
        http: reqwest::Client,
        url: String,
        token: String,
        next: u64,
    }

    impl Client {
        async fn rpc(&mut self, method: &str, params: Value) -> Value {
            self.next += 1;
            let r = self
                .http
                .post(&self.url)
                .header("Authorization", format!("Bearer {}", self.token))
                .header("Accept", "application/json, text/event-stream")
                .json(&json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params }))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 200);
            r.json().await.unwrap()
        }
        async fn call(&mut self, name: &str, args: Value) -> (String, bool) {
            let r = self.rpc("tools/call", json!({ "name": name, "arguments": args })).await;
            let res = &r["result"];
            (res["content"][0]["text"].as_str().unwrap().to_string(), res["isError"] == true)
        }
    }

    const KEY: &str = "test-external-key";

    /// Returns the core, the spawner, the port and a worker thread's id.
    async fn setup() -> (Arc<Core>, Arc<testing::FakeSpawner>, tempfile::TempDir, u16, u32) {
        let (core, spawner, dir) = testing::core();
        core.set_external_key(KEY.into());
        let port = serve(core.clone(), None).await.unwrap();
        let w = core.spawn(SpawnReq { account: "sub".into(), task: Some("t".into()), ..Default::default() }).unwrap();
        (core, spawner, dir, port, w)
    }

    fn client(port: u16, token: String) -> Client {
        Client { http: reqwest::Client::new(), url: format!("http://127.0.0.1:{port}/mcp"), token, next: 0 }
    }

    #[tokio::test]
    async fn handshake_and_tools_by_caller() {
        let (core, _s, _d, port, w) = setup().await;
        let mut x = client(port, KEY.into());
        let init = x.rpc("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } })).await;
        assert_eq!(init["result"]["serverInfo"]["name"], "tandem");
        let r = x
            .http
            .post(&x.url)
            .header("Authorization", format!("Bearer {}", x.token))
            .json(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 202);
        let tools = x.rpc("tools/list", json!({})).await;
        let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            [
                "list_threads",
                "thread_status",
                "account_usage",
                "list_plan_items",
                "spawn_thread",
                "wait_for_threads",
                "send_to_thread",
                "get_thread_result",
                "read_thread_output",
                "interrupt_thread",
                "stop_thread",
                "resume_thread",
                "move_thread",
                "set_thread_config",
                "rename_thread",
                "archive_thread",
                "close_thread",
            ]
        );

        let mut wc = client(port, core.token_of(w).unwrap());
        let tools = wc.rpc("tools/list", json!({})).await;
        let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["show_images", "report_result"]);

        // A thread started from the window can show pictures, and that is all.
        let m = core.spawn(SpawnReq { role: Some(Role::Manual), account: "main".into(), cwd: Some(_d.path().to_string_lossy().into_owned()), ..Default::default() }).unwrap();
        let mut mc = client(port, core.token_of(m).unwrap());
        let tools = mc.rpc("tools/list", json!({})).await;
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 1);
        assert_eq!(tools["result"]["tools"][0]["name"], "show_images");
        let (_, err) = mc.call("report_result", json!({ "status": "done", "summary": "x" })).await;
        assert!(err, "nothing to report to");
        std::fs::write(_d.path().join("render.png"), b"png").unwrap();
        let (text, err) = mc.call("show_images", json!({ "images": [{ "path": "render.png" }] })).await;
        assert!(!err && text.contains("ember-gallery "), "{text}");
        let (_, err) = x.call("show_images", json!({ "images": [{ "path": "render.png" }] })).await;
        assert!(err, "the outside key has no chat to show into");

        let r = x.http.post(&x.url).header("Authorization", "Bearer nope").body("{}").send().await.unwrap();
        assert_eq!(r.status(), 401);
        let r = x.http.post(&x.url).body("{}").send().await.unwrap();
        assert_eq!(r.status(), 401, "an empty key is no key");
        let unknown = x.rpc("resources/list", json!({})).await;
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn outside_key_starts_a_worker_but_workers_and_key_stay_in_their_lane() {
        let (core, spawner, _d, port, w) = setup().await;
        let mut x = client(port, KEY.into());
        let (text, err) = x.call("spawn_thread", json!({ "task": "add mul() with a test", "title": "mul", "account": "sub", "effort": "low" })).await;
        assert!(!err, "{text}");
        assert!(text.contains("opus at low effort"), "{text}");
        let (_, err) = x.call("spawn_thread", json!({ "task": "x", "account": "sub", "effort": "huge" })).await;
        assert!(err, "a wrong effort is refused");
        let t = core.list().into_iter().find(|t| t.title == "mul").unwrap();
        assert_eq!(t.account, "sub");
        assert_eq!(t.role, Role::Worker);
        let (_, proc) = spawner.last();
        assert_eq!(*proc.sent.lock().unwrap(), ["add mul() with a test"]);

        // The key can't report as a worker or call unknown tools.
        let (_, err) = x.call("report_result", json!({ "status": "done", "summary": "x" })).await;
        assert!(err);
        let (_, err) = x.call("nope_tool", json!({ "thread_id": t.id })).await;
        assert!(err);
        let (_, err) = x.call("spawn_thread", json!({ "task": "x", "account": "nope" })).await;
        assert!(err, "unknown account");

        // A worker can't use any of the front-door tools.
        let mut wc = client(port, core.token_of(w).unwrap());
        for name in [
            "spawn_thread",
            "list_threads",
            "thread_status",
            "account_usage",
            "list_plan_items",
            "wait_for_threads",
            "send_to_thread",
            "get_thread_result",
            "read_thread_output",
            "interrupt_thread",
            "stop_thread",
            "resume_thread",
            "move_thread",
            "set_thread_config",
            "rename_thread",
            "archive_thread",
            "close_thread",
        ] {
            let (_, err) = wc.call(name, json!({ "task": "x", "account": "main", "thread_id": t.id, "thread_ids": [t.id], "message": "m", "title": "t" })).await;
            assert!(err, "{name} must be refused to a worker");
        }

        // The worker reports through its own token; the outside key reads it.
        let mut tc = client(port, core.token_of(t.id).unwrap());
        let (text, e) = tc.call("report_result", json!({ "status": "done", "summary": "mul() added, 1 test passes" })).await;
        assert!(!e, "{text}");
        let (text, _) = x.call("get_thread_result", json!({ "thread_id": t.id })).await;
        assert!(text.contains("mul() added"));
        *proc.screen.lock().unwrap() = "> all tests pass".into();
        let (text, _) = x.call("read_thread_output", json!({ "thread_id": t.id })).await;
        assert_eq!(text, "> all tests pass");
        let (_, err) = x.call("send_to_thread", json!({ "thread_id": t.id, "message": "also handle overflow", "model": "sonnet", "effort": "high" })).await;
        assert!(!err);
        let i = core.get(t.id).unwrap();
        assert_eq!((i.model.as_deref(), i.effort.as_deref()), (Some("sonnet"), Some("high")), "a message can switch the model first");
        assert_eq!(proc.controls.lock().unwrap()[0]["subtype"], "set_model");
        assert_eq!(proc.sent.lock().unwrap().last().unwrap(), "also handle overflow");
        let (text, _) = x.call("list_threads", json!({})).await;
        assert!(text.contains("\"mul\""));
        let list: Value = serde_json::from_str(&text).unwrap();
        let mine = list.as_array().unwrap().iter().find(|e| e["id"] == t.id).unwrap();
        assert_eq!(mine["state"], "working", "it was just sent a message");
        assert_eq!(mine["model"], "sonnet");
        assert_eq!(proc.controls.lock().unwrap()[0]["model"], "claude-sonnet-5-6");
        let (text, err) = x.call("thread_status", json!({ "thread_id": t.id })).await;
        assert!(!err, "{text}");
        let st: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((st["id"].as_u64(), st["account"].as_str()), (Some(t.id as u64), Some("sub")));
        assert_eq!(st["report"]["summary"], "mul() added, 1 test passes");
        assert!(st["lastActivity"].as_str().unwrap().contains('T'), "ISO time: {}", st["lastActivity"]);
        let (_, err) = x.call("thread_status", json!({ "thread_id": 999 })).await;
        assert!(err);
    }

    #[tokio::test]
    async fn items_spawn_thread_takes_an_item_of_the_folders_plan() {
        let (core, _s, d, port, _w) = setup().await;
        let a = d.path().join("A");
        std::fs::create_dir_all(&a).unwrap();
        core.set_plans(Arc::new(testing::FakePlans(vec![("A".into(), vec!["S003"])])));
        let mut x = client(port, KEY.into());
        let base = json!({ "task": "do it", "account": "sub", "cwd": a.to_string_lossy(), "title": "Projects" });
        let (text, err) = x.call("spawn_thread", base.clone()).await;
        assert!(!err && text.contains("\"title\": \"Projects\""), "an item is welcome, never demanded: {text}");
        let mut with = base.clone();
        with["item"] = "S009".into();
        let (text, err) = x.call("spawn_thread", with.clone()).await;
        assert!(err && text.contains("S009"), "{text}");
        with["item"] = "S003".into();
        let (text, err) = x.call("spawn_thread", with).await;
        assert!(!err && text.contains("S003 Projects"), "{text}");
        let tools = x.rpc("tools/list", json!({})).await;
        let spawn_tool = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "spawn_thread").unwrap();
        assert!(spawn_tool["inputSchema"]["properties"]["item"].is_object());
        // allow_unsorted lets an orchestrator spawn ad-hoc work even in a folder with a plan.
        let mut adhoc = base.clone();
        adhoc["allow_unsorted"] = true.into();
        let (text, err) = x.call("spawn_thread", adhoc).await;
        assert!(!err, "{text}");
        let (text, _) = x.call("list_threads", json!({})).await;
        assert!(text.contains("\"item\": \"S003\""), "{text}");
    }

    #[tokio::test]
    async fn orchestrator_full_control_usage_auto_wait_move_and_lifecycle() {
        let (core, _s, d, port, w) = setup().await;
        // Mark `sub` as heavily utilized so `auto` picks `main`.
        let now = crate::threads::now_ms();
        core.usage.on_limits(
            "sub",
            crate::usage::Limits {
                five_hour: Some(crate::usage::Window { utilization: 1.0, resets_at: now + 3_600_000 }),
                seven_day: Some(crate::usage::Window { utilization: 0.5, resets_at: now + 86_400_000 }),
                seen_at: now,
            },
        );
        core.usage.on_limits(
            "main",
            crate::usage::Limits {
                five_hour: Some(crate::usage::Window { utilization: 0.1, resets_at: now + 3_600_000 }),
                seven_day: Some(crate::usage::Window { utilization: 0.1, resets_at: now + 86_400_000 }),
                seen_at: now,
            },
        );

        let mut x = client(port, KEY.into());
        let (text, err) = x.call("account_usage", json!({})).await;
        assert!(!err, "{text}");
        let usage: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(usage["recommended"], "main");

        // Auto-spawn routes to main.
        let (text, err) = x.call("spawn_thread", json!({ "task": "auto task", "account": "auto", "title": "Auto" })).await;
        assert!(!err, "{text}");
        let spawned: Value = serde_json::from_str(&text).unwrap();
        let tid = spawned["threadId"].as_u64().unwrap() as u32;
        assert_eq!(spawned["account"], "main");

        // Worker reports done -> wait_for_threads returns immediately as settled.
        let mut tc = client(port, core.token_of(tid).unwrap());
        let (_, err) = tc.call("report_result", json!({ "status": "done", "summary": "all good" })).await;
        assert!(!err);
        let (text, err) = x.call("wait_for_threads", json!({ "thread_ids": [tid], "timeout_seconds": 5 })).await;
        assert!(!err, "{text}");
        let waited: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(waited["allSettled"], true);
        assert_eq!(waited["threads"][0]["report"]["summary"], "all good");

        // Config, rename, interrupt, move, stop, resume, archive, close.
        let (text, err) = x.call("set_thread_config", json!({ "thread_id": tid, "model": "opus", "effort": "high" })).await;
        assert!(!err, "{text}");
        let (text, err) = x.call("rename_thread", json!({ "thread_id": tid, "title": "New Title" })).await;
        assert!(!err && text.contains("New Title"), "{text}");
        let (_, err) = x.call("interrupt_thread", json!({ "thread_id": tid })).await;
        assert!(!err);
        let (text, err) = x.call("move_thread", json!({ "thread_id": tid })).await;
        assert!(!err, "{text}");
        let moved: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(moved["to"], "sub");
        let (_, err) = x.call("stop_thread", json!({ "thread_id": tid })).await;
        assert!(!err);
        let (_, err) = x.call("send_to_thread", json!({ "thread_id": tid, "message": "back again", "resume": true })).await;
        assert!(!err);
        let (_, err) = x.call("archive_thread", json!({ "thread_id": tid, "archived": true })).await;
        assert!(!err);
        assert!(core.get(tid).unwrap().archived);
        let (_, err) = x.call("resume_thread", json!({ "thread_id": tid })).await;
        assert!(!err);
        assert!(!core.get(tid).unwrap().archived);
        let (_, err) = x.call("close_thread", json!({ "thread_id": tid })).await;
        assert!(!err);
        assert!(core.get(tid).is_none());

        // list_plan_items works natively on a folder with PROGRESS.md.
        core.set_plans(Arc::new(crate::items::NativePlans));
        let p = d.path().join("P");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("PROGRESS.md"), "# 1 · A\n## 1.1 · B\n### [ ] 1.1.1 · C\n> id: S001\n").unwrap();
        let (text, err) = x.call("list_plan_items", json!({ "cwd": p.to_string_lossy() })).await;
        assert!(!err, "{text}");
        let plan: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(plan["hasPlan"], true);
        assert_eq!(plan["items"][0]["id"], "S001");
        let _ = w;
    }

    #[tokio::test]
    async fn fixes_spawn_thread_takes_a_fix() {
        let (core, _s, d, port, _w) = setup().await;
        let a = d.path().join("A");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("project.toml"), "name = \"A\"\n").unwrap();
        std::fs::write(a.join("FIXES.md"), "## [ ] F002 · City textured\n").unwrap();
        core.set_plans(Arc::new(testing::FakePlans(vec![("A".into(), vec!["S003"])])));
        let mut x = client(port, KEY.into());
        let mut args = json!({ "task": "do it", "account": "sub", "cwd": a.to_string_lossy(), "title": "City textured", "item": "F009" });
        let (text, err) = x.call("spawn_thread", args.clone()).await;
        assert!(err && text.contains("add it to FIXES.md first"), "{text}");
        args["item"] = "F002".into();
        let (text, err) = x.call("spawn_thread", args).await;
        assert!(!err && text.contains("F002 City textured"), "{text}");
        let (text, _) = x.call("list_threads", json!({})).await;
        assert!(text.contains("\"item\": \"F002\""), "{text}");
    }

    // A worker reports through the front door and ends its turn: the list stops saying
    // `running: true` for it, and the outside caller's next message resumes it (no `resume` flag:
    // the bridge's follow-up jobs and the phone's "Continue Thread" send plainly).
    #[tokio::test]
    async fn a_finished_worker_stops_running_and_a_message_resumes_it() {
        let (core, spawner, _d, port, w) = setup().await;
        let (_, proc) = spawner.last();
        let mut wc = client(port, core.token_of(w).unwrap());
        let (_, err) = wc.call("report_result", json!({ "status": "done", "summary": "all good" })).await;
        assert!(!err);
        proc.emit(crate::chat::ProcEvent::TurnEnded { error: false });
        let mut x = client(port, KEY.into());
        let (text, err) = x.call("list_threads", json!({})).await;
        assert!(!err, "{text}");
        let list: Value = serde_json::from_str(&text).unwrap();
        let t = list.as_array().unwrap().iter().find(|t| t["id"] == w).unwrap();
        assert_eq!((t["state"].as_str(), t["running"].as_bool(), t["resumable"].as_bool()), (Some("done"), Some(false), Some(true)));
        let (text, err) = x.call("send_to_thread", json!({ "thread_id": w, "message": "one more check" })).await;
        assert!(!err, "{text}");
        let (_, again) = spawner.last();
        assert_eq!(*again.sent.lock().unwrap(), ["one more check"]);
        let (text, _) = x.call("thread_status", json!({ "thread_id": w })).await;
        let s: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((s["state"].as_str(), s["running"].as_bool()), (Some("working"), Some(true)));
    }

    #[tokio::test]
    async fn hook_endpoint_sets_status() {
        let (core, _s, _d, port, master) = setup().await;
        let tok = core.token_of(master).unwrap();
        let http = reqwest::Client::new();
        let r = http
            .post(format!("http://127.0.0.1:{port}/hook/{tok}"))
            .body(r#"{"hook_event_name":"UserPromptSubmit","session_id":"x","prompt":"hi"}"#)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        assert_eq!(r.text().await.unwrap(), "", "a hook's output would go into the conversation");
        assert_eq!(core.get(master).unwrap().status, Status::Running);
        let r = http.post(format!("http://127.0.0.1:{port}/hook/wrong")).body("{}").send().await.unwrap();
        assert_eq!(r.status(), 401);
    }
}
