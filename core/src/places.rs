//! What a project is (D45): every folder directly in the folder the projects are kept in, and anything deeper
//! belongs to it. A folder that went into another one (D43: a repository, or a folder of repositories, taken in
//! by a folder beside it) is that project from then on, for the switcher and for the threads that ran in it.
//! One that is simply gone is not offered; the saved list is left as it is, so it is back when the folder is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::inherit::{norm, under};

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

/// Where the projects are kept: the folder that holds the most of the saved ones, two at least.
pub fn home(saved: &[String]) -> Option<PathBuf> {
    let mut held: HashMap<String, (usize, PathBuf)> = HashMap::new();
    for p in saved {
        let Some(parent) = Path::new(p).parent().filter(|d| d.file_name().is_some()) else { continue };
        held.entry(norm(&parent.to_string_lossy())).or_insert((0, parent.to_path_buf())).0 += 1;
    }
    held.into_iter().filter(|(_, (n, _))| *n > 1).max_by(|a, b| (a.1.0, &b.0).cmp(&(b.1.0, &a.0))).map(|(_, (_, p))| p)
}

/// The folder directly in `home` that `dir` is, or is in; None outside of it.
fn top(home: Option<&Path>, dir: &str) -> Option<String> {
    let home = home?;
    let dir = dir.replace('/', "\\");
    let base = home.to_string_lossy().replace('/', "\\");
    let base = base.trim_end_matches('\\');
    if !under(&dir, base) {
        return None;
    }
    // Of the same length, whatever the case it is written in.
    let first = dir.get(base.len()..)?.split('\\').find(|x| !x.is_empty())?;
    Some(format!("{base}\\{first}"))
}

/// The repositories inside the folders of `parent`, and the folders that hold some, at most three deep, by name:
/// the folder each is in.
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
                    let mut add = |n: &std::ffi::OsStr| {
                        let l = out.entry(n.to_string_lossy().to_lowercase()).or_default();
                        if !l.contains(&top) {
                            l.push(top.clone());
                        }
                    };
                    add(n);
                    if let Some(holds) = d.parent().filter(|p| *p != top).and_then(Path::file_name) {
                        add(holds);
                    }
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

    /// The project a folder is, or is in, as things are now.
    pub fn project(&self, home: Option<&Path>, dir: &str) -> String {
        let it = top(home, dir).unwrap_or_else(|| dir.to_string());
        self.moved(&it).unwrap_or(it)
    }

    /// The switcher's projects, the saved ones first, and where the ones that moved are:
    /// `{list: [{name, path}], moved: {old: new}}`.
    pub fn view(&self, saved: &[Value]) -> Value {
        let paths: Vec<String> = saved.iter().filter_map(|p| p["path"].as_str().map(String::from)).collect();
        let home = home(&paths);
        let mut list: Vec<Value> = vec![];
        let mut moved = serde_json::Map::new();
        let named = |path: &str| json!({ "name": Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()), "path": path });
        let mut add = |p: Value| {
            let key = norm(p["path"].as_str().unwrap_or_default());
            if !list.iter().any(|x| norm(x["path"].as_str().unwrap_or_default()) == key) {
                list.push(p);
            }
        };
        for p in saved {
            let Some(path) = p["path"].as_str() else { continue };
            let now = self.project(home.as_deref(), path);
            if norm(&now) != norm(path) {
                moved.insert(norm(path), json!(now));
                add(named(&now));
            } else if Path::new(path).is_dir() {
                add(p.clone());
            }
        }
        if let Some(home) = &home {
            let mut here = folders(home);
            here.sort_by_key(|p| p.to_string_lossy().to_lowercase());
            for p in here {
                add(named(&self.project(Some(home), &p.to_string_lossy())));
            }
            // A device may still look at one that was never saved.
            let names: Vec<String> = self.seen.lock().unwrap().entry(home.clone()).or_insert_with(|| inside(home)).keys().cloned().collect();
            for n in names {
                let old = home.join(n).to_string_lossy().into_owned();
                if let Some(to) = self.moved(&old) {
                    moved.insert(norm(&old), json!(to));
                }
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

    #[test]
    fn every_folder_beside_the_projects_is_one_and_what_is_deeper_belongs_to_it() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n).to_string_lossy().into_owned();
        for n in ["Work/Desktop/Shell/.git", "Work/Android/Mini/.git", "Finance/books", "Game/src", "Anki", ".hidden"] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
        }
        let saved: Vec<Value> = ["Game", "Work/Desktop/Shell"].iter().map(|n| json!({ "name": n, "path": at(n).replace('/', "\\") })).chain([json!({ "name": "Gone", "path": at("Gone") })]).collect();
        let paths: Vec<String> = saved.iter().map(|p| p["path"].as_str().unwrap().into()).collect();
        let home = home(&paths);
        assert_eq!(home.as_deref(), Some(d.path()));
        let p = Places::default();
        let of = |n: &str| p.project(home.as_deref(), &at(n));
        assert_eq!((of("Finance/books/2026"), of("Finance")), (at("Finance"), at("Finance")));
        assert_eq!((of("Work/Desktop/Shell/src"), of("Android/launcher")), (at("Work"), at("Work")), "a folder of repositories moved too");
        assert_eq!(p.project(home.as_deref(), &at("finance/x").to_uppercase()).to_lowercase(), at("Finance").to_lowercase());
        assert_eq!(p.project(home.as_deref(), r"Q:\else\where"), r"Q:\else\where");
        let v = p.view(&saved);
        let names: Vec<_> = v["list"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Game", "Work", "Anki", "Finance"], "the saved ones first; none twice, none hidden, none that is gone");
        assert_eq!((&v["moved"][norm(&at("Work\\Desktop\\Shell"))], &v["moved"][norm(&at("Mini"))]), (&json!(at("Work")), &json!(at("Work"))));
        assert_eq!(super::home(&[at("Game")]), None, "one project says nothing about its folder");
    }
}
