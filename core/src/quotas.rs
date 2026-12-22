//! How much of the other providers' limits is used: Codex (its app server's `rateLimits`), Gemini
//! (`agy usage`), DeepSeek (its balance, when `DEEPSEEK_API_KEY` is set). Claude's come with its
//! own sessions (`usage.rs`). Each source is a short command run off the window's path, at most
//! every few minutes; the last answer stays, with its time.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::accounts::Settings;
use crate::catalog::{Provider, output, program, quiet};
use crate::threads::now_ms;

/// An answer younger than this is not asked for again (a click asks anyway).
const FRESH_MS: u64 = 5 * 60_000;

#[derive(Default)]
pub struct Quotas {
    seen: Mutex<BTreeMap<&'static str, Value>>,
    busy: AtomicBool,
    asked: Mutex<u64>,
}

impl Quotas {
    pub fn view(&self) -> Value {
        json!({ "items": self.seen.lock().unwrap().values().collect::<Vec<_>>(), "refreshing": self.busy.load(Ordering::SeqCst) })
    }

    /// Asks every source, unless that is going on or was just done; `true` when something was asked.
    pub fn refresh(&self, s: &Settings, now_please: bool) -> bool {
        {
            let mut asked = self.asked.lock().unwrap();
            if (!now_please && now_ms().saturating_sub(*asked) < FRESH_MS) || self.busy.swap(true, Ordering::SeqCst) {
                return false;
            }
            *asked = now_ms();
        }
        type Source<'a> = (&'static str, &'static str, Box<dyn Fn() -> Option<Value> + Send + Sync + 'a>);
        let sources: Vec<Source> = vec![
            ("codex", "Codex", Box::new(move || codex(&program(Provider::Codex, s)?))),
            ("gemini", "Gemini", Box::new(move || gemini(&output(&program(Provider::Gemini, s)?, &["usage"], None, 20)?))),
            ("deepseek", "DeepSeek", Box::new(deepseek)),
        ];
        std::thread::scope(|scope| {
            for (id, label, ask) in &sources {
                scope.spawn(move || {
                    if let Some(mut v) = ask() {
                        v["id"] = (*id).into();
                        v["label"] = (*label).into();
                        v["seenAt"] = now_ms().into();
                        self.seen.lock().unwrap().insert(id, v);
                    }
                });
            }
        });
        self.busy.store(false, Ordering::SeqCst);
        true
    }
}

/// `{used: 0..1, resetsAt: ms}` from Codex's window.
fn codex_window(w: &Value) -> Option<Value> {
    Some(json!({ "utilization": w["usedPercent"].as_f64()? / 100.0, "resetsAt": w["resetsAt"].as_u64().unwrap_or(0) * 1000 }))
}

fn codex_limits(result: &Value) -> Option<Value> {
    let l = Some(&result["rateLimitsByLimitId"]["codex"]).filter(|l| l.is_object()).unwrap_or(&result["rateLimits"]);
    let mut out = json!({});
    for w in [&l["primary"], &l["secondary"]] {
        match w["windowDurationMins"].as_u64() {
            Some(300) => out["fiveHour"] = codex_window(w)?,
            Some(10_080) => out["sevenDay"] = codex_window(w)?,
            _ => {}
        }
    }
    (!out.as_object()?.is_empty()).then_some(out)
}

fn codex(program: &str) -> Option<Value> {
    let mut child = quiet(program).args(["app-server", "--listen", "stdio://"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let pid = child.id();
    let (tx, over) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if over.recv_timeout(Duration::from_secs(16)).is_err() {
            crate::turns::end_tree(pid);
        }
    });
    let mut stdin = child.stdin.take()?;
    let mut say = |v: Value| writeln!(stdin, "{v}").and_then(|()| stdin.flush()).ok();
    say(json!({ "id": 1, "method": "initialize", "params": { "clientInfo": { "name": "workstation", "version": "1" } } }))?;
    let mut found = None;
    for line in BufReader::new(child.stdout.take()?).lines() {
        let Ok(v) = line.map_err(|_| ()).and_then(|l| serde_json::from_str::<Value>(&l).map_err(|_| ())) else { continue };
        if v["id"] == 1 {
            say(json!({ "method": "initialized", "params": {} }));
            say(json!({ "id": 2, "method": "account/rateLimits/read", "params": {} }));
        } else if v["id"] == 2 {
            found = codex_limits(&v["result"]);
            break;
        }
    }
    let _ = tx.send(());
    let _ = child.kill();
    let _ = child.wait();
    found
}

/// "Gemini Models   Weekly Limit Remaining   63%": what is used is the rest.
fn gemini(text: &str) -> Option<Value> {
    let left = |what: &str| {
        text.lines().find_map(|l| {
            let words = l.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
            let rest = words.strip_prefix("gemini models ")?.strip_prefix(what)?.trim().to_string();
            rest.split('%').next()?.trim().parse::<f64>().ok()
        })
    };
    let mut out = json!({});
    for (to, what) in [("fiveHour", "five hour limit remaining"), ("sevenDay", "weekly limit remaining")] {
        if let Some(p) = left(what) {
            out[to] = json!({ "utilization": ((100.0 - p) / 100.0 * 1000.0).round() / 1000.0, "resetsAt": 0 });
        }
    }
    (!out.as_object()?.is_empty()).then_some(out)
}

fn deepseek() -> Option<Value> {
    let key = std::env::var("DEEPSEEK_API_KEY").ok().filter(|k| !k.is_empty() && !k.contains(['"', '\n', '\\']))?;
    // The key goes in on standard input: a command line can be read by other programs.
    let mut child = quiet("curl.exe").args(["-s", "-m", "10", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    child.stdin.take()?.write_all(format!("url = \"https://api.deepseek.com/user/balance\"\nheader = \"Authorization: Bearer {key}\"\n").as_bytes()).ok()?;
    let v: Value = serde_json::from_slice(&child.wait_with_output().ok()?.stdout).ok()?;
    let b: Vec<String> = v["balance_infos"].as_array()?.iter().map(|b| format!("{} {}", b["currency"].as_str().unwrap_or(""), b["total_balance"].as_str().unwrap_or(""))).collect();
    Some(json!({ "balance": b.join(" · ") }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sources_are_read() {
        let v = codex_limits(&json!({ "rateLimits": { "primary": { "usedPercent": 12, "windowDurationMins": 300, "resetsAt": 5 }, "secondary": { "usedPercent": 40.5, "windowDurationMins": 10080 } } })).unwrap();
        assert_eq!((v["fiveHour"]["utilization"].as_f64(), v["fiveHour"]["resetsAt"].as_u64(), v["sevenDay"]["utilization"].as_f64()), (Some(0.12), Some(5000), Some(0.405)));
        assert!(codex_limits(&json!({})).is_none());
        let g = gemini("Quota\nGemini Models    Weekly Limit Remaining   63%\nGemini Models  Five Hour Limit Remaining  100.0%\nClaude  Weekly Limit Remaining 5%\n").unwrap();
        assert_eq!((g["sevenDay"]["utilization"].as_f64(), g["fiveHour"]["utilization"].as_f64()), (Some(0.37), Some(0.0)));
        assert!(gemini("signed out").is_none());
    }
}
