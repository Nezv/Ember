//! What a chat can run on: the providers, each one's models and efforts, its accounts and how far
//! it may reach. The window's controls are drawn from this alone, so they always fit the provider.
//!
//! Claude's models come from Claude Code itself (it lists them when a session opens), Codex's from
//! the list its CLI keeps, Gemini's from `agy models`; the last answers are kept in
//! `<data>/catalog.json`, and short built-in lists stand in until there is one.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::accounts::Settings;

/// What a worker runs on when nobody names a model (D32).
pub const WORKER_MODEL: &str = "sonnet";

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Claude,
    Codex,
    Gemini,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Claude, Provider::Codex, Provider::Gemini];

    pub fn parse(s: &str) -> Option<Provider> {
        match s.trim().to_ascii_lowercase().as_str() {
            "claude" => Some(Provider::Claude),
            "codex" | "openai" => Some(Provider::Codex),
            "gemini" | "google" | "agy" => Some(Provider::Gemini),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Gemini => "gemini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Codex => "Codex",
            Provider::Gemini => "Gemini",
        }
    }

    pub fn is_claude(&self) -> bool {
        *self == Provider::Claude
    }

    /// The provider a model's name belongs to, when it says.
    pub fn of_model(model: &str) -> Option<Provider> {
        let m = model.to_ascii_lowercase();
        if m.starts_with("gpt-") || m.starts_with("codex") {
            Some(Provider::Codex)
        } else if m.starts_with("gemini-") {
            Some(Provider::Gemini)
        } else if m.starts_with("claude-") || ["opus", "sonnet", "haiku", "fable"].contains(&m.as_str()) {
            Some(Provider::Claude)
        } else {
            None
        }
    }
}

/// How far a chat may reach on this PC.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Reads and plans, changes nothing.
    Read,
    /// Changes files in its folder.
    Write,
    /// Everything, without asking.
    #[default]
    Full,
}

impl Access {
    pub fn parse(s: &str) -> Option<Access> {
        match s.trim().to_ascii_lowercase().as_str() {
            "read" | "read-only" | "plan" => Some(Access::Read),
            "write" | "workspace-write" => Some(Access::Write),
            "full" | "danger-full-access" => Some(Access::Full),
            _ => None,
        }
    }
}

/// Every effort any provider knows, lowest first.
pub const LADDER: [&str; 8] = ["none", "low", "medium", "high", "xhigh", "max", "ultra", "persistent"];

fn rank(effort: &str) -> usize {
    LADDER.iter().position(|e| *e == effort).unwrap_or(LADDER.len())
}

fn claude_builtin() -> Value {
    let all = ["low", "medium", "high", "xhigh", "max"];
    json!([
        { "id": "opus", "label": "Opus 5.6", "note": "For complex work and everyday tasks", "efforts": all },
        { "id": "sonnet", "label": "Sonnet 5.6", "note": "Most efficient for simpler tasks", "efforts": all },
        { "id": "fable", "label": "Fable 5.2", "note": "For your toughest challenges", "efforts": all },
        { "id": "haiku", "label": "Haiku 5.5", "note": "Fastest for quick answers", "efforts": all },
    ])
}

