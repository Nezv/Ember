//! The app's local HTTP server on 127.0.0.1:<random port>:
//! - `POST /mcp`: an MCP server (Streamable HTTP transport, JSON responses, no sessions). The
//!   bearer token says which thread calls, and so which tools it gets: a Master orchestrates,
//!   a worker reports.
//! - `POST /hook/<token>`: Claude Code hooks (see hooks.rs).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Value, json};

use crate::hooks;
use crate::threads::{Core, Role, SpawnReq, ThreadInfo};

pub const WAIT_DEFAULT_S: u64 = 240;
/// Kept under the five minutes an HTTP client may wait for response headers; the Master calls again.
pub const WAIT_MAX_S: u64 = 280;

pub fn router(core: Arc<Core>) -> Router {
    Router::new()
        .route("/mcp", post(mcp_post).get(not_allowed).delete(not_allowed))
        .route("/hook/{token}", post(hook_post))
        .with_state(core)
}

/// Starts the server on a free port and tells the core which.
pub async fn serve(core: Arc<Core>) -> anyhow::Result<u16> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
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
    let Some(caller) = core.by_token(token) else {
        return (StatusCode::UNAUTHORIZED, "unknown thread").into_response();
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

fn tools_for(caller: &ThreadInfo, core: &Core) -> Value {
    if caller.role != Role::Master {
        return json!([{
            "name": "report_result",
            "description": "Tell your Master you are finished (or stuck). Call it once at the end of the task, then stop. Use status 'done' when the task is complete and checked, 'blocked' when you need a decision or something you can't get, 'failed' when it can't be done. The summary is what the Master reads first: what you changed (files, functions), how you checked it, anything left.",
            "inputSchema": { "type": "object", "properties": {
                "status": { "type": "string", "enum": ["done", "blocked", "failed"] },
                "summary": { "type": "string", "description": "A few lines: what was done and how it was checked." },
                "details": { "type": "string", "description": "Optional: longer notes, test output, open questions." }
            }, "required": ["status", "summary"] }
        }]);
    }
    let mut accounts: Vec<String> = core.settings().accounts.iter().map(|a| a.id.clone()).collect();
    accounts.insert(0, "self".into());
    let id = json!({ "type": "integer", "description": "The thread's id (from spawn_thread or list_threads)." });
    json!([
        { "name": "list_threads",
          "description": "Every thread in the app: id, number, account, title, status (starting, running, idle, attention = waiting for a person, done, blocked, failed, limited = usage limit hit, exited), its last report.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "spawn_thread",
          "description": "Start a worker thread: a new Claude Code session that gets `task` as its first prompt and starts working at once. It shows in the app's sidebar of its account. It ends by calling report_result. Returns its id.",
          "inputSchema": { "type": "object", "properties": {
              "task": { "type": "string", "description": "The whole brief: goal, files, constraints, how to check it. The worker knows nothing else about this conversation." },
              "title": { "type": "string", "description": "A short name for the sidebar (a few words)." },
              "account": { "type": "string", "enum": accounts, "description": "Which account runs it: 'self' (yours, the default) or the other one, to spread usage or when yours is limited." },
              "cwd": { "type": "string", "description": "Folder to work in; default: yours." }
          }, "required": ["task"] } },
        { "name": "send_to_thread",
          "description": "Type a message into a thread's prompt and press Enter: a follow-up, a correction, an answer to its question. If it is busy the message is queued after its current turn.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "message": { "type": "string" } }, "required": ["thread_id", "message"] } },
        { "name": "wait_for_threads",
          "description": format!("Wait until each thread has settled (reported, gone idle, needs a person, hit its limit or ended), at most timeout_s seconds (default {WAIT_DEFAULT_S}, max {WAIT_MAX_S}). Returns each thread's status and report; those with settled=false are still working: call again to keep waiting."),
          "inputSchema": { "type": "object", "properties": {
              "thread_ids": { "type": "array", "items": { "type": "integer" } },
              "timeout_s": { "type": "integer" }
          }, "required": ["thread_ids"] } },
        { "name": "get_thread_result",
          "description": "A thread's last report_result and the last message it wrote (from its transcript).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "read_thread_output",
          "description": "The last lines of a thread's terminal as text: what a person would see (progress, a question, an error).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id, "lines": { "type": "integer", "description": "Default 80, max 400." } }, "required": ["thread_id"] } },
        { "name": "stop_thread",
          "description": "End a thread's process. It stays listed and its conversation can be resumed.",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
        { "name": "move_thread",
          "description": "Move a thread to the other account and continue its conversation there (for a thread whose account hit its usage limit).",
          "inputSchema": { "type": "object", "properties": { "thread_id": id }, "required": ["thread_id"] } },
    ])
}

/// The thread a Master names, if it may act on it.
fn target(core: &Core, args: &Value) -> anyhow::Result<ThreadInfo> {
    let id = args["thread_id"].as_u64().ok_or_else(|| anyhow::anyhow!("thread_id must be a number"))? as u32;
    let t = core.get(id).ok_or_else(|| anyhow::anyhow!("no thread {id}; list_threads shows them"))?;
    if t.role == Role::Master {
        anyhow::bail!("thread {id} is a Master; Masters can't be driven by tools");
    }
    Ok(t)
}

pub async fn call_tool(core: &Arc<Core>, caller: &ThreadInfo, name: &str, args: &Value) -> anyhow::Result<String> {
    if name == "report_result" {
        if caller.role == Role::Master {
            anyhow::bail!("report_result is for worker threads");
        }
        let status = args["status"].as_str().unwrap_or("");
        let summary = args["summary"].as_str().unwrap_or("").to_string();
        let details = args["details"].as_str().map(String::from);
        core.report(caller.id, status, &summary, details)?;
        return Ok("Reported. Your Master has it; stop here unless it sends you more.".into());
    }
    if caller.role != Role::Master {
        anyhow::bail!("unknown tool '{name}'");
    }
    match name {
        "list_threads" => {
            let list: Vec<Value> = core
                .list()
                .into_iter()
                .map(|t| {
                    json!({
                        "id": t.id, "number": t.number, "role": t.role, "account": t.account, "title": t.title,
                        "status": t.status, "busy": t.busy, "parent": t.parent, "cwd": t.cwd, "report": t.report,
                        "you": t.id == caller.id,
                    })
                })
                .collect();
            Ok(serde_json::to_string_pretty(&list)?)
        }
        "spawn_thread" => {
            let task = args["task"].as_str().filter(|t| !t.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("task is required"))?;
            let account = match args["account"].as_str().unwrap_or("self") {
                "self" | "" => caller.account.clone(),
                a => a.to_string(),
            };
            let id = core.spawn(SpawnReq {
                role: Some(Role::Worker),
                account,
                origin: Some(caller.account.clone()),
                parent: Some(caller.id),
                title: args["title"].as_str().map(String::from),
                task: Some(task.to_string()),
                cwd: args["cwd"].as_str().map(String::from).or_else(|| Some(caller.cwd.clone())),
            })?;
            let t = core.get(id).unwrap();
            Ok(format!(
                "Spawned Thread #{} '{}' (thread_id {}) on the {} account; it is working on the task. Call wait_for_threads([{}]) to wait for its report.",
                t.number, t.title, t.id, t.account, t.id
            ))
        }
        "send_to_thread" => {
            let t = target(core, args)?;
            let message = args["message"].as_str().filter(|m| !m.trim().is_empty()).ok_or_else(|| anyhow::anyhow!("message is required"))?;
            core.send_message(t.id, message).await?;
            Ok(format!("Sent to Thread #{}. Call wait_for_threads([{}]) for its answer.", t.number, t.id))
        }
        "wait_for_threads" => {
            let ids: Vec<u32> = args["thread_ids"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("thread_ids must be a list of ids"))?
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as u32))
                .collect();
            if ids.is_empty() {
                anyhow::bail!("thread_ids is empty");
            }
            let secs = args["timeout_s"].as_u64().unwrap_or(WAIT_DEFAULT_S).clamp(1, WAIT_MAX_S);
            let items = core.wait(&ids, Duration::from_secs(secs)).await;
            let pending = items.iter().filter(|i| !i.settled).count();
            let mut text = serde_json::to_string_pretty(&items)?;
            if pending > 0 {
                text.push_str(&format!("\n\n{pending} still working after {secs} s: call wait_for_threads again (or read_thread_output to look)."));
            }
            Ok(text)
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
        "stop_thread" => {
            let t = target(core, args)?;
            core.stop(t.id);
            Ok(format!("Stopped Thread #{}.", t.number))
        }
        "move_thread" => {
            let t = target(core, args)?;
            let to = core.move_to_other(t.id)?;
            Ok(format!("Thread #{} now runs on the {to} account, on the same conversation. Send it a message to carry on (send_to_thread).", t.number))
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

    async fn setup() -> (Arc<Core>, Arc<testing::FakeSpawner>, tempfile::TempDir, u16, u32) {
        let (core, spawner, dir) = testing::core();
        let port = serve(core.clone()).await.unwrap();
        core.start_masters(None, false).unwrap();
        let master = core.list().into_iter().find(|t| t.role == Role::Master && t.account == "main").unwrap().id;
        (core, spawner, dir, port, master)
    }

    fn client(core: &Core, port: u16, id: u32) -> Client {
        Client { http: reqwest::Client::new(), url: format!("http://127.0.0.1:{port}/mcp"), token: core.token_of(id).unwrap(), next: 0 }
    }

    #[tokio::test]
    async fn handshake_and_tools_by_role() {
        let (core, _s, _d, port, master) = setup().await;
        let mut m = client(&core, port, master);
        let init = m.rpc("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } })).await;
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(init["result"]["serverInfo"]["name"], "tandem");
        // A notification is accepted with no body.
        let r = m
            .http
            .post(&m.url)
            .header("Authorization", format!("Bearer {}", m.token))
            .json(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 202);
        let tools = m.rpc("tools/list", json!({})).await;
        let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["list_threads", "spawn_thread", "send_to_thread", "wait_for_threads", "get_thread_result", "read_thread_output", "stop_thread", "move_thread"]);

        let w = core.spawn(SpawnReq { account: "sub".into(), task: Some("t".into()), ..Default::default() }).unwrap();
        let mut wc = client(&core, port, w);
        let tools = wc.rpc("tools/list", json!({})).await;
        assert_eq!(tools["result"]["tools"][0]["name"], "report_result");
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 1);
        let (_, err) = wc.call("spawn_thread", json!({ "task": "x" })).await;
        assert!(err);

        let r = m.http.post(&m.url).header("Authorization", "Bearer nope").body("{}").send().await.unwrap();
        assert_eq!(r.status(), 401);
        let unknown = m.rpc("resources/list", json!({})).await;
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn master_spawns_waits_reads_and_corrects_a_cross_account_worker() {
        let (core, spawner, _d, port, master) = setup().await;
        let mut m = client(&core, port, master);
        let (text, err) = m.call("spawn_thread", json!({ "task": "add mul() with a test", "title": "mul", "account": "sub" })).await;
        assert!(!err, "{text}");
        let w = core.list().into_iter().find(|t| t.title == "mul").unwrap();
        assert_eq!(w.account, "sub");
        assert_eq!(w.origin.as_deref(), Some("main"));
        assert_eq!(w.parent, Some(master));
        assert_eq!(w.number, 1);
        let (spec, proc) = spawner.last();
        assert_eq!(spec.args.last().unwrap(), "add mul() with a test");
        assert!(!spec.env.set.iter().any(|(k, _)| k == "MCP_TOOL_TIMEOUT"));

        // The worker reports through its own token while the Master waits.
        let core2 = core.clone();
        let wid = w.id;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let mut wc = client(&core2, port, wid);
            let (t, e) = wc.call("report_result", json!({ "status": "done", "summary": "mul() added, 1 test passes" })).await;
            assert!(!e, "{t}");
        });
        let (text, err) = m.call("wait_for_threads", json!({ "thread_ids": [w.id], "timeout_s": 10 })).await;
        assert!(!err);
        let items: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(items[0]["settled"], true);
        assert_eq!(items[0]["report"]["summary"], "mul() added, 1 test passes");
        assert_eq!(core.get(w.id).unwrap().status, Status::Done);

        let (text, _) = m.call("get_thread_result", json!({ "thread_id": w.id })).await;
        assert!(text.contains("mul() added"));

        *proc.screen.lock().unwrap() = "> all tests pass".into();
        let (text, _) = m.call("read_thread_output", json!({ "thread_id": w.id })).await;
        assert_eq!(text, "> all tests pass");

        let (_, err) = m.call("send_to_thread", json!({ "thread_id": w.id, "message": "also handle overflow" })).await;
        assert!(!err);
        assert!(String::from_utf8_lossy(&proc.written.lock().unwrap()).contains("also handle overflow"));
        assert!(core.get(w.id).unwrap().busy);
        let (text, _) = m.call("wait_for_threads", json!({ "thread_ids": [w.id], "timeout_s": 1 })).await;
        assert!(text.contains("still working"));

        let (text, _) = m.call("list_threads", json!({})).await;
        assert!(text.contains("\"mul\""));

        let (_, err) = m.call("send_to_thread", json!({ "thread_id": master, "message": "x" })).await;
        assert!(err, "a Master can't drive a Master");
        let (_, err) = m.call("stop_thread", json!({ "thread_id": w.id })).await;
        assert!(!err);
        assert_eq!(core.get(w.id).unwrap().status, Status::Exited);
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
