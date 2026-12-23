//! Ember as one of Shell's modules: the threads, their chat and the accounts' usage. It starts the
//! front door, the usage reader and the thread list's events, answers the window's commands
//! (`call`) and streams a thread's conversation (`stream("chat")`), and ends the threads when the
//! app closes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Value, json};
use shell_contract::{Emit, Module, Sink};

use crate::catalog::{Access, Provider};
use crate::inherit::Inheritance;
use crate::mcp;
use crate::threads::{self, Config, Core, NewChat, Role, ThreadInfo};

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

fn config_of(a: &Value) -> Config {
    Config { model: str_of(a, "model"), effort: str_of(a, "effort"), access: a["access"].as_str().and_then(Access::parse) }
}

fn role_of(a: &Value) -> Option<Role> {
    match a["role"].as_str() {
        Some("orchestrator") => Some(Role::Orchestrator),
        Some("evaluator") => Some(Role::Evaluator),
        _ => None,
    }
}

/// Who is watching: every window and phone names itself, so each has its own view of a chat.
fn viewer(a: &Value) -> &str {
    a["viewer"].as_str().unwrap_or("window")
}

/// A thread as the lists show it: without its long texts, which are asked for when one is opened
/// (with two hundred threads they are megabytes, sent again at every change).
fn row(t: &ThreadInfo) -> Value {
    let mut v = serde_json::to_value(t).unwrap_or_default();
    v["task"] = Value::Null;
    if let Some(r) = &t.report {
        v["report"] = json!({ "status": r.status, "summary": threads::truncate(&r.summary, 240), "at": r.at });
    }
    v
}

/// Tells the windows only which threads changed, and which are gone.
#[derive(Default)]
struct Told(HashMap<u32, Value>);

impl Told {
    fn news(&mut self, list: &[ThreadInfo]) -> Option<Value> {
        let mut changed = vec![];
        for t in list {
            let r = row(t);
            if self.0.get(&t.id) != Some(&r) {
                self.0.insert(t.id, r.clone());
                changed.push(r);
            }
        }
        let here: std::collections::HashSet<u32> = list.iter().map(|t| t.id).collect();
        let gone: Vec<u32> = self.0.keys().filter(|id| !here.contains(id)).copied().collect();
        self.0.retain(|id, _| here.contains(id));
        (!changed.is_empty() || !gone.is_empty()).then(|| json!({ "changed": changed, "gone": gone }))
    }
}

/// The switcher's projects, where they are now (`places.rs`).
fn places(core: &Core) -> Value {
    let saved = core.settings().extra.get("projects").and_then(Value::as_array).cloned().unwrap_or_default();
    core.places.view(&saved)
}

