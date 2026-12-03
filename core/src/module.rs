//! Ember as one of Shell's modules: the threads, their chat and the accounts' usage. It starts the
//! front door, the usage reader and the thread list's events, answers the window's commands
//! (`call`) and streams a thread's conversation (`stream("chat")`), and ends the threads when the
//! app closes.

use std::sync::{Arc, OnceLock};

use serde_json::{Value, json};
use shell_contract::{Emit, Module, Sink};

use crate::inherit::Inheritance;
use crate::mcp;
use crate::threads::{self, Config, Core, Role, SpawnReq};

pub struct Ember {
    pub core: Arc<Core>,
    /// Ember's own async runtime: the front door and the limit ticker run on it.
    rt: OnceLock<tokio::runtime::Runtime>,
}

impl Ember {
    pub fn new(core: Arc<Core>) -> Ember {
        Ember { core, rt: OnceLock::new() }
    }

    /// Threads that ran in an old folder, assigned to a project by hand (`inherit.rs`).
    pub fn inherit(self, json: &str) -> anyhow::Result<Ember> {
        self.core.set_inheritance(Inheritance::parse(json)?);
        Ok(self)
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn id_of(args: &Value) -> Result<u32, String> {
    args["id"].as_u64().map(|i| i as u32).ok_or_else(|| "a thread id is needed".to_string())
}

fn str_of(args: &Value, k: &str) -> Option<String> {
    args[k].as_str().map(String::from)
}

impl Module for Ember {
    fn id(&self) -> &'static str {
        "ember"
    }

    fn init(&self) -> Value {
        let core = &self.core;
        json!({
            "threads": core.list(),
            "saved": core.saved(),
            "port": core.port(),
            "dataDir": core.data_dir.to_string_lossy(),
            // Where new threads start when no project is chosen: the window's root then.
            "home": crate::accounts::home().to_string_lossy(),
        })
    }

    fn start(&self, emit: Emit) -> anyhow::Result<()> {
        let core = &self.core;
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("ember").enable_all().build()?;
        let rt = self.rt.get_or_init(|| rt);
        start_server(core, rt)?;
        // A usage limit whose reset has come shows as over, in the window too.
        let ticker = core.clone();
        rt.spawn(async move {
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

    /// The window's commands (`ipc.ts`), one per action. Ids and names as the window sends them.
    fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        let core = &self.core;
        let a = &args;
        let done = Ok(Value::Null);
        match cmd {
            // Lists the threads saved at the last close again, and runs the ones in `start`.
            "resume_saved" => {
                let start: Vec<u32> = serde_json::from_value(a["start"].clone()).unwrap_or_default();
                core.restore_saved(&start).map_err(err)?;
                done
            }
            "discard_saved" => {
                core.discard_saved();
                done
            }
            "chat_detach" => {
                core.detach(id_of(a)?);
                done
            }
            // Switches a thread's model and effort, and makes them the ones new threads start with.
            "set_thread_config" => {
                let c = Config { model: str_of(a, "model"), effort: str_of(a, "effort") };
                if let Some(id) = a["id"].as_u64() {
                    core.set_config(id as u32, &c).map_err(err)?;
                }
                core.set_defaults(&c).map_err(err)?;
                done
            }
            "chat_send" => {
                core.send(id_of(a)?, a["text"].as_str().unwrap_or_default()).map_err(err)?;
                done
            }
            "chat_interrupt" => {
                core.interrupt(id_of(a)?).map_err(err)?;
                done
            }
            "screen_text" => Ok(json!(core.screen(id_of(a)?, a["lines"].as_u64().unwrap_or(40) as usize).map_err(err)?)),
            "new_thread" => {
                let account = str_of(a, "account").ok_or("an account is needed")?;
                let cwd = str_of(a, "cwd").filter(|c| !c.is_empty()).unwrap_or_else(|| core.default_cwd());
                let (item, title) = core.item_title(&cwd, a["item"].as_str(), a["title"].as_str(), None).map_err(err)?;
                let req = SpawnReq { role: Some(Role::Manual), origin: Some(account.clone()), account, cwd: Some(cwd), item, title, ..Default::default() };
                Ok(json!(core.spawn(req).map_err(err)?))
            }
            // The plan's items, for the new-thread picker.
            "plan_items" => serde_json::to_value(core.plan_items(a["dir"].as_str().unwrap_or_default()).map_err(err)?).map_err(err),
            // The project map: the plan as `ws progress --json` reads it, kept until the file changes.
            "plan_map" => serde_json::to_value(&*core.plan_map(a["dir"].as_str().unwrap_or_default())).map_err(err),
            "stop_thread" => {
                core.stop(id_of(a)?);
                done
            }
            "close_thread" => {
                core.close(id_of(a)?);
                done
            }
            "resume_thread" => {
                core.resume(id_of(a)?).map_err(err)?;
                done
            }
            "archive_thread" => {
                core.set_archived(id_of(a)?, a["archived"].as_bool().unwrap_or(false));
                done
            }
            "rename_thread" => {
                core.rename(id_of(a)?, a["title"].as_str().unwrap_or_default());
                done
            }
            "move_thread" => Ok(json!(core.move_to_other(id_of(a)?).map_err(err)?)),
            // Picks the project folder: new threads start there.
            "set_project" => {
                let mut s = core.settings();
                s.project_dir = Some(str_of(a, "dir").ok_or("a folder is needed")?);
                core.save_settings(s).map_err(err)?;
                // The known projects may have changed with it; no thread is touched.
                core.changed();
                done
            }
            // What the usage pane shows (the `usage` event sends it again when it changes).
            "usage_view" => serde_json::to_value(core.usage_view()).map_err(err),
            // Asks the CLI for an account's limits: one tiny call, on a click only.
            "usage_refresh" => {
                core.refresh_usage(a["account"].as_str().unwrap_or_default()).map_err(err)?;
                done
            }
            _ => Err(format!("ember has no command '{cmd}'")),
        }
    }

    /// `chat`: a thread's conversation events (what it has so far first), in batches.
    fn stream(&self, cmd: &str, args: Value, sink: Sink) -> Result<(), String> {
        match cmd {
            "chat" => self.core.attach(id_of(&args)?, Box::new(move |batch| sink(Value::Array(batch)))).map_err(err),
            _ => Err(format!("ember has no stream '{cmd}'")),
        }
    }

    fn stop(&self) {
        // The list is already on disk (saved at every change); end the processes.
        self.core.stop_all();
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
fn start_server(core: &Arc<Core>, rt: &tokio::runtime::Runtime) -> anyhow::Result<()> {
    let file = core.data_dir.join("external.json");
    let old: serde_json::Value = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let key = old["key"].as_str().filter(|k| k.len() >= 32).map(String::from).unwrap_or_else(|| format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple()));
    core.set_external_key(key.clone());
    let port = rt.block_on(mcp::serve(core.clone(), old["port"].as_u64().map(|p| p as u16)))?;
    let doc = serde_json::json!({ "port": port, "key": key, "url": format!("http://127.0.0.1:{port}/mcp"), "pid": std::process::id() });
    std::fs::write(&file, serde_json::to_string_pretty(&doc)?)?;
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ember_answers_the_windows_commands() {
        let (core, spawner, _dir) = threads::testing::core();
        let ember = Ember::new(core.clone());
        assert_eq!(ember.id(), "ember");
        let id = ember.call("new_thread", json!({ "account": "main", "cwd": null, "title": "Hello" })).unwrap().as_u64().unwrap() as u32;
        assert_eq!(core.get(id).unwrap().title, "Hello");
        ember.call("rename_thread", json!({ "id": id, "title": "Renamed" })).unwrap();
        assert_eq!(core.get(id).unwrap().title, "Renamed");
        ember.call("chat_send", json!({ "id": id, "text": "hi" })).unwrap();
        let p = spawner.launched.lock().unwrap()[0].1.clone();
        assert!(p.sent.lock().unwrap().iter().any(|m| m.contains("hi")));
        ember.call("set_thread_config", json!({ "id": null, "model": "haiku", "effort": null })).unwrap();
        assert_eq!(core.settings().default_model.as_deref(), Some("haiku"));
        ember.call("set_project", json!({ "dir": "C:\\x" })).unwrap();
        assert_eq!(core.settings().project_dir.as_deref(), Some("C:\\x"));
        let init = ember.init();
        assert_eq!(init["threads"][0]["title"], "Renamed");
        assert_eq!(init["port"], 4321);
        assert!(ember.call("chat_send", json!({ "text": "no id" })).unwrap_err().contains("thread id"));
        assert_eq!(ember.call("nope", Value::Null).unwrap_err(), "ember has no command 'nope'");
        let got = Arc::new(std::sync::Mutex::new(0));
        let g = got.clone();
        ember.stream("chat", json!({ "id": id }), Box::new(move |v| {
            assert!(v.is_array());
            *g.lock().unwrap() += 1;
        }))
        .unwrap();
        assert!(ember.stream("terminal", json!({ "id": id }), Box::new(|_| {})).is_err());
    }

    #[test]
    fn items_the_window_picks_an_item_and_a_name() {
        let (core, _s, d) = threads::testing::core();
        let a = d.path().join("A");
        std::fs::create_dir_all(&a).unwrap();
        let a = a.to_string_lossy().into_owned();
        core.set_plans(Arc::new(threads::testing::FakePlans(vec![("A".into(), vec!["S003"])])));
        let ember = Ember::new(core.clone());
        let l = ember.call("plan_items", json!({ "dir": a })).unwrap();
        assert_eq!(l[0]["id"], "S003");
        assert!(ember.call("new_thread", json!({ "account": "main", "cwd": a })).is_err());
        let id = ember.call("new_thread", json!({ "account": "main", "cwd": a, "item": "S003", "title": "Map data" })).unwrap().as_u64().unwrap() as u32;
        assert_eq!(core.get(id).unwrap().title, "S003 Map data");
        // Switching project only tells the window: no thread is touched.
        let before = core.list();
        let told = Arc::new(std::sync::Mutex::new(0));
        let t = told.clone();
        core.set_listener(Box::new(move |_| *t.lock().unwrap() += 1));
        ember.call("set_project", json!({ "dir": a })).unwrap();
        assert_eq!(core.list(), before);
        assert_eq!(*told.lock().unwrap(), 1);
        assert!(ember.init()["home"].as_str().is_some_and(|h| !h.is_empty()));
    }

    #[test]
    fn map_the_window_gets_the_plan_or_its_message() {
        let (core, _s, d) = threads::testing::core();
        let a = d.path().join("A");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("PROGRESS.md"), "**Now:** S001
").unwrap();
        let ember = Ember::new(core.clone());
        core.set_map_runner(Arc::new(|_: &std::path::Path| Ok("[{\"num\":\"1\",\"areas\":[]}]".to_string())));
        let m = ember.call("plan_map", json!({ "dir": a.to_string_lossy() })).unwrap();
        assert_eq!((m["name"].as_str(), m["now"].as_str(), m["phases"][0]["num"].as_str()), (Some("A"), Some("S001"), Some("1")));
        assert!(m["error"].is_null() && m["stamp"].as_u64().unwrap() > 0);
        let none = d.path().join("B");
        std::fs::create_dir_all(&none).unwrap();
        let m = ember.call("plan_map", json!({ "dir": none.to_string_lossy() })).unwrap();
        assert!(m["error"].as_str().unwrap().contains("no plan yet"));
    }

    /// This PC's saved thread list, sorted and dressed as the window would get it, read from a
    /// copy (`MAP_THREADS_OUT` writes it as JSON; for the map's screenshots). Not run by default.
    #[test]
    #[ignore]
    fn real_threads_for_the_map() {
        let app = std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Tandem");
        let d = tempfile::tempdir().unwrap();
        for f in ["threads.json", "settings.json"] {
            std::fs::copy(app.join(f), d.path().join(f)).unwrap();
        }
        let core = Core::new(d.path().to_path_buf(), Box::new(Arc::new(threads::testing::FakeSpawner::default())));
        let inheritance = std::fs::read_to_string(crate::accounts::home().join("Desktop/GitHub/Shell/data/inheritance.json")).unwrap();
        let ember = Ember::new(core.clone()).inherit(&inheritance).unwrap();
        let list = ember.init()["saved"].clone();
        for t in list.as_array().unwrap() {
            println!("#{} {} | {} | {}", t["number"], t["title"], t["item"], t["project"]);
        }
        if let Some(out) = std::env::var_os("MAP_THREADS_OUT") {
            std::fs::write(out, serde_json::to_string(&list).unwrap()).unwrap();
        }
    }

    #[test]
    fn ember_writes_only_its_own_settings() {
        let d = tempfile::tempdir().unwrap();
        let file = shell_contract::SettingsFile::open(d.path().join("settings.json"), "Shell", &["Bench"]);
        file.save(json!({ "appName": "Bench", "modules": { "breeze": { "helperPath": "" } }, "projects": [] })).unwrap();
        let core = Core::with_settings(d.path().to_path_buf(), file.clone(), Box::new(Arc::new(threads::testing::FakeSpawner::default())));
        assert_eq!(file.get()["accounts"][0]["id"], "main", "Ember's defaults are filled in");
        let mut s = core.settings();
        s.default_effort = Some("high".into());
        core.save_settings(s).unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(d.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(back["defaultEffort"], "high");
        assert_eq!(back["modules"]["breeze"]["helperPath"], "", "Shell's fields are untouched");
        assert_eq!(back["appName"], "Bench");
    }
}
