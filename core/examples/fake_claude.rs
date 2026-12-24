//! A stand-in for claude.exe, for the window's workflow tests (`ui_harness`, `test/ui/`): it speaks
//! the same stream-json as `claude -p --input-format stream-json --output-format stream-json`,
//! answers every message with "Echo: <text>" (one with "keep working" in it starts a turn that
//! goes on until it is stopped or the process ends), writes a transcript where the real CLI would (so a
//! move to the other account and a resume find it). A message with pictures is echoed with how
//! many it saw; "read a picture" reads one (a Read step whose result is the picture, as the CLI
//! sends it); "show pictures" writes two into its folder and calls the real `show_images` tool of
//! the front door. It notes every launch (its account folder,
//! its arguments, its folder) in the file `EMBER_FAKE_LOG` names. No network, no model.
//!
//! What else a message can ask of it: "make a plan" (a task list, one done, one going on, held),
//! "ask me" (a question with options; the answer is echoed), "use a subagent" (one that works on,
//! held), "propose workers" and "start the threads" (the real `start_threads` tool, with a card to Run or at
//! once), "delete the threads 3 4" (the real `delete_threads`), "report done" (the real `report_result`), "hit the limit", "fill the context" (it is compacted first). As `codex exec …` it answers a turn the way Codex does, as
//! `agy …` the way Gemini does ("dispatch block" in a message answers with one).

use std::io::{BufRead, Write};

use serde_json::{Value, json};

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

/// A red square, 64 x 64.
const RED: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAb0lEQVR4nO3PAQkAAAyEwO9feoshgnABdLep8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3IPanc8OLDQitxAAAAAElFTkSuQmCC";

fn svg(colour: &str, word: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="900" height="560"><rect width="900" height="560" fill="{colour}"/><text x="450" y="300" font-size="90" text-anchor="middle" fill="white">{word}</text></svg>"#)
}

/// One call of a tool on the front door the launch was given (`--mcp-config`): its answer's text.
fn call_tool(args: &[String], name: &str, arguments: Value) -> String {
    let file = arg_after(args, "--mcp-config").unwrap_or_default();
    let config: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap_or_default()).unwrap_or_default();
    let server = &config["mcpServers"]["threads"];
    let url = server["url"].as_str().unwrap_or_default().trim_start_matches("http://");
    let (host, path) = url.split_once('/').unwrap_or((url, "mcp"));
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } }).to_string();
    let Ok(mut s) = std::net::TcpStream::connect(host) else { return "no front door".into() };
    let auth = server["headers"]["Authorization"].as_str().unwrap_or_default();
    let _ = write!(s, "POST /{path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {auth}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let mut answer = String::new();
    let _ = std::io::Read::read_to_string(&mut s, &mut answer);
    let json: Value = answer.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or_default();
    json["result"]["content"][0]["text"].as_str().unwrap_or("no answer").to_string()
}

