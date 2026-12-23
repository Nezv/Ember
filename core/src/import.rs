//! Conversations from the phone's old bridge (`tools/import_bridge.py` writes them into
//! `<data>/import/`): each becomes a chat of its project here, its messages the part before. The
//! Orchestrators go on where they were; the Evaluators' go to History, since an Evaluator starts
//! with nothing but the work it judges. A file taken in is renamed, so it is taken once.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::threads::{Core, Role, ThreadInfo, now_ms};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    role: Role,
    cwd: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    effort: Option<String>,
    account: String,
    messages: Vec<Message>,
}

#[derive(Deserialize)]
struct Message {
    /// user, assistant, or what the window said by itself.
    kind: String,
    text: String,
}

fn event(m: &Message) -> Value {
    match m.kind.as_str() {
        "user" => json!({ "type": "user", "message": { "role": "user", "content": m.text } }),
        "assistant" => json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": m.text }] } }),
        "divider" => json!({ "type": "tandem", "kind": "switch", "text": m.text }),
        _ => json!({ "type": "tandem", "kind": "info", "text": m.text }),
    }
}

impl Core {
    /// Puts the conversations that wait in `<data>/import/` on the saved list, before it is read.
    pub(crate) fn take_imports(&self, saved: &mut Vec<ThreadInfo>) {
        let mut files: Vec<_> = std::fs::read_dir(self.data_dir.join("import")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        files.sort();
        for f in files {
            match self.take_import(&f, saved) {
                Ok(t) => {
                    saved.push(t);
                    let _ = std::fs::rename(&f, f.with_extension("taken"));
                }
                Err(e) => eprintln!("{} was not taken in: {e}", f.display()),
            }
        }
    }

    fn take_import(&self, file: &Path, saved: &[ThreadInfo]) -> anyhow::Result<ThreadInfo> {
        let c: Chat = serde_json::from_str(&std::fs::read_to_string(file)?)?;
        let before = uuid::Uuid::new_v4().to_string();
        let record = self.record_of(&before);
        std::fs::create_dir_all(record.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(&record, c.messages.iter().map(|m| event(m).to_string() + "\n").collect::<String>())?;
        let key = crate::inherit::norm(&c.cwd);
        let taken = saved.iter().any(|t| t.role == c.role && !t.archived && crate::inherit::norm(&t.cwd) == key);
        let now = now_ms();
        Ok(serde_json::from_value(json!({
            "id": saved.iter().map(|t| t.id).max().unwrap_or(0) + 1,
            "number": saved.iter().map(|t| t.number).max().unwrap_or(0) + 1,
            "role": c.role, "account": c.account, "title": if c.role == Role::Orchestrator { "Orchestrator" } else { "Evaluator" },
            "sorted": true, "cwd": c.cwd, "sessionId": uuid::Uuid::new_v4().to_string(), "status": "exited",
            "startedAt": now, "statusAt": now, "activityAt": now, "model": c.model, "effort": c.effort,
            "archived": taken || c.role != Role::Orchestrator,
            "earlier": [{ "provider": "gemini", "sessionId": before }],
        }))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::testing::{self, FakeSpawner};
    use std::sync::Arc;

    #[test]
    fn the_phones_old_chats_go_on_here_once() {
        let (core, _s, d) = testing::core();
        drop(core);
        let dir = d.path().join("import");
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = d.path().to_string_lossy().into_owned();
        let chat = |role: &str| json!({ "role": role, "cwd": cwd, "model": "opus", "effort": "high", "account": "sub", "messages": [{ "kind": "user", "text": "Plan the lamps" }, { "kind": "assistant", "text": "Three steps." }, { "kind": "divider", "text": "Chat reset" }] }).to_string();
        std::fs::write(dir.join("1.json"), chat("orchestrator")).unwrap();
        std::fs::write(dir.join("2.json"), chat("evaluator")).unwrap();
        std::fs::write(dir.join("3.json"), "not a chat").unwrap();
        let open = || {
            let s = Arc::new(FakeSpawner::default());
            let core = Core::new(d.path().to_path_buf(), Box::new(s.clone()));
            core.restore_saved(&[]).unwrap();
            (core, s)
        };
        let (core, spawner) = open();
        let o = core.seat(Role::Orchestrator, &cwd).expect("the project's Orchestrator");
        assert_eq!(core.list().len(), 2);
        assert!(core.seat(Role::Evaluator, &cwd).is_none() && core.list().iter().any(|t| t.role == Role::Evaluator && t.archived), "an Evaluator starts afresh");
        assert!(core.screen(o, 50).unwrap().contains("> Plan the lamps"));
        // A message goes on with it, on Claude, which is told its place but not what was said (D41).
        core.send(o, "And the signs?").unwrap();
        let (spec, proc) = spawner.last();
        assert_eq!(proc.sent.lock().unwrap().as_slice(), ["And the signs?"]);
        assert!(!spec.args.contains(&"--resume".to_string()), "{:?}", spec.args);
        let at = spec.args.iter().position(|a| a == "--append-system-prompt-file").expect("its place");
        assert!(!std::fs::read_to_string(&spec.args[at + 1]).unwrap().contains("Three steps."));
        core.save_now();
        drop(core);
        assert_eq!(open().0.list().len(), 2, "taken once");
        assert!(dir.join("3.json").is_file(), "what can't be read stays");
    }
}
