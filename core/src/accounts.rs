//! Accounts and settings: which Claude Code config folder each account uses, where claude.exe is,
//! and the environment a thread is launched with (the same as the claude-main / claude-sub launchers).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Short id used everywhere ("main", "sub").
    pub id: String,
    /// What the UI shows.
    pub label: String,
    /// `CLAUDE_CONFIG_DIR` for this account; `None` = Claude Code's default folder (`~\.claude`).
    pub config_dir: Option<String>,
    /// Fields this version doesn't use, kept as they were.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Ember's fields of the shared settings file (`shell_contract::SettingsFile`, Shell's): the app's
/// name and the modules' sections are Shell's, and arrive in `extra`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The accounts threads can run on.
    pub accounts: Vec<Account>,
    pub claude_path: String,
    /// Adds `--dangerously-skip-permissions`, like the launchers.
    pub skip_permissions: bool,
    /// More arguments for every thread (e.g. `--model`, `opus`).
    pub extra_args: Vec<String>,
    /// The project folder new threads start in.
    pub project_dir: Option<String>,
    /// The model and effort new threads start with: the last ones chosen in the window.
    pub default_model: Option<String>,
    pub default_effort: Option<String>,
    /// What new chats start on, the last choices made on any device: the provider, and for each
    /// provider its model, effort, account and access. Claude's model and effort are the two above.
    pub default_provider: crate::catalog::Provider,
    pub choices: std::collections::BTreeMap<String, Choice>,
    /// What the Orchestrator and the Evaluator run on, each its own.
    pub seats: std::collections::BTreeMap<String, SeatChoice>,
    /// Tokens a Claude chat grows to before it is compacted (from its next start).
    pub context_window: u32,
    /// The other CLIs; none = where they are usually installed.
    pub codex_path: Option<String>,
    pub agy_path: Option<String>,
    /// A chat that hit its usage limit goes on by itself once it resets.
    pub resume_after_limit: bool,
    /// A worker that hit it goes on at once on the other account, when that one has room.
    pub move_when_limited: bool,
    /// Fields that aren't Ember's (the app's name, the projects, other modules' sections).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// What was last chosen for a provider.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Claude: an account, or none for the one with most room.
    pub account: Option<String>,
    pub access: Option<crate::catalog::Access>,
}

/// What a seat runs on.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SeatChoice {
    pub provider: crate::catalog::Provider,
    #[serde(flatten)]
    pub choice: Choice,
}

impl Default for Settings {
    fn default() -> Self {
        let home = home();
        let local_claude = home.join(".local").join("bin").join("claude.exe");
        Settings {
            accounts: vec![
                Account {
                    id: "main".into(),
                    label: "Main".into(),
                    config_dir: Some(home.join(".claude-main").to_string_lossy().into_owned()),
                    extra: Default::default(),
                },
                Account { id: "sub".into(), label: "Sub".into(), config_dir: None, extra: Default::default() },
            ],
            claude_path: if local_claude.exists() {
                local_claude.to_string_lossy().into_owned()
            } else {
                "claude".into()
            },
            skip_permissions: true,
            extra_args: vec![],
            project_dir: None,
            default_model: Some("opus".into()),
            default_effort: Some("medium".into()),
            default_provider: Default::default(),
            choices: Default::default(),
            seats: Default::default(),
            context_window: crate::hooks::CONTEXT_WINDOW,
            codex_path: None,
            agy_path: None,
            resume_after_limit: true,
            move_when_limited: true,
            extra: Default::default(),
        }
    }
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

impl Settings {
    /// Ember's view of the settings file's contents; missing fields take the defaults.
    pub fn from_value(v: serde_json::Value) -> Settings {
        let mut s = serde_json::from_value::<Settings>(v).unwrap_or_default();
        if s.accounts.is_empty() {
            s.accounts = Settings::default().accounts;
        }
        s
    }

    /// Ember's own fields, as they go into the settings file (never the others in `extra`).
    pub fn own_fields(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut v = match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => Default::default(),
        };
        for k in self.extra.keys() {
            v.remove(k);
        }
        v
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// What a new chat on a provider starts with, where nothing else is said.
    pub fn choice(&self, p: crate::catalog::Provider) -> Choice {
        let mut c = self.choices.get(p.id()).cloned().unwrap_or_default();
        if p.is_claude() {
            c.model = self.default_model.clone();
            c.effort = self.default_effort.clone();
        }
        c
    }