fn codex_builtin() -> Value {
    let all = ["low", "medium", "high", "xhigh", "max", "ultra"];
    json!([
        { "id": "gpt-6.3-astra", "label": "GPT-6.3-Astra", "efforts": ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"] },
        { "id": "gpt-6.2-sol", "label": "GPT-6.2-Sol", "efforts": all },
        { "id": "gpt-6.1-terra", "label": "GPT-6.1 Terra", "efforts": all },
    ])
}

fn gemini_builtin() -> Value {
    json!([
        { "id": "gemini-4-neon", "label": "Gemini Neon", "efforts": ["low", "medium", "high", "xhigh"] },
        { "id": "gemini-4-carbon", "label": "Gemini Carbon", "efforts": ["low", "medium", "high"] },
        { "id": "gemini-helium", "label": "Gemini Helium", "efforts": ["low", "medium", "high", "xhigh"] },
        { "id": "gemini-4-hydrogen", "label": "Gemini Hydrogen", "efforts": ["low", "medium", "high", "xhigh"] },
    ])
}

/// Claude Code's own list (`initialize`'s `models`) in the window's shape: the recommended default
/// is one of the others again, so it is left out; older versions come after, marked.
pub fn claude_models(listed: &Value) -> Vec<Value> {
    listed
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["value"].as_str().is_some_and(|v| v != "default"))
        .map(|m| {
            let efforts = if m["supportsEffort"] == true { m["supportedEffortLevels"].clone() } else { json!([]) };
            json!({ "id": m["value"], "label": m["displayName"], "note": m["description"], "efforts": efforts, "older": m["overflow"] == true })
        })
        .collect()
}

