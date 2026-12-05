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
    let accounts: Vec<String> = core.settings().accounts.iter().map(|a| a.id.clone()).collect();
    let id = json!({ "type": "integer", "description": "The thread's id (from spawn_thread or list_threads)." });
    let model = json!({ "type": "string", "description": "The model: opus, sonnet, haiku, or a full model name. Default: the one last chosen in the app (Sonnet unless changed)." });
    let effort = json!({ "type": "string", "enum": crate::threads::EFFORTS, "description": "How hard it thinks. Default: the one last chosen in the app (medium unless changed)." });
    json!([
        { "name": "list_threads",
          "description": STATUS_TEXT_LIST,
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "thread_status",
          "description": "One thread's state, the same fields as one entry of list_threads.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "spawn_thread",
          "description": "Start a worker thread: a new Claude Code session that gets `task` as its first prompt and starts working at once. It shows in the app's sidebar of its account. It ends by calling report_result. Returns its id.",
          "inputSchema": { "type": "object", "properties": {
              "task": { "type": "string", "description": "The whole brief: goal, files, constraints, how to check it. The worker knows nothing else." },
              "item": { "type": "string", "description": "The item of the folder's PROGRESS.md the thread works under, like S023, or a fix of its FIXES.md, like F002. Required when the folder has a plan." },
              "title": { "type": "string", "description": "A short name, at most 4 words; the title becomes 'S023 Short name'. Default: from the task." },
              "account": { "type": "string", "enum": accounts, "description": "Which account runs it." },
              "cwd": { "type": "string", "description": "Folder to work in; default: the app's project folder." },
              "model": model,
              "effort": effort
          }, "required": ["task", "account"] } },
        { "name": "send_to_thread",
          "description": "Send a thread a message: a follow-up, a correction, an answer to its question. If it is busy the message is queued after its current turn.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "message": { "type": "string" },
              "model": { "type": "string", "description": "Switch the thread to this model first (it keeps its conversation). Default: unchanged." },
              "effort": { "type": "string", "enum": crate::threads::EFFORTS, "description": "Switch its effort first. Default: unchanged." } }, "required": ["thread_id", "message"] } },
        { "name": "get_thread_result",
          "description": "A thread's status, its last report_result and the last message it wrote (from its transcript).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "read_thread_output",
          "description": "The last lines of a thread's conversation as text: what a person would see (its messages, `● Tool(...)` calls with `⎿` results, a question, an error).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "lines": { "type": "integer", "description": "Default 80, max 400." } }, "required": ["thread_id"] } },
    ])
}

const SHOW_TEXT: &str = "Show the person pictures: large, in the middle of the chat, with < and > between them when there are several. Use it whenever you have made or changed something they should look at (a render, a screenshot, a chart, a mock-up), and when they ask to see a picture. Reading a file only shows them a small thumbnail.";

const STATUS_TEXT_LIST: &str = "Every thread in the app, as data (from what the app tracks, not from its screen): id, number, title, account, state (working; waiting = for a person; done = reported done, blocked or failed and given nothing since, see report; idle = running, its turn over; ended = its process is not running; limited = usage limit hit and its reset not come yet), status (the app's own word), running, busy, limit (when one was hit: resetsAt, ISO with offset; resetKnown = Claude Code named it, else 5 hours after seenAt; passed = the reset has come, so the limit is stale), lastActivity (ISO), model, effort, context (used tokens, window, cost in USD), cwd, worktree, report (status, summary, at), now.";

