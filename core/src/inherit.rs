//! Manual inheritance: threads that ran in a folder that no longer is a project (Tandem's, before
//! it was split into Shell and Ember) belong to the project they were assigned to by hand. The list
//! is data, written once (`core/data/inheritance.json`), never guessed again. A thread matches
//! only by its id *and* a folder under the old one, so a later thread that reuses an id elsewhere is
//! never moved. New threads never need it: they run in their project's folder.
//! An entry with `refile` also files a thread that already has an item (a plan item that turned out
//! to be a fix): applied once, and only to the conversation it names (`sessionId`).

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inheritance {
    #[serde(default)]
    pub threads: Vec<Inherited>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inherited {
    pub id: u32,
    /// The folder it ran in (or one above it: a worktree under it counts).
    pub old_folder: String,
    /// The project folder it belongs to now.
    pub project: String,
    /// The item of that project it worked under, when its title names none.
    #[serde(default)]
    pub item: Option<String>,
    /// The short name written for it by hand, used when its saved thread is first sorted.
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    /// Give the thread this item and title even though it is already filed.
    #[serde(default)]
    pub refile: bool,
}

pub(crate) fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

pub(crate) fn under(path: &str, dir: &str) -> bool {
    let (p, d) = (norm(path), norm(dir));
    !d.is_empty() && (p == d || p.starts_with(&format!("{d}/")))
}

impl Inheritance {
    pub fn parse(json: &str) -> anyhow::Result<Inheritance> {
        Ok(serde_json::from_str(json)?)
    }

    /// The project a thread belongs to, when it was assigned one.
    pub fn project_of(&self, id: u32, cwd: &str) -> Option<String> {
        self.entry(id, cwd).map(|t| t.project.clone())
    }

    /// The item it was given, when it was given one.
    pub fn item_of(&self, id: u32, cwd: &str) -> Option<String> {
        self.entry(id, cwd).and_then(|t| t.item.clone())
    }

    /// The name it was given, when it was given one.
    pub fn title_of(&self, id: u32, cwd: &str) -> Option<String> {
        self.entry(id, cwd).and_then(|t| t.title.clone())
    }

    /// The item and name a thread is to be filed under again: the entry must say `refile`, give
    /// both, and name this conversation.
    pub fn refile_of(&self, id: u32, cwd: &str, session: &str) -> Option<(String, String)> {
        let t = self.entry(id, cwd).filter(|t| t.refile && t.session_id.as_deref() == Some(session))?;
        Some((t.item.clone()?, t.title.clone()?))
    }

    fn entry(&self, id: u32, cwd: &str) -> Option<&Inherited> {
        self.threads.iter().find(|t| t.id == id && under(cwd, &t.old_folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{ "threads": [
        { "id": 21, "oldFolder": "C:\\GitHub\\Tandem", "project": "C:\\GitHub\\Ember", "title": "Usage panel" },
        { "id": 23, "oldFolder": "C:\\GitHub\\Tandem", "project": "C:\\GitHub\\Shell" } ] }"#;

    #[test]
    fn inherit_assigns_by_id_and_old_folder() {
        let i = Inheritance::parse(LIST).unwrap();
        assert_eq!(i.project_of(21, r"C:\GitHub\Tandem").as_deref(), Some(r"C:\GitHub\Ember"));
        // Slashes, case and a worktree under the old folder don't matter.
        assert_eq!(i.project_of(23, "c:/github/tandem/.worktrees/bench-modules").as_deref(), Some(r"C:\GitHub\Shell"));
        // Not listed, or the id reused by a thread that ran elsewhere: its own folder.
        assert_eq!(i.project_of(22, r"C:\GitHub\Tandem"), None);
        assert_eq!(i.project_of(21, r"C:\GitHub\Make Alive"), None);
        assert_eq!(i.project_of(21, r"C:\GitHub\Tandem2"), None);
        assert_eq!(Inheritance::default().project_of(21, r"C:\GitHub\Tandem"), None);
    }

    #[test]
    fn inherit_threads_show_their_project_in_the_list() {
        let (core, _sp, dir) = crate::threads::testing::core();
        let old = dir.path().join("Tandem");
        std::fs::create_dir_all(&old).unwrap();
        let a = core.spawn(crate::threads::SpawnReq { account: "main".into(), cwd: Some(old.to_string_lossy().into()), ..Default::default() }).unwrap();
        let b = core.spawn(crate::threads::SpawnReq { account: "main".into(), ..Default::default() }).unwrap();
        let json = serde_json::json!({ "threads": [
            { "id": a, "oldFolder": old.to_string_lossy(), "project": "C:\\GitHub\\Ember" },
            { "id": b, "oldFolder": old.to_string_lossy(), "project": "C:\\GitHub\\Shell" } ] });
        core.set_inheritance(Inheritance::parse(&json.to_string()).unwrap());
        assert_eq!(core.get(a).unwrap().project.as_deref(), Some("C:\\GitHub\\Ember"));
        assert_eq!(core.get(b).unwrap().project.as_deref(), Some(dir.path().to_string_lossy().as_ref()), "ran in the project folder, not the old one");
        let list = serde_json::to_value(core.list()).unwrap();
        assert_eq!(list[0]["project"], "C:\\GitHub\\Ember");
        assert_ne!(list[1]["project"], "C:\\GitHub\\Shell");
    }

    const INHERITANCE: &str = include_str!("../data/inheritance.json");

    #[test]
    fn inheritance_is_tandems_threads_and_make_alives_names() {
        let v: serde_json::Value = serde_json::from_str(INHERITANCE).unwrap();
        let threads = v["threads"].as_array().unwrap();
        assert!(!threads.is_empty());
        for t in threads {
            let old = t["oldFolder"].as_str().unwrap().to_lowercase().replace('/', "\\");
            let project = t["project"].as_str().unwrap();
            if old.ends_with(r"\github\make alive") {
                // Listed to be named; Make Alive's stay Make Alive's, except Shell's and Ember's own work run there (#10, #16).
                assert!(t["title"].is_string(), "{t}");
                let id = t["id"].as_u64().unwrap();
                let home = match id {
                    10 => r"\GitHub\Ember",
                    16 => r"\GitHub\Shell",
                    _ => r"\GitHub\Make Alive",
                };
                assert!(project.ends_with(home), "{t}");
            } else {
                assert!(old.ends_with(r"\github\tandem"), "{t}");
                assert!(project.ends_with(r"\GitHub\Shell") || project.ends_with(r"\GitHub\Ember"), "{t}");
            }
            assert!(t["why"].as_str().is_some_and(|w| !w.is_empty()), "{t}");
        }
        for id in [34, 36] {
            assert!(threads.iter().any(|t| t["id"] == id), "#{id} is listed");
        }
        let list = Inheritance::parse(INHERITANCE).unwrap();
        for t in threads {
            let id = t["id"].as_u64().unwrap() as u32;
            let item = list.item_of(id, t["oldFolder"].as_str().unwrap());
            let given = match id {
                11 => Some("S009"),
                22 | 23 => Some("S001"),
                34 => Some("F001"),
                36 => Some("F002"),
                _ => None,
            };
            assert_eq!(item.as_deref(), given, "{t}");
            let name = list.title_of(id, t["oldFolder"].as_str().unwrap());
            // Make Alive's fixes (Ember S006): these two were already filed under a step, so the list files them again.
            let again = list.refile_of(id, t["oldFolder"].as_str().unwrap(), t["sessionId"].as_str().unwrap_or_default());
            let fix = match id {
                34 => Some(("F001".to_string(), "Ragdolls rest".to_string())),
                36 => Some(("F002".to_string(), "City textured".to_string())),
                _ => None,
            };
            assert_eq!(again, fix, "{t}");
            if let Some(name) = name {
                // A listed name keeps the title rule: short, without an item id.
                assert!(name.split_whitespace().count() <= 4 && name.chars().count() <= 40, "{t}");
                assert_eq!(crate::items::find_item(&name), None, "{t}");
            }
        }
    }
}