    /// The account that isn't `id` (for "move to the other account").
    pub fn other_account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id != id)
    }
}

impl Account {
    /// The folder Claude Code keeps this account's sign-in, settings and transcripts in.
    pub fn config_path(&self) -> PathBuf {
        match &self.config_dir {
            Some(d) if !d.is_empty() => PathBuf::from(d),
            _ => home().join(".claude"),
        }
    }

    /// Environment changes for a thread on this account, applied over the app's own environment:
    /// every inherited `CLAUDE*` variable and `TRACEPARENT` removed (they may come from a Claude
    /// session that started the app), then `CLAUDE_CONFIG_DIR` set when the account has one.
    pub fn env(&self, inherited: impl Iterator<Item = (String, String)>) -> EnvPlan {
        let remove = inherited
            .map(|(k, _)| k)
            .filter(|k| {
                let up = k.to_ascii_uppercase();
                up.starts_with("CLAUDE") || up.starts_with("ANTHROPIC") || up == "TRACEPARENT" || up == "TRACESTATE"
            })
            .collect();
        let mut set = vec![
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
            // The task list the person follows: off by default for newer models in this mode.
            ("CLAUDE_CODE_ENABLE_TODO_TOOLS".to_string(), "1".to_string()),
        ];
        if let Some(d) = self.config_dir.as_ref().filter(|d| !d.is_empty()) {
            let _ = std::fs::create_dir_all(d);
            set.push(("CLAUDE_CONFIG_DIR".into(), d.clone()));
        }
        EnvPlan { remove, set }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnvPlan {
    pub remove: Vec<String>,
    pub set: Vec<(String, String)>,
}

/// Where a session's transcript is: `<config>/projects/<project folder>/<session>.jsonl`.
pub fn find_transcript(config: &Path, session_id: &str) -> Option<PathBuf> {
    let projects = config.join("projects");
    let name = format!("{session_id}.jsonl");
    std::fs::read_dir(&projects).ok()?.flatten().find_map(|e| {
        let p = e.path().join(&name);
        p.is_file().then_some(p)
    })
}

/// Copies a session's transcript (and its folder of subagent transcripts) from one account's
/// config folder to the other's, under the same project folder name, so `--resume` finds it there.
/// Nothing is deleted. Returns false when there is no transcript yet.
pub fn copy_transcript(from: &Path, to: &Path, session_id: &str) -> anyhow::Result<bool> {
    let Some(file) = find_transcript(from, session_id) else { return Ok(false) };
    let project = file.parent().and_then(|p| p.file_name()).ok_or_else(|| anyhow::anyhow!("bad transcript path"))?;
    let target = to.join("projects").join(project);
    std::fs::create_dir_all(&target)?;
    std::fs::copy(&file, target.join(file.file_name().unwrap()))?;
    let extra = file.parent().unwrap().join(session_id);
    if extra.is_dir() {
        copy_dir(&extra, &target.join(session_id))?;
    }
    Ok(true)
}

/// Puts a session's transcript beside the others of `cwd`, where Claude Code looks for it when it is started
/// there: for a thread whose folder moved. What was there stays.
pub fn transcript_to(config: &Path, session_id: &str, cwd: &Path) -> anyhow::Result<()> {
    let Some(file) = find_transcript(config, session_id) else { return Ok(()) };
    let name: String = cwd.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let target = config.join("projects").join(name);
    if file.parent() == Some(target.as_path()) {
        return Ok(());
    }
    std::fs::create_dir_all(&target)?;
    std::fs::copy(&file, target.join(file.file_name().unwrap()))?;
    let extra = file.parent().unwrap().join(session_id);
    if extra.is_dir() {
        copy_dir(&extra, &target.join(session_id))?;
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()))?;
        } else {
            std::fs::copy(&p, to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// The first message a person (or whoever started the thread) put into a transcript.
pub fn first_prompt(transcript: &Path) -> Option<String> {
    use std::io::BufRead;
    let file = std::fs::File::open(transcript).ok()?;
    std::io::BufReader::new(file).lines().map_while(Result::ok).find_map(|line| {
        let v = serde_json::from_str::<serde_json::Value>(&line).ok()?;
        if v["type"] != "user" || v["isMeta"] == true || v["isSidechain"] == true {
            return None;
        }
        let c = &v["message"]["content"];
        let text = c.as_str().map(String::from).unwrap_or_else(|| {
            c.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n")
        });
        // What the CLI itself puts in (commands, reminders) starts with a tag.
        let t = text.trim();
        (!t.is_empty() && !t.starts_with('<') && !t.starts_with("[Request interrupted")).then(|| t.to_string())
    })
}

/// The text of the last assistant message in a transcript (subagents' lines skipped).
pub fn last_assistant_text(transcript: &Path) -> Option<String> {
    let text = std::fs::read_to_string(transcript).ok()?;
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if v["type"] != "assistant" || v["isSidechain"] == true {
            continue;
        }
        let Some(blocks) = v["message"]["content"].as_array() else { continue };
        let parts: Vec<&str> = blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect();
        if !parts.is_empty() {
            return Some(parts.join("\n"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_strips_inherited_claude_vars_and_sets_config_dir() {
        let acc = Account { id: "main".into(), label: "Main".into(), config_dir: Some(std::env::temp_dir().join("tandem-test-cfg").to_string_lossy().into()), extra: Default::default() };
        let inherited = vec![
            ("CLAUDECODE".to_string(), "1".to_string()),
            ("claude_config_dir".to_string(), "x".to_string()),
            ("TRACEPARENT".to_string(), "00-..".to_string()),
            ("PATH".to_string(), "C:\\".to_string()),
        ];
        let plan = acc.env(inherited.into_iter());
        assert_eq!(plan.remove, vec!["CLAUDECODE", "claude_config_dir", "TRACEPARENT"]);
        assert!(plan.set.iter().any(|(k, _)| k == "CLAUDE_CONFIG_DIR"));
    }

    #[test]
    fn settings_keep_fields_that_are_not_embers() {
        let v = serde_json::json!({"appName":"T","projects":[{"name":"X"}],"accounts":[{"id":"main","label":"Main","configDir":null,"planUsd":20.0}]});
        let s = Settings::from_value(v);
        assert_eq!(s.extra["projects"][0]["name"], "X");
        let own = s.own_fields();
        assert_eq!(own["accounts"][0]["planUsd"], 20.0, "an account's unknown fields are its own");
        assert!(own.get("appName").is_none() && own.get("projects").is_none(), "Shell's fields are never written by Ember");
        assert_eq!(own["skipPermissions"], true);
    }

    #[test]
    fn default_account_leaves_config_dir_unset() {
        let acc = Account { id: "sub".into(), label: "Sub".into(), config_dir: None, extra: Default::default() };
        let plan = acc.env(std::iter::empty());
        assert!(!plan.set.iter().any(|(k, _)| k == "CLAUDE_CONFIG_DIR"));
        assert_eq!(acc.config_path(), home().join(".claude"));
    }

    #[test]
    fn transcript_is_found_copied_and_read() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let sid = "11111111-2222-3333-4444-555555555555";
        let proj = a.path().join("projects").join("C--work");
        std::fs::create_dir_all(proj.join(sid)).unwrap();
        std::fs::write(proj.join(sid).join("agent.jsonl"), "{}").unwrap();
        let lines = [
            r#"{"type":"user","message":{"content":"hi"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"first"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash"}]}}"#,
            r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"sub"}]}}"#,
        ];
        std::fs::write(proj.join(format!("{sid}.jsonl")), lines.join("\n")).unwrap();

        let t = find_transcript(a.path(), sid).unwrap();
        assert_eq!(last_assistant_text(&t).as_deref(), Some("first"));
        assert!(copy_transcript(a.path(), b.path(), sid).unwrap());
        assert!(find_transcript(b.path(), sid).is_some());
        assert!(b.path().join("projects").join("C--work").join(sid).join("agent.jsonl").is_file());
        assert!(!copy_transcript(a.path(), b.path(), "nope").unwrap());
    }

    #[test]
    fn settings_defaults() {
        let s = Settings::from_value(serde_json::json!({ "accounts": [] }));
        assert_eq!(s.accounts.len(), 2);
        assert_eq!(s.accounts[0].id, "main");
        assert_eq!(s.other_account("main").unwrap().id, "sub");
        assert_eq!(Settings::from_value(serde_json::Value::Null).default_model.as_deref(), Some("opus"));
    }
}