fn config_of(args: &Value) -> crate::threads::Config {
    let s = |k: &str| args[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    crate::threads::Config { model: s("model"), effort: s("effort") }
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
        "spawn_thread" => {
            let task = args["task"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("task is required"))?;
            let account = args["account"].as_str().unwrap_or("").to_string();
            // Reading the plan runs Python: off the server's own threads.
            let (c, cwd) = (core.clone(), args["cwd"].as_str().map(String::from).filter(|c| !c.is_empty()).unwrap_or_else(|| core.default_cwd()));
            let (item, name, text, folder) = (args["item"].as_str().map(String::from), args["title"].as_str().map(String::from), task.to_string(), cwd.clone());
            let (item, title) = tokio::task::spawn_blocking(move || c.item_title(&folder, item.as_deref(), name.as_deref(), Some(&text))).await??;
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
            Ok(format!(
                "Started Thread #{} '{}' (thread_id {}) on the {} account, {} at {} effort.",
                t.number,
                t.title,
                t.id,
                t.account,
                t.model.as_deref().unwrap_or("the default model"),
                t.effort.as_deref().unwrap_or("default")
            ))
        }
        "send_to_thread" => {
            let t = target(core, args)?;
            let message = args["message"].as_str().filter(|m| !m.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("message is required"))?;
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
        assert_eq!(names, ["list_threads", "thread_status", "spawn_thread", "send_to_thread", "get_thread_result", "read_thread_output"]);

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
        assert!(text.contains("sonnet at low effort"), "{text}");
        let (_, err) = x.call("spawn_thread", json!({ "task": "x", "account": "sub", "effort": "huge" })).await;
        assert!(err, "a wrong effort is refused");
        let t = core.list().into_iter().find(|t| t.title == "mul").unwrap();
        assert_eq!(t.account, "sub");
        assert_eq!(t.role, Role::Worker);
        let (_, proc) = spawner.last();
        assert_eq!(*proc.sent.lock().unwrap(), ["add mul() with a test"]);

        // The key can't report as a worker, and can't use tools it was never given.
        let (_, err) = x.call("report_result", json!({ "status": "done", "summary": "x" })).await;
        assert!(err);
        let (_, err) = x.call("stop_thread", json!({ "thread_id": t.id })).await;
        assert!(err);
        let (_, err) = x.call("move_thread", json!({ "thread_id": t.id })).await;
        assert!(err);
        let (_, err) = x.call("spawn_thread", json!({ "task": "x", "account": "nope" })).await;
        assert!(err, "unknown account");

        // A worker can't use the front-door tools.
        let mut wc = client(port, core.token_of(w).unwrap());
        for name in ["spawn_thread", "list_threads", "thread_status", "send_to_thread", "get_thread_result", "read_thread_output"] {
            let (_, err) = wc.call(name, json!({ "task": "x", "account": "main", "thread_id": t.id, "message": "m" })).await;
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
        let (_, err) = x.call("send_to_thread", json!({ "thread_id": t.id, "message": "also handle overflow", "model": "opus", "effort": "high" })).await;
        assert!(!err);
        let i = core.get(t.id).unwrap();
        assert_eq!((i.model.as_deref(), i.effort.as_deref()), (Some("opus"), Some("high")), "a message can switch the model first");
        assert_eq!(proc.controls.lock().unwrap()[0]["subtype"], "set_model");
        assert_eq!(proc.sent.lock().unwrap().last().unwrap(), "also handle overflow");
        let (text, _) = x.call("list_threads", json!({})).await;
        assert!(text.contains("\"mul\""));
        let list: Value = serde_json::from_str(&text).unwrap();
        let mine = list.as_array().unwrap().iter().find(|e| e["id"] == t.id).unwrap();
        assert_eq!(mine["state"], "working", "it was just sent a message");
        assert_eq!(mine["model"], "opus");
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
        assert!(err && text.contains("item"), "{text}");
        let mut with = base.clone();
        with["item"] = "S009".into();
        let (text, err) = x.call("spawn_thread", with.clone()).await;
        assert!(err && text.contains("S009"), "{text}");
        with["item"] = "S003".into();
        let (text, err) = x.call("spawn_thread", with).await;
        assert!(!err && text.contains("S003 Projects"), "{text}");
        let tools = x.rpc("tools/list", json!({})).await;
        assert!(tools["result"]["tools"][2]["inputSchema"]["properties"]["item"].is_object());
        let (text, _) = x.call("list_threads", json!({})).await;
        assert!(text.contains("\"item\": \"S003\""), "{text}");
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
