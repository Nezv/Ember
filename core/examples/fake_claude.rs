//! A stand-in for claude.exe, for the window's workflow tests (`ui_harness`, `test/ui/`): it speaks
//! the same stream-json as `claude -p --input-format stream-json --output-format stream-json`,
//! answers every message with "Echo: <text>" (one with "keep working" in it starts a turn that
//! goes on until it is stopped or the process ends), writes a transcript where the real CLI would (so a
//! move to the other account and a resume find it). A message with pictures is echoed with how
//! many it saw; "read a picture" reads one (a Read step whose result is the picture, as the CLI
//! sends it); "show pictures" writes two into its folder and calls the real `show_images` tool of
//! the front door. It notes every launch (its account folder,
//! its arguments, its folder) in the file `EMBER_FAKE_LOG` names. No network, no model.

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
    let server = &config["mcpServers"]["tandem"];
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
    say(json!({ "type": "system", "subtype": "init", "session_id": session, "model": model, "cwd": cwd }));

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
                    step(format!("show_{session}_{n}"), "mcp__tandem__show_images", input, json!([{ "type": "text", "text": answer }]));
                }
                let message = json!({
                    "id": format!("msg_{session}_{n}"), "role": "assistant", "model": model,
                    "content": [{ "type": "text", "text": format!("Echo: {text}{saw}") }],
                    "usage": { "input_tokens": 1200, "output_tokens": 30, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0 },
                });
                note(&json!({ "type": "assistant", "sessionId": session, "timestamp": now, "message": message }));
                say(json!({ "type": "assistant", "session_id": session, "parent_tool_use_id": null, "message": message }));
                holding = text.contains("keep working");
                if !holding {
                    say(json!({ "type": "result", "subtype": "success", "is_error": false, "duration_ms": 5, "num_turns": 1, "session_id": session, "total_cost_usd": 0.001 * n as f64 }));
                }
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
