//! Where the projects are now (D43): a folder that went into another project's (a repository taken in by a
//! folder beside it) is that project from then on, for the switcher and for the threads that ran in it. One
//! that is simply gone is not offered; the saved list is left as it is, so it is back when the folder is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::inherit::norm;

#[derive(Default)]
pub struct Places {
    /// The repositories found inside the folders of a folder, once: it means going through all of them.
    seen: Mutex<HashMap<PathBuf, HashMap<String, Vec<PathBuf>>>>,
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let hidden = |p: &Path| p.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.') || n == "node_modules" || n == "target");
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !hidden(p)).collect()
}

fn empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut l| l.next().is_none())
}

/// The repositories inside the folders of `parent`, at most three deep, by name: the folder each is in.
fn inside(parent: &Path) -> HashMap<String, Vec<PathBuf>> {
    let mut out: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for top in folders(parent) {
        let mut level = vec![top.clone()];
        for _ in 0..3 {
            level = level.iter().flat_map(|d| folders(d)).collect();
            // A repository is not looked into: what it holds is its own.
            level.retain(|d| {
                let repo = d.join(".git").exists();
                if let (true, Some(n)) = (repo, d.file_name()) {
                    out.entry(n.to_string_lossy().to_lowercase()).or_default().push(top.clone());
                }
                !repo
            });
        }
    }
    out
}

impl Places {
    /// The project `dir` went into; None when it is where it was, or nowhere.
    pub fn moved(&self, dir: &str) -> Option<String> {
        let path = Path::new(dir);
        if path.is_dir() && !empty(path) {
            return None;
        }
        let (name, parent) = (path.file_name()?.to_string_lossy().to_lowercase(), path.parent()?);
        let mut seen = self.seen.lock().unwrap();
        let repos = seen.entry(parent.to_path_buf()).or_insert_with(|| inside(parent));
        repos.get(&name)?.iter().find(|p| *p != path && p.is_dir()).map(|p| p.to_string_lossy().into_owned())
    }

    /// The switcher's projects, and where the ones that moved are: `{list: [{name, path}], moved: {old: new}}`.
    pub fn view(&self, saved: &[Value]) -> Value {
        let mut list: Vec<Value> = vec![];
        let mut moved = serde_json::Map::new();
        for p in saved {
            let Some(path) = p["path"].as_str() else { continue };
            let now = match self.moved(path) {
                Some(to) => {
                    moved.insert(norm(path), json!(to));
                    let name = Path::new(&to).file_name().map(|n| n.to_string_lossy().into_owned());
                    json!({ "name": name, "path": to })
                }
                None if Path::new(path).is_dir() => p.clone(),
                None => continue,
            };
            if !list.iter().any(|x| norm(x["path"].as_str().unwrap_or_default()) == norm(now["path"].as_str().unwrap_or_default())) {
                list.push(now);
            }
        }
        json!({ "list": list, "moved": moved })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_taken_in_by_another_project_is_that_project_and_a_lost_one_is_not_offered() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n).to_string_lossy().into_owned();
        for n in ["Work/Desktop/Shell/.git", "Work/Desktop/Modules/Ember/.git", "Shell", "New", "Game/assets/Lost", "Game/src"] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
        }
        let p = Places::default();
        assert_eq!(p.moved(&at("Ember")).as_deref(), Some(at("Work").as_str()), "gone from its place, three deep");
        assert_eq!(p.moved(&at("Shell")).as_deref(), Some(at("Work").as_str()), "only an empty folder is left");
        assert_eq!((p.moved(&at("New")), p.moved(&at("Lost")), p.moved(&at("Game"))), (None, None, None), "a plain folder of that name is no repository");
        let saved: Vec<Value> = ["Game", "Ember", "Lost", "Shell", "New"].iter().map(|n| json!({ "name": n, "path": at(n) })).collect();
        let v = p.view(&saved);
        let names: Vec<_> = v["list"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Game", "Work", "New"]);
        assert_eq!(v["moved"][norm(&at("Shell"))], at("Work"));
    }
}
