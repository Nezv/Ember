//! Ember as one of Shell's modules: the threads, their chat and the accounts' usage. It starts the
//! front door, the usage reader and the thread list's events, answers the window's commands
//! (`call`) and streams a thread's conversation (`stream("chat")`), and ends the threads when the
//! app closes.

use std::sync::{Arc, OnceLock};

use serde_json::{Value, json};
use shell_contract::{Emit, Module, Sink};

use crate::inherit::Inheritance;
use crate::mcp;
use crate::threads::{self, Config, Core};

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

/// The bridge's paths, as Android's `workstation/bridge.py` ALLOWED_PATHS lists them: the window
/// uses the same calls as the Android app (chat, seats, catalog, Dispatch and Decision cards, jobs,
/// threads, quotas, reports).
const STATION_PATHS: &[&str] = &[
    "/health", "/chat", "/seats", "/send", "/interrupt", "/picture", "/image", "/effort", "/config", "/reset",
    "/jobs", "/job/cancel", "/job/delete",
    "/wakes", "/wake/schedule", "/wake/cancel",
    "/proposal/approve", "/proposal/update", "/proposal/cancel",
    "/choice/select", "/choice/dismiss",
    "/threads", "/thread/create", "/thread/read", "/thread/send", "/thread/stop",
    "/models", "/workspaces", "/usage", "/consumption", "/reports", "/report",
];

fn station_path(path: &str) -> bool {
    STATION_PATHS.contains(&path)
}

/// How long a call may take: the readers that run a CLI (`agy models`, codex's limits) get more
/// than Android's 20 s; approving a card writes every job at once.
fn station_timeout(path: &str) -> std::time::Duration {
    std::time::Duration::from_secs(match path {
        "/models" | "/usage" | "/consumption" | "/image" | "/picture" => 25,
        "/proposal/approve" | "/thread/create" | "/choice/select" => 20,
        _ => 12,
    })
}

