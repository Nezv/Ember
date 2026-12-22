//! A project's reports: what its threads reported, and the Markdown reports its folders hold
//! (`reports/`, `docs/reports/`, and `*report*.md` beside the plan), newest first.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::threads::{ThreadInfo, truncate};

const MOST: usize = 300;
const BYTES: u64 = 1024 * 1024;

fn files(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() && depth < 6 {
                walk(&e.path(), out, depth + 1);
            } else if t.is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                out.push(e.path());
            }
        }
    }
    let mut out = vec![];
    for f in ["reports", "docs/reports", "library/outputs"] {
        walk(&root.join(f), &mut out, 0);
    }
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if name.contains("report") && name.ends_with(".md") && e.path().is_file() {
            out.push(e.path());
        }
    }
    out
}

/// The first words of a report, without headings, code and table rules.
pub fn preview(text: &str) -> String {
    let mut code = false;
    let mut out = vec![];
    for l in text.lines().map(str::trim) {
        if l.starts_with("```") {
            code = !code;
            continue;
        }
        if code || l.is_empty() || l.starts_with('#') || l.starts_with("|-") || l.starts_with("| -") || l.starts_with("---") {
            continue;
        }
        out.push(l.trim_matches('|').trim().to_string());
        if out.len() == 3 {
            break;
        }
    }
    truncate(&out.join(" "), 220)
}

fn when(p: &Path) -> u64 {
    p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

pub fn list(root: &Path, threads: &[ThreadInfo]) -> Value {
    let mut out: Vec<(u64, Value)> = threads
        .iter()
        .filter_map(|t| {
            let r = t.report.as_ref()?;
            Some((r.at, json!({ "id": format!("thread:{}", t.id), "thread": t.id, "number": t.number, "title": t.title, "status": r.status, "about": preview(&r.summary), "at": r.at })))
        })
        .collect();
    out.extend(files(root).into_iter().map(|p| {
        let head: String = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b[..b.len().min(4096)]).into_owned()).unwrap_or_default();
        let title = head.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string()).unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let at = when(&p);
        (at, json!({ "id": format!("file:{rel}"), "title": title, "status": "file", "file": rel, "about": preview(&head), "at": at }))
    }));
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.truncate(MOST);
    Value::Array(out.into_iter().map(|(_, v)| v).collect())
}

/// One report as Markdown, and the folder its pictures are named from.
pub fn read(root: &Path, id: &str, threads: &[ThreadInfo]) -> anyhow::Result<Value> {
    if let Some(n) = id.strip_prefix("thread:") {
        let t = threads.iter().find(|t| t.id.to_string() == n).ok_or_else(|| anyhow::anyhow!("no thread {n}"))?;
        let r = t.report.as_ref().ok_or_else(|| anyhow::anyhow!("this thread has not reported"))?;
        let text = [Some(r.summary.clone()), r.details.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
        return Ok(json!({ "title": t.title, "text": text, "folder": t.cwd }));
    }
    let rel = id.strip_prefix("file:").ok_or_else(|| anyhow::anyhow!("no report '{id}'"))?;
    let p = root.join(rel);
    // Only what the list offers: nothing else on this PC is read through here.
    if !files(root).iter().any(|f| *f == p || f.strip_prefix(root).is_ok_and(|r| r.to_string_lossy().replace('\\', "/") == rel)) {
        anyhow::bail!("no report '{rel}'");
    }
    if p.metadata()?.len() > BYTES {
        anyhow::bail!("this report is over 1 MB: open it on the PC ({})", p.display());
    }
    let text = String::from_utf8_lossy(&std::fs::read(&p)?).into_owned();
    Ok(json!({ "title": p.file_stem().unwrap_or_default().to_string_lossy(), "text": text, "folder": p.parent().unwrap_or(root).to_string_lossy() }))
}

/// A picture a report or a reply names, as a `data:` address. Only from the folders given (the
/// project's own, Ember's pictures).
pub fn picture(name: &str, folder: &Path, allowed: &[PathBuf]) -> anyhow::Result<String> {
    use base64::Engine;
    let name = name.trim().trim_start_matches("file:///").replace("%20", " ");
    let p = Path::new(&name);
    let full = if p.is_absolute() { p.to_path_buf() } else { folder.join(p) };
    let full = full.canonicalize().map_err(|_| anyhow::anyhow!("no picture {name}"))?;
    if !allowed.iter().filter_map(|a| a.canonicalize().ok()).any(|a| full.starts_with(&a)) {
        anyhow::bail!("{name} is outside the project");
    }
    let kind = match full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        _ => anyhow::bail!("{name} is not a picture"),
    };
    if full.metadata()?.len() > crate::images::SHOWN_BYTES {
        anyhow::bail!("{name} is too large to show");
    }
    Ok(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(&full)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_projects_reports_newest_first_and_nothing_else_is_read() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("reports/deep")).unwrap();
        std::fs::write(d.path().join("reports/deep/a.md"), "# The lamp\n\nIt works.\n").unwrap();
        std::fs::write(d.path().join("secret.md"), "no").unwrap();
        let l = list(d.path(), &[]);
        assert_eq!(l.as_array().map(Vec::len), Some(1));
        assert_eq!((l[0]["title"].as_str(), l[0]["about"].as_str(), l[0]["file"].as_str()), (Some("The lamp"), Some("It works."), Some("reports/deep/a.md")));
        assert!(read(d.path(), l[0]["id"].as_str().unwrap(), &[]).unwrap()["text"].as_str().unwrap().contains("It works."));
        for bad in ["file:secret.md", "file:reports/../secret.md", "thread:9", "x"] {
            assert!(read(d.path(), bad, &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn pictures_come_only_from_the_projects_folder() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(a.path().join("x.png"), b"p").unwrap();
        std::fs::write(b.path().join("y.png"), b"p").unwrap();
        std::fs::write(a.path().join("notes.txt"), b"p").unwrap();
        let ok = [a.path().to_path_buf()];
        assert!(picture("x.png", a.path(), &ok).unwrap().starts_with("data:image/png;base64,"));
        assert!(picture(&b.path().join("y.png").to_string_lossy(), a.path(), &ok).is_err());
        assert!(picture("notes.txt", a.path(), &ok).is_err());
    }

    #[test]
    fn a_preview_leaves_out_headings_and_code() {
        assert_eq!(preview("# T\n\n```\ncode\n```\nFirst.\n\nSecond.\n"), "First. Second.");
    }
}
