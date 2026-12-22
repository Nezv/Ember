//! The project map's data: a project's PROGRESS.md as the workstation's one parser reads it
//! (`ws progress --json --now`), with the plan's Now line and the project's name. Kept per file
//! and read again only when the file's modification time changes, so opening the map again is
//! a lookup. A parser failure is not an error here: it comes back as `error`, for the map to show.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanMap {
    /// The project's name (project.toml's `name`, else its folder's).
    pub name: String,
    /// The project's folder (the one holding project.toml, else the folder asked about).
    pub root: String,
    /// The plan file read.
    pub file: String,
    /// The plan's `**Now:**` line, without the label.
    pub now: String,
    /// `ws progress --json --now`: phases, areas, items. `null` when it couldn't be read.
    pub phases: Value,
    /// Why the plan couldn't be read (the parser's own message), if it couldn't.
    pub error: Option<String>,
    /// A plain folder: no project.toml and no plan file. Not a project, so nothing is missing.
    pub plain: bool,
    /// The file's modification time (ms); the view redraws only when it changes.
    pub stamp: u64,
}

#[derive(Default)]
pub struct MapCache {
    kept: Mutex<HashMap<PathBuf, (SystemTime, Arc<PlanMap>)>>,
}

/// The folder holding `map.json` or `project.toml` at or above `folder` (a worktree's own, first),
/// else the folder holding `PROGRESS.md` or `FIXES.md` at or above `folder`, else `folder`.
pub fn project_root(folder: &Path) -> PathBuf {
    folder
        .ancestors()
        .find(|d| d.join("map.json").is_file() || d.join("project.toml").is_file())
        .or_else(|| folder.ancestors().find(|d| d.join("PROGRESS.md").is_file() || d.join("FIXES.md").is_file()))
        .unwrap_or(folder)
        .to_path_buf()
}

/// A `key = "value"` of project.toml, in its `[section]` ("" = the top). Enough for the two keys
/// read here; no TOML crate for it.
pub(crate) fn toml_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            current = l.trim_matches(|c| c == '[' || c == ']').trim().to_string();
            continue;
        }
        if current != section {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        if k.trim() != key {
            continue;
        }
        let v = v.trim();
        let q = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        return v[1..].split(q).next().map(str::to_string);
    }
    None
}

fn now_line(text: &str) -> String {
    text.lines().find_map(|l| l.trim().strip_prefix("**Now:**").map(|r| r.trim().to_string())).unwrap_or_default()
}

