//! The window's workflow tests' server (`test/ui/`): Shell's built window (`Shell/dist`) in a
//! browser, talking to the real Ember module through a stand-in for Tauri's bridge. Every window
//! command reaches `Ember::call` as it does in the app; threads are real processes, of the fake
//! claude (`fake_claude`), on two accounts whose folders are in a scratch folder; the projects are
//! fixtures there (Alpha and Beta with a plan, Loose without). Listens on 127.0.0.1 only.
//!
//! `ui_harness --dist <Shell/dist> --fake <fake_claude.exe> --dir <scratch folder> [--port N]`
//! prints one JSON line, `{"port":…,"dir":…}`, once it listens. The same `--dir` again is the app
//! opened again (its threads saved at the last close); a new one is a fresh install.
//!
//! The bridge: `POST /invoke {cmd, args}` answers what Tauri would (`init`, `save_settings`,
//! `module_call`, `module_stream`, the dialog and window plugins); `GET /events?since=n` long-polls
//! the module's events and streams in order; `POST /dialog {open?, message?}` sets the next
//! answers of the folder picker and the yes/no question; `GET /state` the core's threads and the
//! settings, `GET /launches` every claude the core started (account folder, arguments, folder),
//! `GET /asked` the questions the window put; `POST /quit` closes the app as Shell does.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use shell_contract::{Module, SettingsFile};

use ember_core::Ember;

struct Harness {
    ember: Arc<Ember>,
    settings: Arc<SettingsFile>,
    dist: PathBuf,
    dir: PathBuf,
    data: PathBuf,
    events: Mutex<Vec<Value>>,
    wake: tokio::sync::Notify,
    open_answers: Mutex<VecDeque<Value>>,
    message_answers: Mutex<VecDeque<Value>>,
    asked: Mutex<Vec<Value>>,
}

impl Harness {
    fn push(&self, mut e: Value) {
        let mut ev = self.events.lock().unwrap();
        e["n"] = json!(ev.len() + 1);
        ev.push(e);
        drop(ev);
        self.wake.notify_waiters();
    }
}

const BRIDGE: &str = include_str!("ui_bridge.js");

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const TOML: &str = r#"name = "{NAME}"

[files]
specs = "SPECS.md"
progress = "PROGRESS.md"
verify = "VERIFY.md"
inbox = "inbox.md"
references = "references"

[progress]
id_prefix = "S"
id_width = 3
tags = []
test = ""
check = ""

[specs]
decision_prefix = "D"
"#;

const ALPHA_PLAN: &str = "# Alpha · Progress

**Now:** S002 Street lamps

# 1 · The town
The town's streets and weather.

## 1.1 · Streets
> tags: #town

### [x] 1.1.1 · Streets and pavements
> id: S001 | needs: none | size: M | tags: #town
- [x] 1.1.1.1 · The street grid

### [~] 1.1.2 · Street lamps
> id: S002 | needs: S001 | size: M | tags: #town
- [ ] 1.1.2.1 · Lamps that switch on at dusk

### [ ] 1.1.3 · Shop signs
> id: S003 | needs: S002 | size: S | tags: #town
- [ ] 1.1.3.1 · A sign over every shop

## 1.2 · Weather
> tags: #town

### [ ] 1.2.1 · Rain on windows
> id: S004 | needs: none | size: M | tags: #town
- [ ] 1.2.1.1 · Drops that run down the glass
";

const ALPHA_FIXES: &str = "# Alpha · Fixes

## [x] F001 · Broken stairs
> thread: #1
";

const BETA_PLAN: &str = "# Beta · Progress

**Now:** nothing started

# 1 · Fans
How the fans follow the heat.

## 1.1 · Curves
> tags: #fans

### [ ] 1.1.1 · Fan curves
> id: S001 | needs: none | size: M | tags: #fans
- [ ] 1.1.1.1 · A curve per fan
";