/// Codex's list (`~/.codex/models_cache.json`), without the ones it hides.
pub fn codex_models(cache: &Value) -> Vec<Value> {
    cache["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["visibility"].as_str().is_none_or(|v| v == "list"))
        .filter_map(|m| {
            let id = m["slug"].as_str()?;
            let mut efforts: Vec<String> =
                m["supported_reasoning_levels"].as_array().into_iter().flatten().filter_map(|e| e["effort"].as_str().or(e.as_str()).map(String::from)).collect();
            efforts.sort_by_key(|e| rank(e));
            Some(json!({ "id": id, "label": m["display_name"].as_str().unwrap_or(id), "note": m["description"], "efforts": efforts }))
        })
        .collect()
}

/// `agy models`: one line per model and effort ("gemini-4-neon-high⇥Gemini Neon (High)"), put
/// together into one model with its efforts.
pub fn gemini_models(text: &str) -> Vec<Value> {
    let mut out: Vec<(String, String, Vec<String>)> = vec![];
    for line in text.lines() {
        let Some((id, label)) = line.trim().split_once('\t') else { continue };
        if !id.starts_with("gemini-") && !id.starts_with("claude-") {
            continue;
        }
        let (base, effort) = match id.rsplit_once('-') {
            Some((b, e)) if LADDER.contains(&e) => (b.to_string(), Some(e.to_string())),
            _ => (id.to_string(), None),
        };
        let label = label.split(" (").next().unwrap_or(label).trim().to_string();
        let at = out.iter().position(|(b, ..)| *b == base).unwrap_or_else(|| {
            out.push((base, label, vec![]));
            out.len() - 1
        });
        out[at].2.extend(effort);
    }
    out.into_iter()
        .map(|(id, label, mut efforts)| {
            efforts.sort_by_key(|e| rank(e));
            json!({ "id": id, "label": label, "efforts": efforts })
        })
        .collect()
}

/// The name `agy --model` takes: the model with its effort, unless it has none.
pub fn gemini_variant(model: Option<&str>, effort: Option<&str>) -> String {
    let m = model.filter(|m| !m.is_empty()).unwrap_or("gemini-4-neon");
    if m.rsplit_once('-').is_some_and(|(_, e)| LADDER.contains(&e)) || m.contains("orchestrator") {
        return m.to_string();
    }
    format!("{m}-{}", effort.filter(|e| !e.is_empty()).unwrap_or("high"))
}

pub struct Catalog {
    file: PathBuf,
    /// The lists as last heard, by provider.
    heard: Mutex<serde_json::Map<String, Value>>,
}

impl Catalog {
    pub fn open(file: PathBuf) -> Catalog {
        let heard = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Catalog { file, heard: Mutex::new(heard) }
    }

    /// Keeps a provider's list; true when it is news.
    pub fn hear(&self, provider: Provider, models: Vec<Value>) -> bool {
        if models.is_empty() {
            return false;
        }
        let mut heard = self.heard.lock().unwrap();
        let v = Value::Array(models);
        if heard.get(provider.id()) == Some(&v) {
            return false;
        }
        heard.insert(provider.id().into(), v);
        let _ = std::fs::write(&self.file, serde_json::to_string_pretty(&*heard).unwrap_or_default());
        true
    }

    fn models(&self, p: Provider) -> Value {
        if p == Provider::Codex {
            let cache = std::fs::read_to_string(crate::accounts::home().join(".codex").join("models_cache.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let list = cache.map(|c| codex_models(&c)).unwrap_or_default();
            if !list.is_empty() {
                return Value::Array(list);
            }
        }
        self.heard.lock().unwrap().get(p.id()).cloned().unwrap_or_else(|| match p {
            Provider::Claude => claude_builtin(),
            Provider::Codex => codex_builtin(),
            Provider::Gemini => gemini_builtin(),
        })
    }

    /// The efforts a model takes, lowest first; empty when it is not listed or takes none.
    pub fn efforts(&self, p: Provider, model: &str) -> Vec<String> {
        let list = self.models(p);
        let found = list.as_array().into_iter().flatten().find(|m| m["id"] == model);
        found.map(|m| m["efforts"].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    /// Everything the window's controls need.
    pub fn view(&self, s: &Settings) -> Value {
        let accounts: Vec<Value> = s.accounts.iter().map(|a| json!({ "id": a.id, "label": a.label })).collect();
        let provider = |p: Provider| {
            let found = p == Provider::Claude || program(p, s).is_some();
            json!({
                "id": p.id(),
                "label": p.label(),
                "models": self.models(p),
                "accounts": if p.is_claude() { Value::Array(accounts.clone()) } else { json!([]) },
                "access": if p.is_claude() { json!(["full", "read"]) } else { json!(["full", "write", "read"]) },
                "found": found,
            })
        };
        json!({ "providers": Provider::ALL.map(provider) })
    }
}

/// The provider's program: the one the settings name, else where it is usually installed.
pub fn program(p: Provider, s: &Settings) -> Option<String> {
    let named = |k: &Option<String>| k.clone().filter(|v| !v.trim().is_empty());
    match p {
        Provider::Claude => Some(s.claude_path.clone()),
        Provider::Codex => named(&s.codex_path).or_else(|| find_codex(s)).or_else(|| on_path("codex.exe")),
        Provider::Gemini => named(&s.agy_path).or_else(|| {
            let usual = dirs::data_local_dir()?.join("agy").join("bin").join("agy.exe");
            usual.is_file().then(|| usual.to_string_lossy().into_owned())
        }).or_else(|| on_path("agy.exe")),
    }
}

fn on_path(exe: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(exe)).find(|f| f.is_file()).map(|f| f.to_string_lossy().into_owned())
}

/// The Codex CLI kept among Workstation's tools (`Workstation\tools\codex`), in a known project or beside it.
fn find_codex(s: &Settings) -> Option<String> {
    let projects = s.extra.get("projects").and_then(Value::as_array).into_iter().flatten().filter_map(|p| p["path"].as_str().map(PathBuf::from));
    let folders = projects.chain(s.project_dir.iter().map(PathBuf::from)).flat_map(|p| {
        let beside = p.parent().map(|d| d.join("Workstation"));
        std::iter::once(p).chain(beside)
    });
    for f in folders {
        let vendor = f.join("tools/codex/node_modules/@openai/codex-win32-x64/vendor");
        let Ok(kinds) = std::fs::read_dir(&vendor) else { continue };
        if let Some(exe) = kinds.flatten().map(|k| k.path().join("bin").join("codex.exe")).find(|e| e.is_file()) {
            return Some(exe.to_string_lossy().into_owned());
        }
    }
    None
}

/// Runs a short command without a window and gives what it printed; None when it fails or takes
/// longer than `secs`.
pub fn output(program: &str, args: &[&str], cwd: Option<&Path>, secs: u64) -> Option<String> {
    use std::io::Read;
    let mut cmd = quiet(program);
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    let mut child = cmd.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = vec![];
        let _ = stdout.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return if s.success() { reader.join().ok() } else { None },
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(60)),
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
}

/// A command that opens no console window.
pub fn quiet(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_codes_own_list_becomes_the_menu() {
        let listed = json!([
            { "value": "default", "displayName": "Default (recommended)" },
            { "value": "fable", "displayName": "Fable 5.2", "description": "For your toughest challenges", "supportsEffort": true, "supportedEffortLevels": ["low", "max"] },
            { "value": "claude-opus-5-5", "displayName": "Opus 5.5", "overflow": true, "supportsEffort": false },
        ]);
        let m = claude_models(&listed);
        assert_eq!(m.len(), 2, "the default is one of the others again");
        assert_eq!((m[0]["id"].as_str(), m[0]["efforts"][1].as_str(), m[0]["older"].as_bool()), (Some("fable"), Some("max"), Some(false)));
        assert_eq!((m[1]["efforts"].as_array().map(Vec::len), m[1]["older"].as_bool()), (Some(0), Some(true)));
    }

    #[test]
    fn codex_and_gemini_lists_are_read() {
        let c = codex_models(&json!({ "models": [
            { "slug": "gpt-6.3-astra", "display_name": "GPT-6.3-Astra", "visibility": "list", "supported_reasoning_levels": [{ "effort": "ultra" }, { "effort": "low" }] },
            { "slug": "gpt-reserve", "visibility": "hide" },
        ] }));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0]["efforts"], json!(["low", "ultra"]), "in the ladder's order");
        let g = gemini_models("gemini-4-neon-high\tGemini Neon (High)\ngemini-4-neon-low\tGemini Neon (Low)\ngemini-pro-orchestrator\tOrchestrator (Carbon)\nnoise\n");
        assert_eq!(g.len(), 2);
        assert_eq!((g[0]["id"].as_str(), g[0]["label"].as_str()), (Some("gemini-4-neon"), Some("Gemini Neon")));
        assert_eq!(g[0]["efforts"], json!(["low", "high"]));
        assert_eq!(gemini_variant(Some("gemini-4-neon"), Some("low")), "gemini-4-neon-low");
        assert_eq!(gemini_variant(Some("gemini-4-neon-high"), Some("low")), "gemini-4-neon-high");
        assert_eq!(gemini_variant(None, None), "gemini-4-neon-high");
    }

    #[test]
    fn what_was_heard_is_kept_and_only_claude_has_accounts() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("catalog.json");
        let c = Catalog::open(f.clone());
        let list = vec![json!({ "id": "opus", "label": "Opus 9", "efforts": ["high"] })];
        assert!(c.hear(Provider::Claude, list.clone()));
        assert!(!c.hear(Provider::Claude, list), "the same again is no news");
        assert!(!c.hear(Provider::Claude, vec![]), "an empty answer never empties the menu");
        let again = Catalog::open(f);
        let v = again.view(&Settings::default());
        assert_eq!(v["providers"][0]["models"][0]["label"], "Opus 9");
        assert_eq!(v["providers"][0]["accounts"].as_array().map(Vec::len), Some(2));
        assert_eq!(v["providers"][1]["accounts"], json!([]));
        assert_eq!(again.efforts(Provider::Claude, "opus"), ["high"]);
        assert!(again.efforts(Provider::Claude, "nope").is_empty());
    }

    #[test]
    fn a_models_name_says_its_provider() {
        assert_eq!(Provider::of_model("gpt-6.2-sol"), Some(Provider::Codex));
        assert_eq!(Provider::of_model("gemini-helium"), Some(Provider::Gemini));
        assert_eq!(Provider::of_model("opus"), Some(Provider::Claude));
        assert_eq!(Provider::of_model("something"), None);
        assert_eq!(Access::parse("workspace-write"), Some(Access::Write));
    }
}
