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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The app's name in the window title and the top bar.
    pub app_name: String,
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
    /// Each module's own settings, by module id (Settings shows one section per module).
    #[serde(default)]
    pub modules: serde_json::Map<String, serde_json::Value>,
    /// Fields this version doesn't use, kept as they were.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        let home = home();
        let local_claude = home.join(".local").join("bin").join("claude.exe");
        Settings {
            app_name: APP_NAME.into(),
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
            default_model: Some("sonnet".into()),
            default_effort: Some("medium".into()),
            modules: Default::default(),
            extra: Default::default(),
        }
    }
}

/// The app's name: `productName` in `tauri.conf.json`, the one place it is written (see `build.rs`).
pub const APP_NAME: &str = env!("APP_NAME");
/// Names the app has had. Settings saved under one of them take the current one.
const OLD_APP_NAMES: [&str; 2] = ["Tandem", "Duet"];

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(|mut s| {
                if s.accounts.is_empty() {
                    s.accounts = Settings::default().accounts;
                }
                if s.app_name.is_empty() || OLD_APP_NAMES.contains(&s.app_name.as_str()) {
                    s.app_name = APP_NAME.into();
                }
                s
            })
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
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
                up.starts_with("CLAUDE") || up == "TRACEPARENT" || up == "TRACESTATE"
            })
            .collect();
        let mut set = vec![
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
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
    fn settings_keep_fields_this_version_does_not_know() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, r#"{"appName":"T","projects":[{"name":"X"}],"accounts":[{"id":"main","label":"Main","configDir":null,"planUsd":20.0}]}"#).unwrap();
        Settings::load(&p).save(&p).unwrap();
        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(back["projects"][0]["name"], "X");
        assert_eq!(back["accounts"][0]["planUsd"], 20.0);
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
    fn settings_round_trip_and_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        let mut s = Settings::load(&p);
        assert_eq!(s.accounts.len(), 2);
        assert_eq!(s.accounts[0].id, "main");
        s.app_name = "Other".into();
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p).app_name, "Other");
        assert_eq!(s.other_account("main").unwrap().id, "sub");
    }

    #[test]
    fn old_app_name_becomes_the_new_one() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        assert_eq!(Settings::load(&p).app_name, APP_NAME);
        std::fs::write(&p, r#"{"appName":"Tandem"}"#).unwrap();
        assert_eq!(Settings::load(&p).app_name, APP_NAME);
        // Every name the app has had or may take, so a switch carries over.
        for old in OLD_APP_NAMES {
            std::fs::write(&p, format!(r#"{{"appName":"{old}"}}"#)).unwrap();
            assert_eq!(Settings::load(&p).app_name, APP_NAME);
        }
        std::fs::write(&p, r#"{"appName":"Mine"}"#).unwrap();
        assert_eq!(Settings::load(&p).app_name, "Mine");
    }
}