/// A fresh install: the projects, the two accounts' folders and Ember's settings.
fn fixture(dir: &Path, fake: &str) {
    let p = |n: &str| dir.join("projects").join(n);
    write(&p("Alpha").join("project.toml"), &TOML.replace("{NAME}", "Alpha"));
    write(&p("Alpha").join("PROGRESS.md"), ALPHA_PLAN);
    write(&p("Alpha").join("FIXES.md"), ALPHA_FIXES);
    write(&p("Beta").join("project.toml"), &TOML.replace("{NAME}", "Beta"));
    write(&p("Beta").join("PROGRESS.md"), BETA_PLAN);
    std::fs::create_dir_all(p("Loose")).unwrap();
    std::fs::create_dir_all(dir.join("cfg-main")).unwrap();
    std::fs::create_dir_all(dir.join("cfg-sub")).unwrap();
    let s = |path: PathBuf| path.to_string_lossy().into_owned();
    let settings = json!({
        "appName": "Shell",
        "accounts": [
            { "id": "main", "label": "Main", "configDir": s(dir.join("cfg-main")) },
            { "id": "sub", "label": "Sub", "configDir": s(dir.join("cfg-sub")) },
        ],
        "claudePath": fake,
        "skipPermissions": true,
        "extraArgs": [],
        "projectDir": s(p("Alpha")),
        "projects": [{ "name": "Alpha", "path": s(p("Alpha")) }, { "name": "Beta", "path": s(p("Beta")) }],
        "defaultModel": "sonnet",
        "defaultEffort": "medium",
    });
    write(&dir.join("data").join("settings.json"), &serde_json::to_string_pretty(&settings).unwrap());
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dist = PathBuf::from(arg(&args, "--dist").ok_or_else(|| anyhow::anyhow!("--dist <Shell/dist> is needed"))?);
    let fake = arg(&args, "--fake").ok_or_else(|| anyhow::anyhow!("--fake <fake_claude.exe> is needed"))?;
    let dir = PathBuf::from(arg(&args, "--dir").ok_or_else(|| anyhow::anyhow!("--dir <scratch folder> is needed"))?);
    let port: u16 = arg(&args, "--port").and_then(|p| p.parse().ok()).unwrap_or(0);
    if !dir.join("data").join("settings.json").is_file() {
        fixture(&dir, &fake);
    }
    // The fake claude notes its launches here; the env reaches it (only CLAUDE* is stripped).
    unsafe { std::env::set_var("EMBER_FAKE_LOG", dir.join("launches.jsonl")) };

    let data = dir.join("data");
    let settings = SettingsFile::open(data.join("settings.json"), "Shell", &[]);
    let core = ember_core::threads::Core::with_settings(data.clone(), settings.clone(), Box::new(ember_core::chat::CliSpawner));
    let ember = Arc::new(Ember::new(core));

    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async move {
        let h = Arc::new(Harness {
            ember: ember.clone(),
            settings,
            dist,
            dir: dir.clone(),
            data,
            events: Mutex::new(vec![]),
            wake: tokio::sync::Notify::new(),
            open_answers: Default::default(),
            message_answers: Default::default(),
            asked: Default::default(),
        });
        let he = h.clone();
        // Ember starts its own runtime (the front door, the usage reader): off this one.
        let em = ember.clone();
        tokio::task::spawn_blocking(move || em.start(Arc::new(move |event: &str, payload: Value| he.push(json!({ "event": event, "payload": payload })))))
            .await??;

        let app = axum::Router::new()
            .route("/invoke", post(invoke))
            .route("/events", get(events))
            .route("/dialog", post(dialog))
            .route("/state", get(state))
            .route("/launches", get(launches))
            .route("/asked", get(asked))
            .route("/quit", post(quit))
            .route("/__bridge.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript")], BRIDGE) }))
            .fallback(get(file))
            // Pasted pictures come in a command's body.
            .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024))
            .with_state(h);
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        let port = listener.local_addr()?.port();
        println!("{}", json!({ "port": port, "dir": dir.to_string_lossy() }));
        use std::io::Write;
        std::io::stdout().flush()?;
        axum::serve(listener, app).await?;
        anyhow::Ok(())
    })
}

type S = State<Arc<Harness>>;