fn mtime_ms(t: SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl MapCache {
    /// The map of the project `folder` is in; the parser runs only when the plan file changed.
    pub fn get(&self, folder: &Path, run: impl Fn(&Path) -> Result<String, String>) -> Arc<PlanMap> {
        let root = project_root(folder);
        let toml = std::fs::read_to_string(root.join("project.toml")).unwrap_or_default();
        let (cfg, cfg_error) = match crate::plan::load_config(&root) {
            Ok(c) => (c, None),
            Err(e) => (Default::default(), Some(e)),
        };
        let name = cfg
            .name
            .clone()
            .or_else(|| toml_value(&toml, "", "name"))
            .unwrap_or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let file = crate::plan::map_plan_file(&root, &cfg);
        let base = PlanMap { name, root: root.to_string_lossy().into_owned(), file: file.to_string_lossy().into_owned(), phases: Value::Null, ..Default::default() };
        let Ok(modified) = std::fs::metadata(&file).and_then(|m| m.modified()) else {
            if !root.join("project.toml").is_file() && !root.join("map.json").is_file() {
                return Arc::new(PlanMap { plain: true, ..base });
            }
            return Arc::new(PlanMap { error: Some(format!("This project has no plan yet: {} is missing.", file.display())), ..base });
        };
        // The plan, its map.json or the status file changing is a new read.
        let newer = |f: PathBuf| std::fs::metadata(f).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let modified = modified.max(newer(root.join("map.json"))).max(newer(crate::plan::status_file(&root, &cfg)));
        if let Some((t, map)) = self.kept.lock().unwrap().get(&file) {
            if *t == modified {
                return map.clone();
            }
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut map = PlanMap { now: now_line(&text), stamp: mtime_ms(modified), ..base };
        match run(&root).and_then(|json| serde_json::from_str::<Value>(&json).map_err(|e| format!("ws progress --json gave no plan: {e}"))) {
            Ok(mut v) if v.is_array() => {
                crate::plan::apply_config(&mut v, &cfg);
                map.phases = v;
                map.error = cfg_error;
            }
            Ok(_) => map.error = Some("ws progress --json gave no list of phases".into()),
            Err(e) => map.error = Some(e),
        }
        let map = Arc::new(map);
        self.kept.lock().unwrap().insert(file, (modified, map.clone()));
        map
    }
}

/// The native Rust parser for `PROGRESS.md` (replaces the removed `Workstation/ws.py`).
pub fn native_runner() -> impl Fn(&Path) -> Result<String, String> + Send + Sync {
    move |dir: &Path| crate::plan::parse_folder_json(dir)
}

/// Legacy external parser: `python ws.py progress --json --now` in the project's folder.
pub fn ws_runner(script: PathBuf) -> impl Fn(&Path) -> Result<String, String> + Send + Sync {
    move |dir: &Path| {
        if !script.is_file() {
            return Err(format!("The plan can't be read: {} is missing.", script.display()));
        }
        let mut cmd = std::process::Command::new("python");
        cmd.arg(&script).args(["progress", "--json", "--now"]).current_dir(dir).env("PYTHONIOENCODING", "utf-8");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        let out = cmd.output().map_err(|e| format!("The plan can't be read: python didn't run ({e})."))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            return Ok(text);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let why = if text.trim().is_empty() { err.trim().to_string() } else { text.trim().to_string() };
        Err(format!("ws progress found a problem in the plan:\n{why}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn project(dir: &Path, plan: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("project.toml"), "name = \"Make Alive\"\n\n[files]\nprogress = \"PLAN.md\"\n").unwrap();
        std::fs::write(dir.join("PLAN.md"), plan).unwrap();
    }

    #[test]
    fn map_reads_the_plan_once_until_the_file_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir, "# P\n\n**Now:** S007 the lots\n");
        let runs = AtomicUsize::new(0);
        let run = |_: &Path| {
            runs.fetch_add(1, Ordering::SeqCst);
            Ok::<_, String>("[{\"num\":\"1\",\"areas\":[]}]".to_string())
        };
        let a = MapCache::default();
        let m = a.get(&dir, &run);
        assert_eq!((m.name.as_str(), m.now.as_str(), m.error.as_deref()), ("Make Alive", "S007 the lots", None));
        assert!(m.file.ends_with("PLAN.md"));
        assert_eq!(m.phases[0]["num"], "1");
        // A worktree or a subfolder reads its project's plan, from the same cache.
        std::fs::create_dir_all(dir.join("game")).unwrap();
        assert!(Arc::ptr_eq(&m, &a.get(&dir.join("game"), &run)));
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // The file changes: read again.
        let f = std::fs::File::options().write(true).open(dir.join("PLAN.md")).unwrap();
        f.set_modified(SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        drop(f);
        a.get(&dir, &run);
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        // An agent delivering writes the status file: that is a new read too.
        std::fs::write(dir.join("map.json"), "{}").unwrap();
        let f = std::fs::File::options().write(true).open(dir.join("map.json")).unwrap();
        f.set_modified(SystemTime::now() + std::time::Duration::from_secs(30)).unwrap();
        drop(f);
        a.get(&dir, &run);
        assert_eq!(runs.load(Ordering::SeqCst), 3);
        std::fs::write(dir.join("map_status.json"), r#"{"P001":["done",""]}"#).unwrap();
        let f = std::fs::File::options().write(true).open(dir.join("map_status.json")).unwrap();
        f.set_modified(SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        drop(f);
        a.get(&dir, &run);
        assert_eq!(runs.load(Ordering::SeqCst), 4);
        a.get(&dir, &run);
        assert_eq!(runs.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn map_shows_the_parsers_message_and_a_missing_plan() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir, "# P\n");
        let m = MapCache::default().get(&dir, &|_: &Path| Err("item 1.1.1 has no id".to_string()));
        assert_eq!(m.error.as_deref(), Some("item 1.1.1 has no id"));
        assert!(m.phases.is_null());
        let m = MapCache::default().get(&dir, &|_: &Path| Ok("not json".to_string()));
        assert!(m.error.as_deref().unwrap().contains("gave no plan"));
        let empty = tmp.path().join("nothing");
        std::fs::create_dir_all(&empty).unwrap();
        let m = MapCache::default().get(&empty, &|_: &Path| unreachable!());
        // No project.toml and no plan: a plain folder, nothing wrong with it.
        assert_eq!((m.plain, m.error.as_deref(), m.name.as_str()), (true, None, "nothing"));
        // A project whose plan file is missing is still told so.
        std::fs::remove_file(dir.join("PLAN.md")).unwrap();
        let m = MapCache::default().get(&dir, &|_: &Path| unreachable!());
        assert!(!m.plain && m.error.as_deref().unwrap().contains("no plan yet"));
    }

    /// The native parser on this PC's Make Alive (not run by default).
    #[test]
    #[ignore]
    fn real_plan_map() {
        let home = crate::accounts::home().join("Desktop").join("GitHub");
        let run = native_runner();
        let cache = MapCache::default();
        let t = std::time::Instant::now();
        let m = cache.get(&home.join("Make Alive"), &run);
        let first = t.elapsed();
        let t = std::time::Instant::now();
        cache.get(&home.join("Make Alive"), &run);
        println!("first read {first:?}, cached {:?}, error {:?}", t.elapsed(), m.error);
        if let Some(out) = std::env::var_os("PLAN_MAP_OUT") {
            std::fs::write(out, serde_json::to_string(&*m).unwrap()).unwrap();
        }
    }
}
