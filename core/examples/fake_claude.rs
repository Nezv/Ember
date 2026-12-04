//! A stand-in for claude.exe, for the window's workflow tests (`ui_harness`, `test/ui/`): it speaks
//! the same stream-json as `claude -p --input-format stream-json --output-format stream-json`,
//! answers every message with "Echo: <text>" (one with "keep working" in it starts a turn that
//! goes on until it is stopped or the process ends), writes a transcript where the real CLI would (so a
//! move to the other account and a resume find it), and notes every launch (its account folder,
//! its arguments, its folder) in the file `EMBER_FAKE_LOG` names. No network, no model.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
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
                let text = c.as_str().map(String::from).unwrap_or_else(|| c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(""));
                n += 1;
                let now = chrono::Utc::now().to_rfc3339();
                note(&json!({ "type": "user", "sessionId": session, "timestamp": now, "message": { "role": "user", "content": text } }));
                say(json!({ "type": "system", "subtype": "status", "status": "requesting", "session_id": session }));
                let message = json!({
                    "id": format!("msg_{session}_{n}"), "role": "assistant", "model": model,
                    "content": [{ "type": "text", "text": format!("Echo: {text}") }],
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