/** Relay to the same PC service used over USB/Tailscale. The UI never sees the bearer. */
fn workstation(args: &Value) -> anyhow::Result<Value> {
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpStream};
    let path = args["path"].as_str().unwrap_or_default();
    anyhow::ensure!(station_path(path), "Unknown chat action");
    let file = dirs::config_dir().ok_or_else(|| anyhow::anyhow!("AppData not found"))?
        .join("AntigravityRemote/config.json");
    let config: Value = serde_json::from_slice(&std::fs::read(file)?)?;
    let token = config["token"].as_str().unwrap_or_default();
    anyhow::ensure!(token.len() >= 32 && token.bytes().all(|b| b.is_ascii_graphic()), "Check Workstation pairing");
    let body = serde_json::to_vec(&args["body"])?;
    let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, 8766))
        .map_err(|_| anyhow::anyhow!("Start the Workstation bridge on this computer."))?;
    let timeout = Some(station_timeout(path));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    write!(socket, "POST {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len())?;
    socket.write_all(&body)?;
    let mut response = String::new();
    socket.take(24 * 1024 * 1024).read_to_string(&mut response)?;
    let (head, data) = response.split_once("\r\n\r\n").ok_or_else(|| anyhow::anyhow!("Invalid bridge reply"))?;
    let reply: Value = serde_json::from_str(data)?;
    anyhow::ensure!(head.split_whitespace().nth(1)==Some("200"), "{}",reply["error"].as_str().unwrap_or("Workstation bridge needs an update or pairing"));
    Ok(reply)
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
            "workstation" => workstation(a).map_err(err),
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
                let pictures: Vec<crate::images::Pasted> = if a["images"].is_null() { vec![] } else { serde_json::from_value(a["images"].clone()).map_err(err)? };
                core.send_with(id_of(a)?, a["text"].as_str().unwrap_or_default(), &pictures).map_err(err)?;
                done
            }
            // A kept picture (pasted, read or shown) by its name, as a `data:` address.
            "image_data" => Ok(json!(crate::images::data_url(&core.images_dir(), a["name"].as_str().unwrap_or_default()).map_err(err)?)),
            "chat_interrupt" => {
                core.interrupt(id_of(a)?).map_err(err)?;
                done
            }
            "screen_text" => Ok(json!(core.screen(id_of(a)?, a["lines"].as_u64().unwrap_or(40) as usize).map_err(err)?)),
            "new_thread" => {
                let account = str_of(a, "account").ok_or("an account is needed")?;
                let cwd = str_of(a, "cwd").filter(|c| !c.is_empty()).unwrap_or_else(|| core.default_cwd());
                Ok(json!(core.new_from_window(account, cwd, a["item"].as_str(), a["title"].as_str()).map_err(err)?))
            }
            // The fixes of the folder's project, and the id a new one would take (null: no project).
            "fixes" => {
                let dir = a["dir"].as_str().unwrap_or_default();
                Ok(json!({ "fixes": crate::items::fixes_of(dir), "next": crate::items::next_fix(dir) }))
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
                core.rename(id_of(a)?, a["title"].as_str().unwrap_or_default()).map_err(err)?;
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
    fn accounts_a_new_thread_runs_on_the_account_the_window_names() {
        let (core, spawner, _d) = threads::testing::core();
        let ember = Ember::new(core.clone());
        for (who, config) in [("main", "cfg-main"), ("sub", "cfg-sub"), ("main", "cfg-main")] {
            let id = ember.call("new_thread", json!({ "account": who, "cwd": null, "title": "Hello" })).unwrap().as_u64().unwrap() as u32;
            assert_eq!(core.get(id).unwrap().account, who);
            let (spec, _) = spawner.last();
            let dir = spec.env.set.iter().find(|(k, _)| k == "CLAUDE_CONFIG_DIR").map(|(_, v)| v.clone()).unwrap_or_default();
            assert!(dir.ends_with(config), "{who} launched with CLAUDE_CONFIG_DIR={dir}");
        }
        assert!(ember.call("new_thread", json!({ "account": "nobody", "title": "Hello" })).is_err());
    }

    /// A project with a plan (S016, S017), a project.toml and a FIXES.md listing F001.
    fn fixture(d: &std::path::Path) -> String {
        let a = d.join("A");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("project.toml"), "name = \"Alpha\"\n").unwrap();
        std::fs::write(a.join("FIXES.md"), "# Alpha · Fixes\n\n## [x] F001 · Old fix\n> thread: #1\n").unwrap();
        a.to_string_lossy().into_owned()
    }

    #[test]
    fn rename_keeps_the_id_refiles_or_lists_a_new_fix() {
        let (core, _s, d) = threads::testing::core();
        let a = fixture(d.path());
        core.set_plans(Arc::new(threads::testing::FakePlans(vec![("A".into(), vec!["S016", "S017"])])));
        let ember = Ember::new(core.clone());
        let id = ember.call("new_thread", json!({ "account": "main", "cwd": a, "item": "S016", "title": "Latest fixes" })).unwrap().as_u64().unwrap() as u32;
        let rename = |t: &str| ember.call("rename_thread", json!({ "id": id, "title": t }));
        let now = || {
            let t = core.get(id).unwrap();
            (t.item.unwrap_or_default(), t.title)
        };
        let is = |item: &str, title: &str| (item.to_string(), title.to_string());
        rename("Better name").unwrap();
        assert_eq!(now(), is("S016", "S016 Better name"), "no id typed: the item stays in front");
        rename("S016 Same item").unwrap();
        assert_eq!(now(), is("S016", "S016 Same item"));
        rename("S017 Next step").unwrap();
        assert_eq!(now(), is("S017", "S017 Next step"), "another item of the plan: filed under it, no old id in front");
        rename("F001 Old fix again").unwrap();
        assert_eq!(now(), is("F001", "F001 Old fix again"), "a listed fix");
        rename("F003 Latest fixes").unwrap();
        assert_eq!(now(), is("F003", "F003 Latest fixes"), "a new fix");
        let fixes = std::fs::read_to_string(std::path::Path::new(&a).join("FIXES.md")).unwrap();
        let number = core.get(id).unwrap().number;
        assert!(fixes.contains(&format!("## [~] F003 · Latest fixes\n> thread: #{number}\n")), "{fixes}");
        assert!(fixes.contains("## [x] F001 · Old fix"), "the old entries stay");
        let e = rename("S099 Nowhere").unwrap_err();
        assert!(e.contains("S099"), "{e}");
        assert_eq!(now(), is("F003", "F003 Latest fixes"), "a refused rename changes nothing");
        rename("S017").unwrap();
        assert_eq!(now(), is("S017", "S017 Latest fixes"), "only an id: the short name stays");
        assert!(rename("S017 one two three four five").is_err(), "too long");
        rename("  ").unwrap();
        assert_eq!(now(), is("S017", "S017 Latest fixes"));
    }

    #[test]
    fn rename_a_thread_without_a_plan_takes_the_title_as_typed() {
        let (core, _s, _d) = threads::testing::core();
        let ember = Ember::new(core.clone());
        let id = ember.call("new_thread", json!({ "account": "main", "cwd": null, "title": "Hello" })).unwrap().as_u64().unwrap() as u32;
        ember.call("rename_thread", json!({ "id": id, "title": "S001 Not a plan item" })).unwrap();
        let t = core.get(id).unwrap();
        assert_eq!((t.item, t.title.as_str()), (None, "S001 Not a plan item"));
    }

    #[test]
    fn fixes_the_window_starts_a_thread_under_a_new_one() {
        let (core, _s, d) = threads::testing::core();
        let a = d.path().join("A");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(a.join("project.toml"), "name = \"Alpha\"\n").unwrap();
        let a = a.to_string_lossy().into_owned();
        core.set_plans(Arc::new(threads::testing::FakePlans(vec![("A".into(), vec!["S001"])])));
        let ember = Ember::new(core.clone());
        let f = ember.call("fixes", json!({ "dir": a })).unwrap();
        assert_eq!((f["fixes"].as_array().map(Vec::len), f["next"].as_str()), (Some(0), Some("F001")));
        let id = ember.call("new_thread", json!({ "account": "sub", "cwd": a, "item": "F001", "title": "Lamp flicker" })).unwrap().as_u64().unwrap() as u32;
        let t = core.get(id).unwrap();
        assert_eq!((t.item.as_deref(), t.title.as_str(), t.account.as_str()), (Some("F001"), "F001 Lamp flicker", "sub"));
        let file = std::fs::read_to_string(std::path::Path::new(&a).join("FIXES.md")).unwrap();
        assert!(file.starts_with("# Alpha · Fixes\n"), "{file}");
        assert!(file.contains(&format!("## [~] F001 · Lamp flicker\n> thread: #{}\n", t.number)), "{file}");
        let f = ember.call("fixes", json!({ "dir": a })).unwrap();
        assert_eq!((f["fixes"][0]["id"].as_str(), f["next"].as_str()), (Some("F001"), Some("F002")));
        // A listed fix: the thread works under it, nothing is added.
        let again = ember.call("new_thread", json!({ "account": "main", "cwd": a, "item": "F001", "title": "Second look" })).unwrap().as_u64().unwrap() as u32;
        assert_eq!(core.get(again).unwrap().title, "F001 Second look");
        assert_eq!(std::fs::read_to_string(std::path::Path::new(&a).join("FIXES.md")).unwrap().matches("F001").count(), 1);
        // A folder that is no project has no fixes.
        let b = d.path().join("B");
        std::fs::create_dir_all(&b).unwrap();
        let b = b.to_string_lossy().into_owned();
        let f = ember.call("fixes", json!({ "dir": b })).unwrap();
        assert!(f["next"].is_null());
        assert!(ember.call("new_thread", json!({ "account": "main", "cwd": b, "item": "F001", "title": "x" })).is_err());
        // The front door (a Master) still lists a fix itself first.
        assert!(core.item_title(&a, Some("F009"), Some("x"), None).is_err());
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
        assert!(m["plain"] == true && m["error"].is_null(), "a plain folder: {m}");
        std::fs::write(none.join("project.toml"), "name = \"B\"
").unwrap();
        let m = ember.call("plan_map", json!({ "dir": none.to_string_lossy() })).unwrap();
        assert!(m["plain"] == false && m["error"].as_str().unwrap().contains("no plan yet"), "a project without its plan: {m}");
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
        let inheritance = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/inheritance.json")).unwrap();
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
        file.save(json!({ "appName": "Workbench", "modules": { "breeze": { "helperPath": "" } }, "projects": [] })).unwrap();
        let core = Core::with_settings(d.path().to_path_buf(), file.clone(), Box::new(Arc::new(threads::testing::FakeSpawner::default())));
        assert_eq!(file.get()["accounts"][0]["id"], "main", "Ember's defaults are filled in");
        let mut s = core.settings();
        s.default_effort = Some("high".into());
        core.save_settings(s).unwrap();
        let back: Value = serde_json::from_str(&std::fs::read_to_string(d.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(back["defaultEffort"], "high");
        assert_eq!(back["modules"]["breeze"]["helperPath"], "", "Shell's fields are untouched");
        assert_eq!(back["appName"], "Workbench");
    }

    #[test]
    fn the_relay_takes_every_path_the_android_app_uses_and_nothing_else() {
        // Android `workstation/bridge.py` ALLOWED_PATHS: the Dispatch Card, Decision card, catalog,
        // seats, quotas and threads go through the same relay as the chat.
        for path in ["/chat", "/send", "/config", "/seats", "/models", "/consumption", "/reset", "/proposal/approve", "/proposal/update",
            "/proposal/cancel", "/choice/select", "/choice/dismiss", "/job/cancel", "/jobs", "/threads", "/thread/read", "/workspaces", "/report"] {
            assert!(station_path(path), "{path}");
        }
        for path in ["", "/", "/admin", "/chat/../x", "proposal/approve", "/PROPOSAL/APPROVE"] {
            assert!(!station_path(path), "{path}");
        }
        assert!(station_timeout("/models") > station_timeout("/chat"), "slow readers get Android's 20 s and more");
        assert_eq!(station_timeout("/consumption").as_secs(), 25);
        let refused = workstation(&serde_json::json!({"path": "/admin", "body": {}})).unwrap_err();
        assert_eq!(refused.to_string(), "Unknown chat action");
    }
}
