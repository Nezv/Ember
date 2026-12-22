//! The folders of this PC, for picking a project from any device (a phone has no file dialog
//! that shows them).

use std::path::Path;

use serde_json::{Value, json};

/// The folders in `path` ("" = the drives and the home folder), each with whether it looks like a
/// project (a repository, or a folder agents have instructions for).
pub fn list(path: &str) -> anyhow::Result<Value> {
    let project = |p: &Path| [".git", "AGENTS.md", "CLAUDE.md", "PROGRESS.md"].iter().any(|n| p.join(n).exists());
    if path.trim().is_empty() {
        let home = crate::accounts::home();
        let mut out = vec![json!({ "name": "Home", "path": home.to_string_lossy(), "project": false })];
        for d in 'A'..='Z' {
            let root = format!("{d}:\\");
            if Path::new(&root).is_dir() {
                out.push(json!({ "name": format!("{d}:"), "path": root, "project": false }));
            }
        }
        return Ok(json!({ "path": "", "up": null, "folders": out }));
    }
    let dir = Path::new(path);
    let mut out: Vec<(bool, String, Value)> = std::fs::read_dir(dir)
        .map_err(|e| anyhow::anyhow!("can't open {path}: {e}"))?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('$') {
                return None;
            }
            let p = project(&e.path());
            Some((!p, name.to_lowercase(), json!({ "name": name, "path": e.path().to_string_lossy(), "project": p })))
        })
        .collect();
    out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let up = dir.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(json!({ "path": path, "up": up, "folders": out.into_iter().map(|(.., v)| v).collect::<Vec<_>>() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_come_first_and_hidden_folders_do_not() {
        let d = tempfile::tempdir().unwrap();
        for f in ["apple", "zebra/.git", ".hidden"] {
            std::fs::create_dir_all(d.path().join(f)).unwrap();
        }
        std::fs::write(d.path().join("file.txt"), "x").unwrap();
        let v = list(&d.path().to_string_lossy()).unwrap();
        let names: Vec<&str> = v["folders"].as_array().unwrap().iter().filter_map(|f| f["name"].as_str()).collect();
        assert_eq!(names, ["zebra", "apple"]);
        assert_eq!(v["folders"][0]["project"], true);
        assert!(!v["up"].as_str().unwrap().is_empty());
        assert!(list("").unwrap()["folders"].as_array().unwrap().len() > 1);
        assert!(list("Q:\\nowhere at all").is_err());
    }
}