impl Module for Ember {
    fn id(&self) -> &'static str {
        "ember"
    }

    fn init(&self) -> Value {
        let core = &self.core;
        let rows = |l: Vec<ThreadInfo>| l.iter().map(row).collect::<Vec<_>>();
        json!({
            "threads": rows(core.list()),
            "saved": rows(core.saved()),
            "cards": core.cards.all(),
            "wakes": core.wakes.all(),
            "evals": core.evals.all(),
            "places": places(core),
            "catalog": core.catalog.view(&core.settings()),
            "choices": core.choices(),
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
        // Endings, waves, limits and wakes (`flow.rs`); it may start programs, so not on the server's
        // own threads.
        let work = core.clone();
        std::thread::Builder::new().name("flow".into()).spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                work.tick();
            }
        })?;
        core.save_lazily();
        let saver = core.clone();
        std::thread::Builder::new().name("save".into()).spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                saver.save_now();
            }
        })?;
        let t = emit.clone();
        core.set_teller(Box::new(move |what, v| t(what, v)));
        learn_models(core.clone());
        let e = emit.clone();
        core.usage.set_listener(Box::new(move |view| {
            e("usage", serde_json::to_value(view).unwrap_or_default());
        }));
        start_usage(core.clone());
        let told = Mutex::new(Told::default());
        core.set_listener(Box::new(move |list| {
            // Told while the list is held still, so two changes never arrive the wrong way round.
            let mut told = told.lock().unwrap();
            if let Some(news) = told.news(&list) {
                emit("threads", news);
            }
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
                core.detach(id_of(a)?, viewer(a));
                done
            }
            // The part of a conversation before what the view was given.
            "chat_earlier" => {
                let (from, events) = core.earlier(id_of(a)?, a["before"].as_u64().unwrap_or(0) as usize, a["count"].as_u64().unwrap_or(400).min(2000) as usize).map_err(err)?;
                Ok(json!({ "from": from, "events": events }))
            }
            // The person's answer to what a chat asked: `{allow, answers?, message?}`.
            "chat_answer" => {
                core.answer(id_of(a)?, a["ask"].as_str().unwrap_or_default(), a["said"].clone()).map_err(err)?;
                done
            }
            "chat_sent" => core.what_is_sent(id_of(a)?).map_err(err),
            // Opens a chat (or the project's Orchestrator or Evaluator) with its first message.
            "open_chat" => {
                let provider = a["provider"].as_str().and_then(Provider::parse);
                let config = config_of(a);
                match (provider, role_of(a)) {
                    (Some(p), Some(r)) => core.remember_seat(r, p, &config, str_of(a, "account")).map_err(err)?,
                    (Some(p), None) => core.remember(p, &config, Some(str_of(a, "account"))).map_err(err)?,
                    _ => {}
                }
                let new = NewChat { role: role_of(a), provider, account: str_of(a, "account"), config, cwd: str_of(a, "cwd").unwrap_or_default(), text: str_of(a, "text").unwrap_or_default(), pictures: pictures(a)? };
                Ok(json!(core.open_chat(&new).map_err(err)?))
            }
            // What new chats start with, chosen before one is open.
            "choose" => {
                let p = a["provider"].as_str().and_then(Provider::parse).ok_or("a provider is needed")?;
                if let Some(r) = role_of(a) {
                    core.remember_seat(r, p, &config_of(a), str_of(a, "account")).map_err(err)?;
                    return done;
                }
                let account = a.as_object().is_some_and(|o| o.contains_key("account")).then(|| str_of(a, "account"));
                core.remember(p, &config_of(a), account).map_err(err)?;
                done
            }
            // An empty context, in the same chat.
            "chat_reset" => {
                core.reset(id_of(a)?).map_err(err)?;
                done
            }
            "context" => {
                core.set_context(a["tokens"].as_u64().unwrap_or(0) as u32).map_err(err)?;
                done
            }
            "catalog" => Ok(core.catalog.view(&core.settings())),
            "card_run" => {
                core.run_card(id_of(a)?).map_err(err)?;
                done
            }
            "card_edit" => {
                core.edit_card(id_of(a)?, &a["workers"]).map_err(err)?;
                done
            }
            "card_cancel" => {
                core.cancel_card(id_of(a)?).map_err(err)?;
                done
            }
            // Evaluations (`evals.rs`): the batches that wait, and what is done with them.
            "eval_add" => {
                let t = core.get(id_of(a)?).ok_or("no such thread")?;
                core.await_evaluation(t.project.as_deref().unwrap_or(&t.cwd), &[t.id], &[]);
                done
            }
            "eval_split" => {
                core.split_eval(id_of(a)?, a["thread"].as_u64().unwrap_or(0) as u32).map_err(err)?;
                done
            }
            "eval_append" => {
                core.append_eval(id_of(a)?, a["to"].as_u64().unwrap_or(0) as u32).map_err(err)?;
                done
            }
            "eval_drop" => {
                core.drop_eval(id_of(a)?, a["thread"].as_u64().map(|t| t as u32)).map_err(err)?;
                done
            }
            "eval_text" => Ok(crate::evals::preview(core, a)),
            "evaluate" => Ok(json!(core.evaluate(id_of(a)?).map_err(err)?)),
            "evaluate_all" => Ok(json!(core.evaluate_all(a["dir"].as_str().unwrap_or_default()).map_err(err)?)),
            "wake_set" => {
                let at = a["at"].as_u64().ok_or("a time is needed")?;
                let prompt = str_of(a, "prompt").filter(|p| !p.trim().is_empty()).unwrap_or_else(|| crate::flow::GO_ON.into());
                core.add_wake(crate::flow::Wake { thread: id_of(a)?, at, prompt, why: "you set it".into(), ..Default::default() });
                done
            }
            "wake_cancel" => {
                core.cancel_wake(id_of(a)?);
                done
            }
            "quotas" => {
                let c = core.clone();
                let now = a["refresh"].as_bool().unwrap_or(false);
                std::thread::spawn(move || {
                    if c.quotas.refresh(&c.settings(), now) {
                        c.emit("quotas", c.quotas.view());
                    }
                });
                Ok(core.quotas.view())
            }
            // The project's divisions; one that has none shows its report files.
            "reports" => {
                let root = Path::new(a["dir"].as_str().unwrap_or_default());
                let divisions = crate::divisions::view(root, &core.read_marks(), None);
                let files = if divisions.as_array().is_some_and(|l| l.is_empty()) { crate::reports::list(root) } else { json!([]) };
                Ok(json!({ "divisions": divisions, "files": files }))
            }
            "division" => crate::divisions::view(Path::new(a["dir"].as_str().unwrap_or_default()), &core.read_marks(), Some(a["tag"].as_str().unwrap_or_default())).get(0).cloned().ok_or_else(|| "this report is not there any more".to_string()),
            "division_read" => {
                let sections: Vec<String> = a["sections"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect();
                crate::divisions::read(Path::new(a["dir"].as_str().unwrap_or_default()), &core.read_marks(), a["tag"].as_str().unwrap_or_default(), &sections).map_err(err)?;
                core.emit("reports", json!({}));
                done
            }
            "report" => crate::reports::read(Path::new(a["dir"].as_str().unwrap_or_default()), a["report"].as_str().unwrap_or_default(), &project_threads(core, a)).map_err(err),
            // A picture named in a report or a reply.
            "file_picture" => {
                let folder = PathBuf::from(a["folder"].as_str().unwrap_or_default());
                let known = core.settings().extra.get("projects").and_then(Value::as_array).into_iter().flatten().filter_map(|p| p["path"].as_str().map(PathBuf::from)).collect::<Vec<_>>();
                let mut allowed = known;
                allowed.extend(core.settings().project_dir.map(PathBuf::from));
                allowed.push(core.images_dir());
                allowed.extend(core.list().into_iter().filter(|t| Path::new(&t.cwd) == folder).map(|t| PathBuf::from(t.cwd)));
                Ok(json!(crate::reports::picture(a["name"].as_str().unwrap_or_default(), &folder, &allowed).map_err(err)?))
            }
            "folders" => crate::folders::list(a["path"].as_str().unwrap_or_default()).map_err(err),
            // Another project for the switcher, or one taken off it (its folder and threads stay).
            "projects_set" => {
                let list = a["projects"].as_array().cloned().ok_or("a list is needed")?;
                core.settings_file.update(|m| {
                    m.insert("projects".into(), Value::Array(list.clone()));
                }).map_err(err)?;
                core.emit("projects", Value::Array(list));
                core.emit("places", places(core));
                core.changed();
                done
            }
            // Switches a thread's model and effort, and makes them the ones new threads start with.
            "set_thread_config" => {
                let c = config_of(a);
                if let Some(id) = a["id"].as_u64() {
                    core.set_config(id as u32, &c).map_err(err)?;
                    let t = core.get(id as u32).ok_or("no such thread")?;
                    if t.role.seat() {
                        let account = Some(t.account.clone()).filter(|a| !a.is_empty());
                        core.remember_seat(t.role, t.provider, &Config { model: t.model, effort: t.effort, access: Some(t.access) }, account).map_err(err)?;
                    } else {
                        core.remember(t.provider, &Config { model: c.model, effort: t.effort, access: c.access }, None).map_err(err)?;
                    }
                } else {
                    core.set_defaults(&c).map_err(err)?;
                }
                done
            }
            "chat_send" => {
                core.send_with(id_of(a)?, a["text"].as_str().unwrap_or_default(), &pictures(a)?).map_err(err)?;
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
            "move_thread" => Ok(json!(match a["account"].as_str() {
                Some(to) => core.move_to(id_of(a)?, to),
                None => core.move_to_other(id_of(a)?),
            }
            .map_err(err)?)),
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
            "chat" => self.core.attach(id_of(&args)?, viewer(&args), Box::new(move |batch| sink(Value::Array(batch)))).map_err(err),
            _ => Err(format!("ember has no stream '{cmd}'")),
        }
    }

    fn stop(&self) {
        // The list is already on disk (saved at every change); end the processes.
        self.core.stop_all();
    }
}

fn pictures(a: &Value) -> Result<Vec<crate::images::Pasted>, String> {
    if a["images"].is_null() { Ok(vec![]) } else { serde_json::from_value(a["images"].clone()).map_err(err) }
}

/// The threads of the project a command names.
fn project_threads(core: &Core, a: &Value) -> Vec<ThreadInfo> {
    let key = crate::inherit::norm(a["dir"].as_str().unwrap_or_default());
    core.list().into_iter().filter(|t| t.project.as_deref().is_some_and(|p| crate::inherit::norm(p) == key)).collect()
}

/// Gemini's CLI tells its models only when asked: once at the start, then daily. (Claude Code lists
/// its own whenever a session opens, Codex keeps its list in a file.)
fn learn_models(core: Arc<Core>) {
    let _ = std::thread::Builder::new().name("models".into()).spawn(move || {
        loop {
            let s = core.settings();
            let said = crate::catalog::program(Provider::Gemini, &s).and_then(|p| crate::catalog::output(&p, &["models"], None, 25));
            if said.is_some_and(|t| core.catalog.hear(Provider::Gemini, crate::catalog::gemini_models(&t))) {
                core.emit("catalog", core.catalog.view(&s));
            }
            std::thread::sleep(std::time::Duration::from_secs(24 * 3600));
        }
    });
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
    fn the_windows_are_told_only_what_changed_without_the_long_texts() {
        let (core, _s, _d) = threads::testing::core();
        let id = core.spawn(threads::SpawnReq { account: "main".into(), task: Some("a long brief".into()), ..Default::default() }).unwrap();
        core.report(id, "done", &"x".repeat(9000), Some("details".into())).unwrap();
        let mut told = Told::default();
        let first = told.news(&core.list()).unwrap();
        assert_eq!(first["changed"][0]["id"], id);
        assert!(first["changed"][0]["task"].is_null() && first["changed"][0]["report"]["details"].is_null());
        assert!(first.to_string().len() < 2500);
        assert!(told.news(&core.list()).is_none(), "nothing new, nothing said");
        let other = core.spawn(threads::SpawnReq { account: "sub".into(), task: Some("b".into()), ..Default::default() }).unwrap();
        let news = told.news(&core.list()).unwrap();
        assert_eq!((news["changed"].as_array().map(Vec::len), news["changed"][0]["id"].as_u64()), (Some(1), Some(other as u64)));
        core.close(id);
        assert_eq!(told.news(&core.list()).unwrap()["gone"], json!([id]));
    }

    #[test]
    fn a_chat_opens_with_its_message_and_its_choices_are_kept_for_the_next() {
        let (core, spawner, d) = threads::testing::core();
        let ember = Ember::new(core.clone());
        let dir = d.path().to_string_lossy().into_owned();
        let open = |v: Value| ember.call("open_chat", v).unwrap().as_u64().unwrap() as u32;
        let id = open(json!({ "provider": "claude", "account": "sub", "model": "haiku", "effort": "low", "cwd": dir, "text": "Fix the lamp. It flickers." }));
        let t = core.get(id).unwrap();
        assert_eq!((t.title.as_str(), t.account.as_str(), t.model.as_deref(), t.item), ("Fix the lamp", "sub", Some("haiku"), None));
        assert_eq!(spawner.of(id).sent.lock().unwrap()[0], "Fix the lamp. It flickers.");
        let c = core.choices();
        assert_eq!((c["provider"].as_str(), c["choices"]["claude"]["account"].as_str(), c["choices"]["claude"]["model"].as_str()), (Some("claude"), Some("sub"), Some("haiku")));
        // Codex has no account; its own choices are apart from Claude's.
        let id = open(json!({ "provider": "codex", "account": "main", "model": "gpt-6.2-sol", "effort": "ultra", "access": "read", "cwd": dir, "text": "Look" }));
        let t = core.get(id).unwrap();
        assert_eq!((t.provider, t.account.as_str(), t.access), (Provider::Codex, "", Access::Read));
        assert_eq!(spawner.last().0.turns.unwrap().model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(core.choices()["choices"]["claude"]["model"], "haiku");
        // The two seats: one of each per project, opened by the first message.
        let o = open(json!({ "role": "orchestrator", "cwd": dir, "text": "Hi" }));
        assert_eq!(open(json!({ "role": "orchestrator", "cwd": dir, "text": "Again" })), o);
        assert_eq!((core.get(o).unwrap().title.as_str(), core.get(o).unwrap().provider), ("Orchestrator", Provider::Codex), "with nothing chosen for it, on the last choice");
        core.set_archived(o, true);
        assert_ne!(open(json!({ "role": "orchestrator", "cwd": dir, "text": "Fresh" })), o, "a new one after the old is put away");
    }
}