async fn invoke(State(h): S, Json(body): Json<Value>) -> Json<Value> {
    let cmd = body["cmd"].as_str().unwrap_or_default().to_string();
    let args = body["args"].clone();
    let answer: Result<Value, String> = match cmd.as_str() {
        "init" => Ok(json!({
            "settings": h.settings.get(),
            "dataDir": h.data.to_string_lossy(),
            "modules": { "ember": h.ember.init(), "breeze": null },
        })),
        "save_settings" => h.settings.save(args["settings"].clone()).map(|_| Value::Null).map_err(|e| e.to_string()),
        "module_call" if args["module"] == "ember" => {
            let em = h.ember.clone();
            let c = args["cmd"].as_str().unwrap_or_default().to_string();
            let a = if args["args"].is_null() { Value::Null } else { args["args"].clone() };
            tokio::task::spawn_blocking(move || em.call(&c, a)).await.unwrap_or_else(|e| Err(e.to_string()))
        }
        "module_call" => Ok(Value::Null),
        "module_stream" => {
            let channel = args["channel"].clone();
            let he = h.clone();
            let a = if args["args"].is_null() { Value::Null } else { args["args"].clone() };
            h.ember
                .stream(args["cmd"].as_str().unwrap_or_default(), a, Box::new(move |v| he.push(json!({ "channel": channel, "payload": v }))))
                .map(|_| Value::Null)
        }
        "plugin:dialog|open" => {
            h.asked.lock().unwrap().push(json!({ "open": args["options"] }));
            Ok(h.open_answers.lock().unwrap().pop_front().unwrap_or(Value::Null))
        }
        "plugin:dialog|message" => {
            h.asked.lock().unwrap().push(json!({ "message": args["message"], "title": args["title"] }));
            Ok(h.message_answers.lock().unwrap().pop_front().unwrap_or(json!("Yes")))
        }
        "plugin:window|is_maximized" => Ok(json!(false)),
        c if c.starts_with("plugin:") => Ok(Value::Null),
        c => Err(format!("the harness has no command '{c}'")),
    };
    Json(match answer {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    })
}

#[derive(serde::Deserialize)]
struct Since {
    since: Option<usize>,
}

/// The events after `since`, waiting up to 20 s for one.
async fn events(State(h): S, Query(q): Query<Since>) -> Json<Value> {
    let since = q.since.unwrap_or(0);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let wait = h.wake.notified();
        {
            let ev = h.events.lock().unwrap();
            if ev.len() > since {
                return Json(json!({ "events": ev[since..].to_vec() }));
            }
        }
        if tokio::time::timeout_at(deadline, wait).await.is_err() {
            return Json(json!({ "events": [] }));
        }
    }
}

async fn dialog(State(h): S, Json(body): Json<Value>) -> StatusCode {
    if !body["open"].is_null() {
        h.open_answers.lock().unwrap().push_back(body["open"].clone());
    }
    if !body["message"].is_null() {
        h.message_answers.lock().unwrap().push_back(body["message"].clone());
    }
    StatusCode::NO_CONTENT
}

async fn state(State(h): S) -> Json<Value> {
    Json(json!({ "threads": h.ember.core.list(), "settings": h.settings.get(), "dir": h.dir.to_string_lossy() }))
}

async fn launches(State(h): S) -> Json<Value> {
    let text = std::fs::read_to_string(h.dir.join("launches.jsonl")).unwrap_or_default();
    Json(Value::Array(text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()))
}

async fn asked(State(h): S) -> Json<Value> {
    Json(Value::Array(h.asked.lock().unwrap().clone()))
}

async fn quit(State(h): S) -> StatusCode {
    h.ember.stop();
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        std::process::exit(0);
    });
    StatusCode::NO_CONTENT
}

/// The built window; index.html gets the bridge before anything else runs.
async fn file(State(h): S, uri: axum::http::Uri) -> Response {
    let rel = uri.path().trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = h.dist.join(rel);
    let Ok(bytes) = std::fs::read(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let kind = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    if rel == "index.html" {
        let html = String::from_utf8_lossy(&bytes).replacen("<head>", "<head>\n<script src=\"/__bridge.js\"></script>", 1);
        return ([(header::CONTENT_TYPE, kind)], html).into_response();
    }
    ([(header::CONTENT_TYPE, kind)], bytes).into_response()
}
