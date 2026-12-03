//! Ember, Bench's agentic-coding module: the threads, their chat and the accounts' usage. Its
//! commands are the typed ones in `lib.rs`; as a module it starts the front door, the usage reader
//! and the thread list's events, and ends the threads when the app closes.

use std::sync::Arc;

use crate::mcp;
use crate::modules::{Emit, Module};
use crate::threads::{self, Core};

pub struct Ember(pub Arc<Core>);

impl Module for Ember {
    fn id(&self) -> &'static str {
        "ember"
    }

    fn start(&self, emit: Emit) -> anyhow::Result<()> {
        let core = &self.0;
        start_server(core)?;
        // A usage limit whose reset has come shows as over, in the window too.
        let ticker = core.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                ticker.expire_limits(threads::now_ms());
            }
        });
        let e = emit.clone();
        core.usage.set_listener(Box::new(move |view| {
            e("usage", serde_json::to_value(view).unwrap_or_default());
        }));
        start_usage(core.clone());
        core.set_listener(Box::new(move |list| {
            emit("threads", serde_json::to_value(list).unwrap_or_default());
        }));
        Ok(())
    }

    fn stop(&self) {
        // The list is already on disk (saved at every change); end the processes.
        self.0.stop_all();
    }
}

/// Reads the transcripts off the window's thread: at the start, then every 30 s (only files that
/// grew are read); every 5 s, tells the window if what it shows changed (at most every 15 s).
fn start_usage(core: Arc<Core>) {
    let _ = std::thread::Builder::new().name("usage".into()).spawn(move || {
        core.usage.set_scanning(true);
        core.usage_tick(false, true);
        core.usage_tick(true, false);
        core.usage.set_scanning(false);
        core.usage_tick(false, true);
        let mut n: u64 = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            n += 1;
            core.usage_tick(n % 6 == 0, false);
        }
    });
}

/// Starts the local server and writes `external.json`: the port and the one key a Claude chat
/// uses (the `tandem` skill reads it). Both are kept between runs, so a running chat's copy of
/// the file stays right; the port changes only when it is taken by something else.
fn start_server(core: &Arc<Core>) -> anyhow::Result<()> {
    let file = core.data_dir.join("external.json");
    let old: serde_json::Value = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let key = old["key"].as_str().filter(|k| k.len() >= 32).map(String::from).unwrap_or_else(|| format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple()));
    core.set_external_key(key.clone());
    let port = tauri::async_runtime::block_on(mcp::serve(core.clone(), old["port"].as_u64().map(|p| p as u16)))?;
    let doc = serde_json::json!({ "port": port, "key": key, "url": format!("http://127.0.0.1:{port}/mcp"), "pid": std::process::id() });
    std::fs::write(&file, serde_json::to_string_pretty(&doc)?)?;
    Ok(())
}