fn note_launch(args: &[String], extra: Value) {
    if let Ok(log) = std::env::var("EMBER_FAKE_LOG") {
        let cwd = std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut line = json!({ "configDir": "", "session": "", "resume": args.iter().any(|a| a == "resume" || a == "--conversation"), "cwd": cwd, "args": args });
        for (k, v) in extra.as_object().into_iter().flatten() {
            line[k] = v.clone();
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn stdin_all() -> String {
    let mut s = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
    s
}

fn hold() -> ! {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// `codex exec --json …`: one turn.
fn codex(args: &[String]) {
    if args[0] == "app-server" {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let v: Value = serde_json::from_str(&line).unwrap_or_default();
            match v["method"].as_str() {
                Some("initialize") => println!("{}", json!({ "id": 1, "result": {} })),
                Some("account/rateLimits/read") => println!("{}", json!({ "id": 2, "result": { "rateLimits": { "primary": { "usedPercent": 20, "windowDurationMins": 300, "resetsAt": 4102444800u64 }, "secondary": { "usedPercent": 35, "windowDurationMins": 10080, "resetsAt": 4102444800u64 } } } })),
                _ => {}
            }
        }
        return;
    }
    note_launch(args, json!({ "provider": "codex" }));
    let prompt = stdin_all();
    println!("{}", json!({ "type": "thread.started", "thread_id": "codex-session-1" }));
    println!("{}", json!({ "type": "turn.started" }));
    println!("{}", json!({ "type": "item.started", "item": { "id": "item_1", "type": "command_execution", "command": "powershell.exe -Command 'echo one'", "aggregated_output": "", "exit_code": null, "status": "in_progress" } }));
    if prompt.contains("keep working") {
        hold();
    }
    println!("{}", json!({ "type": "item.completed", "item": { "id": "item_1", "type": "command_execution", "command": "powershell.exe -Command 'echo one'", "aggregated_output": "one\r\n", "exit_code": 0, "status": "completed" } }));
    println!("{}", json!({ "type": "item.completed", "item": { "id": "item_2", "type": "agent_message", "text": format!("Codex echo: {prompt}") } }));
    println!("{}", json!({ "type": "turn.completed", "usage": { "input_tokens": 900, "output_tokens": 10 } }));
}

/// `agy …`: its lists, or one turn.
fn agy(args: &[String]) {
    match args[0].as_str() {
        "models" => {
            println!("gemini-4-neon-high\tGemini Neon (High)\ngemini-4-neon-low\tGemini Neon (Low)\ngemini-4-carbon-medium\tGemini Carbon (Medium)");
            return;
        }
        "usage" => {
            println!("Gemini Models   Weekly Limit Remaining   63%\nGemini Models   Five Hour Limit Remaining   90%");
            return;
        }
        _ => {}
    }
    note_launch(args, json!({ "provider": "gemini" }));
    let line = stdin_all();
    let said: Value = serde_json::from_str(line.lines().next().unwrap_or("")).unwrap_or_default();
    let prompt = said["message"]["content"].as_str().unwrap_or("");
    let own = prompt.rsplit("</workstation>").next().unwrap_or(prompt).trim();
    let step = |v: Value| println!("{}", json!({ "event": "step_update", "step_update": v }));
    println!("{}", json!({ "event": "init", "conversation_id": "gemini-conversation-1", "init": {} }));
    step(json!({ "step_index": 1, "state": "ACTIVE", "step_type": "tool", "tool_name": "run_command", "tool_info": { "name": "run_command", "parameters": { "CommandLine": "echo one" } } }));
    step(json!({ "step_index": 1, "state": "DONE", "step_type": "tool", "tool_name": "run_command", "tool_info": { "name": "run_command", "parameters": { "CommandLine": "echo one" }, "output": "one" } }));
    let reply = if own.contains("dispatch block") {
        "Here is the split.\n```dispatch\n{\"summary\":\"Two parts\",\"workers\":[{\"title\":\"Lamp worker\",\"brief\":\"Mend the lamp, report done\",\"model\":\"haiku\"}]}\n```\nPress Run.".to_string()
    } else {
        format!("Gemini echo: {own}")
    };
    step(json!({ "step_index": 2, "state": "ACTIVE", "step_type": "agent_response", "text_delta": reply }));
    step(json!({ "step_index": 2, "state": "DONE", "step_type": "agent_response" }));
    println!("{}", json!({ "event": "result", "result": { "conversation_id": "gemini-conversation-1", "status": "SUCCESS", "response": reply, "usage": { "input_tokens": 10, "output_tokens": 5 } } }));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("exec" | "app-server") => return codex(&args),
        Some("models" | "usage") => return agy(&args),
        _ if args.iter().any(|a| a == "-p=") => return agy(&args),
        _ => {}
    }
    let config = std::env::var("CLAUDE_CONFIG_DIR").unwrap_or_default();
    let session = arg_after(&args, "--session-id").or_else(|| arg_after(&args, "--resume")).unwrap_or_else(|| "no-session".into());
    let mut model = arg_after(&args, "--model").unwrap_or_else(|| "claude-sonnet-5-5".into());
    let cwd = std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();

    if let Ok(log) = std::env::var("EMBER_FAKE_LOG") {
        let line = json!({ "configDir": config, "session": session, "resume": args.iter().any(|a| a == "--resume"), "model": model, "cwd": cwd, "args": args });
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{line}");
        }
    }

    // The transcript, where accounts::find_transcript looks: <config>/projects/<folder>/<session>.jsonl.
    let transcript = (!config.is_empty()).then(|| {
        let dir = std::path::Path::new(&config).join("projects").join("fake");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("{session}.jsonl"))
    });
    let note = |v: &Value| {
        if let Some(t) = &transcript {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(t) {
                let _ = writeln!(f, "{v}");
            }
        }
    };

    let out = std::io::stdout();
    let say = |v: Value| {
        let mut o = out.lock();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    };
    say(json!({ "type": "system", "subtype": "init", "session_id": session, "model": model, "cwd": cwd, "tools": ["Bash", "Read", "Edit"], "skills": ["review"], "mcp_servers": [{ "name": "threads", "status": "connected" }], "claude_code_version": "fake" }));

    let mut n = 0;
    let mut holding = false;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        match v["type"].as_str() {
            Some("user") => {
                let c = &v["message"]["content"];
                let text = c.as_str().map(String::from).unwrap_or_else(|| {
                    c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).filter(|t| !t.starts_with("[Pasted picture")).collect::<Vec<_>>().join("")
                });
                // The pictures whose data came with the message and whose file is where it says.
                let pictures = c.as_array().into_iter().flatten().filter(|b| b["type"] == "image" && b["source"]["data"].is_string()).count();
                let saved = c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()?.strip_prefix("[Pasted picture saved at ")?.strip_suffix(']')).filter(|p| std::path::Path::new(p).is_file()).count();
                let saw = if pictures > 0 { format!(" (saw {pictures} pictures, {saved} saved)") } else { String::new() };
                n += 1;
                let now = chrono::Utc::now().to_rfc3339();
                note(&json!({ "type": "user", "sessionId": session, "timestamp": now, "message": { "role": "user", "content": c } }));
                say(json!({ "type": "system", "subtype": "status", "status": "requesting", "session_id": session }));
                let step = |id: String, name: &str, input: Value, result: Value| {
                    let call = json!({ "type": "assistant", "sessionId": session, "timestamp": now, "message": { "id": format!("msg_{id}"), "role": "assistant", "model": model, "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] } });
                    let back = json!({ "type": "user", "sessionId": session, "timestamp": now, "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": result }] } });
                    for mut v in [call, back] {
                        note(&v);
                        v["parent_tool_use_id"] = Value::Null;
                        say(v);
                    }
                };
                if text.contains("read a picture") {
                    let result = json!([{ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": RED } }]);
                    step(format!("read_{session}_{n}"), "Read", json!({ "file_path": "red.png" }), result);
                }
                if text.contains("show pictures") {
                    let _ = std::fs::write("before.svg", svg("#8a8580", "before"));
                    let _ = std::fs::write("after.svg", svg("#c96442", "after"));
                    let input = json!({ "title": "The lamp", "images": [{ "path": "before.svg", "caption": "Before the change" }, { "path": "after.svg", "caption": "After it" }] });
                    let answer = call_tool(&args, "show_images", input.clone());
                    step(format!("show_{session}_{n}"), "mcp__threads__show_images", input, json!([{ "type": "text", "text": answer }]));
                }
                if text.contains("make a plan") {
                    for (i, what) in ["Read the parser", "Write the tests", "Mend the lamp"].iter().enumerate() {
                        step(format!("task_{session}_{n}_{i}"), "TaskCreate", json!({ "subject": what, "activeForm": format!("{what}…") }), json!([{ "type": "text", "text": format!("Task #{} created successfully: {what}", i + 1) }]));
                    }
                    step(format!("up1_{session}_{n}"), "TaskUpdate", json!({ "taskId": "1", "status": "completed" }), json!("Updated task #1 status"));
                    step(format!("up2_{session}_{n}"), "TaskUpdate", json!({ "taskId": "2", "status": "in_progress" }), json!("Updated task #2 status"));
                    step(format!("bash_{session}_{n}"), "Bash", json!({ "command": "npm test", "description": "Run the tests" }), json!("ok 12"));
                }
                if text.contains("use a subagent") {
                    say(json!({ "type": "system", "subtype": "task_started", "task_id": "bg1", "tool_use_id": "t1", "description": "Look around", "subagent_type": "Explore", "session_id": session }));
                    say(json!({ "type": "system", "subtype": "task_progress", "task_id": "bg1", "description": "Look around", "last_tool_name": "Grep", "summary": "Reading the parser", "usage": { "total_tokens": 1000, "tool_uses": 3, "duration_ms": 900 } }));
                }
                if text.contains("propose workers") || text.contains("start the threads") {
                    let input = json!({ "ask": text.contains("propose workers"), "summary": "The parser first, then its docs.", "threads": [
                        { "title": "Parser worker", "section": "D01 S01", "brief": "Write the parser, report done", "model": "sonnet", "effort": "high", "account": "sub", "files": ["parser.rs"] },
                        { "title": "Docs worker", "brief": "Write the docs, report done", "model": "gpt-6.2-sol", "wave": 2 },
                    ] });
                    let answer = call_tool(&args, "start_threads", input.clone());
                    step(format!("card_{session}_{n}"), "mcp__threads__start_threads", input, json!([{ "type": "text", "text": answer }]));
                }
                // "delete the threads 3 4": as an Orchestrator would, by their numbers.
                if let Some((_, which)) = text.split_once("delete the threads ") {
                    let numbers: Vec<u32> = which.split_whitespace().map_while(|w| w.parse().ok()).collect();
                    let input = json!({ "threads": numbers });
                    let answer = call_tool(&args, "delete_threads", input.clone());
                    step(format!("delete_{session}_{n}"), "mcp__threads__delete_threads", input, json!([{ "type": "text", "text": answer }]));
                }
                if text.contains("report done") && !text.starts_with("Evaluate this") {
                    let input = json!({ "status": "done", "summary": "The work is done.\n\nChecked with the tests." });
                    let answer = call_tool(&args, "report_result", input.clone());
                    step(format!("report_{session}_{n}"), "mcp__threads__report_result", input, json!([{ "type": "text", "text": answer }]));
                }
                if text.contains("fill the context") {
                    say(json!({ "type": "system", "subtype": "compact_boundary", "compact_metadata": { "trigger": "auto", "pre_tokens": 225032, "post_tokens": 19341 }, "session_id": session }));
                    say(json!({ "type": "user", "isSynthetic": true, "message": { "role": "user", "content": [{ "type": "text", "text": "This session is being continued from a previous conversation that ran out of context. The summary below covers the earlier portion." }] }, "session_id": session }));
                }
                if text.contains("hit the limit") {
                    let at = chrono::Utc::now().timestamp() + 3600;
                    say(json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected", "resetsAt": at, "rateLimitType": "five_hour" }, "session_id": session }));
                    say(json!({ "type": "result", "subtype": "success", "is_error": true, "result": "You've hit your limit", "duration_ms": 5, "session_id": session }));
                    continue;
                }
                if text.contains("ask me") {
                    let input = json!({ "questions": [{ "question": "Red or blue?", "header": "Colour", "multiSelect": false, "options": [{ "label": "Red", "description": "Like the old lamp" }, { "label": "Blue", "description": "Like the sky" }] }] });
                    say(json!({ "type": "assistant", "session_id": session, "parent_tool_use_id": null, "message": { "id": format!("ask_{n}"), "role": "assistant", "model": model, "content": [{ "type": "tool_use", "id": format!("ask_{n}"), "name": "AskUserQuestion", "input": input }] } }));
                    say(json!({ "type": "control_request", "request_id": format!("req_{n}"), "request": { "subtype": "can_use_tool", "tool_name": "AskUserQuestion", "input": input, "tool_use_id": format!("ask_{n}"), "requires_user_interaction": true } }));
                    holding = true;
                    continue;
                }
                let message = json!({
                    "id": format!("msg_{session}_{n}"), "role": "assistant", "model": model,
                    "content": [{ "type": "text", "text": format!("Echo: {text}{saw}") }],
                    "usage": { "input_tokens": 1200, "output_tokens": 30, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 },
                });
                note(&json!({ "type": "assistant", "sessionId": session, "timestamp": now, "message": message }));
                say(json!({ "type": "assistant", "session_id": session, "parent_tool_use_id": null, "message": message }));
                holding = ["keep working", "make a plan", "use a subagent"].iter().any(|w| text.contains(w));
                if !holding {
                    say(json!({ "type": "result", "subtype": "success", "is_error": false, "duration_ms": 5, "num_turns": 1, "session_id": session, "total_cost_usd": 0.001 * n as f64, "modelUsage": { "claude-sonnet-5-6": { "contextWindow": 200000 } } }));
                }
            }
            // The person's answer to "ask me".
            Some("control_response") => {
                let r = &v["response"]["response"];
                let said = r["updatedInput"]["answers"]["Red or blue?"].as_str().map(|a| format!("You chose {a}.")).unwrap_or_else(|| "You skipped it.".into());
                let message = json!({ "id": format!("answered_{n}"), "role": "assistant", "model": model, "content": [{ "type": "text", "text": said }] });
                note(&json!({ "type": "assistant", "sessionId": session, "timestamp": chrono::Utc::now().to_rfc3339(), "message": message }));
                say(json!({ "type": "assistant", "session_id": session, "parent_tool_use_id": null, "message": message }));
                holding = false;
                say(json!({ "type": "result", "subtype": "success", "is_error": false, "duration_ms": 5, "session_id": session }));
            }
            Some("control_request") if v["request"]["subtype"] == "initialize" => {
                let all = json!(["low", "medium", "high", "xhigh", "max"]);
                let m = |id: &str, name: &str| json!({ "value": id, "displayName": name, "description": "A model", "supportsEffort": true, "supportedEffortLevels": all });
                say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": v["request_id"], "response": {
                    "models": [m("default", "Default"), m("opus", "Opus 5.6"), m("sonnet", "Sonnet 5.6"), m("fable", "Fable 5.2"), m("haiku", "Haiku 5.5")],
                    "commands": [{ "name": "compact", "description": "Make the conversation shorter", "argumentHint": "" }, { "name": "context", "description": "What fills the context", "argumentHint": "" }],
                } } }));
            }
            Some("control_request") if v["request"]["subtype"] == "get_context_usage" => {
                say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": v["request_id"], "response": {
                    "categories": [{ "name": "System prompt", "tokens": 4200 }, { "name": "Messages", "tokens": 5900 }, { "name": "MCP tools", "tokens": 2300 }, { "name": "System tools", "tokens": 2200 }, { "name": "Skills", "tokens": 700 }, { "name": "Memory files", "tokens": 200 }, { "name": "Free space", "tokens": 100000 }], "totalTokens": 5100, "maxTokens": 200000, "memoryFiles": [{ "path": "CLAUDE.md", "tokens": 300 }],
                } } }));
            }
            Some("control_request") => {
                let r = &v["request"];
                if r["subtype"] == "set_model" {
                    if let Some(m) = r["model"].as_str() {
                        model = m.to_string();
                    }
                }
                say(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": v["request_id"] } }));
                if r["subtype"] == "interrupt" && holding {
                    holding = false;
                    say(json!({ "type": "result", "subtype": "error_during_execution", "is_error": true, "duration_ms": 5, "num_turns": 1, "session_id": session }));
                }
            }
            _ => {}
        }
    }
}
