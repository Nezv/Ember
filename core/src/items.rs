//! Every thread belongs to an item of its project's plan (`S023`) and is titled `S023 Short name`.
//! The plan is read through the workstation's own parser (`ws progress --json`); threads saved
//! before items existed are sorted once, from their title and first prompt, with no model call.
//! A thread may instead work under a fix (`F002`, listed in the project's `FIXES.md`): a repair to
//! finished work, outside the plan.
//! Also here: which project a folder belongs to.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The most a thread's short name (after the item's id) may be.
pub const NAME_WORDS: usize = 4;
pub const NAME_CHARS: usize = 40;

/// One item of a plan, as the picker shows it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// "x" done, "~" started, " " open.
    pub status: String,
    /// Named on the plan's `**Now:**` line.
    #[serde(default)]
    pub now: bool,
    #[serde(default)]
    pub area: String,
}

pub trait PlanReader: Send + Sync {
    /// The items of the plan of the project `folder` is in; empty when it has no plan.
    fn items(&self, folder: &str) -> anyhow::Result<Vec<Item>>;
}

/// The native Rust plan reader: parses `PROGRESS.md` directly without `Workstation/ws.py`.
#[derive(Default)]
pub struct NativePlans;

impl PlanReader for NativePlans {
    fn items(&self, folder: &str) -> anyhow::Result<Vec<Item>> {
        let file = crate::plan::resolve_plan_file(Path::new(folder));
        if !file.is_file() {
            return Ok(vec![]);
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| anyhow::anyhow!("the plan can't be read ({}): {e}", file.display()))?;
        let json = crate::plan::parse_markdown(&text).to_string();
        parse_plan(&json)
    }
}

/// Legacy external reader: `python ws.py progress --json`, run in the folder.
pub struct WsPlans {
    pub script: PathBuf,
}

impl Default for WsPlans {
    fn default() -> Self {
        let script = std::env::var_os("WS_PY").map(PathBuf::from).unwrap_or_else(|| {
            crate::accounts::home().join("Desktop").join("GitHub").join("Workstation").join("ws.py")
        });
        WsPlans { script }
    }
}

impl PlanReader for WsPlans {
    fn items(&self, folder: &str) -> anyhow::Result<Vec<Item>> {
        let dir = Path::new(folder);
        // No project.toml here or above and no PROGRESS.md: no plan, nothing to ask.
        if !dir.ancestors().any(|d| d.join("project.toml").is_file()) && !dir.join("PROGRESS.md").is_file() {
            return Ok(vec![]);
        }
        if !self.script.is_file() {
            anyhow::bail!("the plan can't be read: {} is missing", self.script.display());
        }
        let mut cmd = std::process::Command::new("python");
        cmd.arg(&self.script).args(["progress", "--json", "--now"]).current_dir(dir).env("PYTHONIOENCODING", "utf-8");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        let out = cmd.output().map_err(|e| anyhow::anyhow!("the plan can't be read: python didn't run ({e})"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            // A project with no plan file yet has no items.
            let err = String::from_utf8_lossy(&out.stderr);
            if err.contains("FileNotFoundError") {
                return Ok(vec![]);
            }
            let why = if text.trim().is_empty() { err.trim().to_string() } else { text.trim().to_string() };
            anyhow::bail!("the plan can't be read (ws progress --json in {folder}): {why}");
        }
        parse_plan(&text)
    }
}

/// `ws progress --json`'s phases, as a flat list of items.
pub fn parse_plan(json: &str) -> anyhow::Result<Vec<Item>> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| anyhow::anyhow!("not a plan: {e}"))?;
    let phases = v.as_array().ok_or_else(|| anyhow::anyhow!("not a plan"))?;
    let str_of = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let mut out = vec![];
    for area in phases.iter().flat_map(|p| p["areas"].as_array().into_iter().flatten()) {
        for it in area["items"].as_array().into_iter().flatten() {
            let id = str_of(&it["id"]);
            if id.is_empty() {
                continue;
            }
            out.push(Item { id, name: str_of(&it["name"]), status: str_of(&it["status"]), now: it["now"] == true, area: str_of(&area["name"]) });
        }
    }
    Ok(out)
}

/// A fix's id: `F` and three digits.
pub fn is_fix(id: &str) -> bool {
    id.len() == 4 && id.starts_with('F') && id.bytes().skip(1).all(|c| c.is_ascii_digit())
}

/// The fixes of the project `folder` is in: `FIXES.md` next to its plan file, headings
/// `## [ ] F### · name`. A worktree also counts its project's file, its own entries first.
/// Empty with no project or no file.
pub fn fixes_of(folder: &str) -> Vec<Item> {
    let base = base_folder(folder);
    let mut out: Vec<Item> = vec![];
    for dir in [folder, base.as_str()] {
        let root = crate::map::project_root(Path::new(dir));
        let plan = if let Ok(toml) = std::fs::read_to_string(root.join("project.toml")) {
            root.join(crate::map::toml_value(&toml, "files", "progress").unwrap_or_else(|| "PROGRESS.md".into()))
        } else if root.join("PROGRESS.md").is_file() || root.join("FIXES.md").is_file() {
            root.join("PROGRESS.md")
        } else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(plan.with_file_name("FIXES.md")) else { continue };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some(rest) = line.strip_prefix("## [") else { continue };
            let Some((status, rest)) = rest.split_once("] ") else { continue };
            let Some((id, name)) = rest.split_once(" · ").or_else(|| rest.split_once(" Ã‚Â· ")).or_else(|| rest.split_once(" Â· ")) else { continue };
            if [" ", "x", "~"].contains(&status) && is_fix(id) && !out.iter().any(|f| f.id == id) {
                out.push(Item { id: id.into(), name: name.trim().into(), status: status.into(), ..Default::default() });
            }
        }
    }
    out
}

/// Where the project `folder` is in keeps its fixes (FIXES.md next to its plan file; a worktree's
/// are its project's), and the project's name. None when the folder is in no project (no
/// `project.toml`, `PROGRESS.md`, or `FIXES.md`).
pub fn fixes_file(folder: &str) -> Option<(std::path::PathBuf, String)> {
    let root = crate::map::project_root(Path::new(&base_folder(folder)));
    let fallback_name = || root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Ok(toml) = std::fs::read_to_string(root.join("project.toml")) {
        let plan = root.join(crate::map::toml_value(&toml, "files", "progress").unwrap_or_else(|| "PROGRESS.md".into()));
        let name = crate::map::toml_value(&toml, "", "name").unwrap_or_else(fallback_name);
        return Some((plan.with_file_name("FIXES.md"), name));
    }
    if root.join("PROGRESS.md").is_file() || root.join("FIXES.md").is_file() {
        return Some((root.join("FIXES.md"), fallback_name()));
    }
    None
}

/// The next free fix id of the folder's project (`F001` when it has none yet); None outside a project.
pub fn next_fix(folder: &str) -> Option<String> {
    fixes_file(folder)?;
    let last = fixes_of(folder).iter().filter_map(|f| f.id[1..].parse::<u32>().ok()).max().unwrap_or(0);
    Some(format!("F{:03}", last + 1))
}

/// Lists a new fix, started, in the folder's project's FIXES.md (made with its header when there is
/// none yet): `## [~] F003 · name` and `> thread: #12` under it.
pub fn add_fix(folder: &str, id: &str, name: &str, thread: u32) -> anyhow::Result<()> {
    let Some((file, project)) = fixes_file(folder) else {
        anyhow::bail!("{folder} is in no project (no project.toml), so it keeps no fixes");
    };
    let mut text = std::fs::read_to_string(&file).unwrap_or_else(|_| {
        format!(
            "# {project} · Fixes\n\nRepairs to finished work, kept outside the plan: \"If a thread is a fix then it's not a step, it's F### and doesn't count to the project bigger picture, hotfixes can't appear in the project graph.\" (Nez · chat 2026-12-03)\n\n## Format\n\n- `## [ ] F### · name` is a fix (`[x]` merged, `[~]` started). The `> ` line under it: `fixes` (the items it repairs), `thread`, `branch`, `see`, separated by ` | `.\n- `- ` bullets say what was wrong and what changed.\n- A fix's thread is titled with its id (`F002 City textured`). A fix never adds, ticks or reopens anything in PROGRESS.md; its checks go to VERIFY.md like any other.\n"
        )
    });
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("\n## [~] {id} · {name}\n> thread: #{thread}\n"));
    std::fs::write(&file, text)?;
    Ok(())
}

/// An id typed at the start of a title (`F003 Latest fixes` → `F003`, `Latest fixes`).
pub fn leading_id(text: &str) -> Option<(String, &str)> {
    let text = text.trim();
    let (a, b) = ids_in(text).next().filter(|(a, _)| *a == 0)?;
    Some((text[a..b].to_string(), text[b..].trim_start_matches(|c: char| !c.is_alphanumeric())))
}

/// The first item or fix id (`S` or `F` and three digits, on its own) in a text.
pub fn find_item(text: &str) -> Option<String> {
    ids_in(text).next().map(|(a, b)| text[a..b].to_string())
}

/// A heading or title cut down to a short name.
pub fn short_name(text: &str) -> String {
    // Parentheticals and item ids (and ranges of them) say nothing in a name.
    let mut t = String::new();
    let mut depth = 0u32;
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '*' | '`' => {}
            _ if depth == 0 => t.push(c),
            _ => {}
        }
    }
    let spans: Vec<(usize, usize)> = ids_in(&t).collect();
    for (i, &(a, b)) in spans.iter().enumerate().rev() {
        // "S012-S014", "S018 to S022": the words between two ids go with them.
        let end = spans.get(i + 1).map(|n| n.0).filter(|&n| matches!(t[b..n].trim(), "-" | "–" | "to")).unwrap_or(b);
        t.replace_range(a..end.min(t.len()), "");
    }
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ").replace(" :", ":").replace(" ,", ",");
    let lead = |s: &str| s.trim_start_matches(|c: char| !c.is_alphanumeric()).to_string();
    t = lead(&t);
    // "Make Alive: how the agents work": the project's name goes.
    if let Some((before, after)) = t.split_once(": ") {
        if before.split_whitespace().count() <= 4 && !after.trim().is_empty() {
            t = lead(after);
        }
    }
    // The first clause, when it is more than a word.
    if let Some(cut) = [", ", "; ", ": ", ". ", " — ", " - ", " · "].iter().filter_map(|s| t.find(s)).min() {
        if t[..cut].split_whitespace().count() >= 1 {
            t.truncate(cut);
        }
    }
    for article in ["the ", "The ", "a ", "A ", "an ", "An "] {
        if let Some(rest) = t.strip_prefix(article) {
            t = rest.to_string();
            break;
        }
    }
    let mut words: Vec<&str> = vec![];
    for w in t.split_whitespace().take(NAME_WORDS) {
        let len: usize = words.iter().map(|w| w.chars().count() + 1).sum::<usize>() + w.chars().count();
        if len > NAME_CHARS && !words.is_empty() {
            break;
        }
        words.push(w);
    }
    const TRAILING: [&str; 14] = ["and", "or", "the", "a", "an", "of", "to", "with", "in", "into", "for", "on", "at", "from"];
    while words.len() > 1 && words.last().is_some_and(|w| TRAILING.contains(&w.to_lowercase().as_str()) || !w.chars().any(char::is_alphanumeric)) {
        words.pop();
    }
    let name: String = words.join(" ").trim_end_matches(|c: char| ",;:.-—·".contains(c)).chars().take(NAME_CHARS).collect();
    let mut chars = name.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Where the item and fix ids are in a text: `S` or `F` and three digits, not part of a longer word.
fn ids_in(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let b = text.as_bytes();
    text.match_indices(['S', 'F']).filter_map(move |(i, _)| {
        let end = i + 4;
        let digits = b.get(i + 1..end).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
        let alone = !text[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !b.get(end).is_some_and(u8::is_ascii_alphanumeric);
        (digits && alone).then_some((i, end))
    })
}

/// The first markdown heading of a prompt.
pub fn heading(prompt: &str) -> Option<&str> {
    prompt.lines().find_map(|l| {
        let l = l.trim();
        let rest = l.trim_start_matches('#');
        (rest.len() < l.len() && rest.starts_with(' ') && !rest.trim().is_empty()).then(|| rest.trim())
    })
}

/// `S023 Short name` from an item and a name (which may already start with the id); refuses a name
/// that is empty or too long.
pub fn titled(item: &str, name: &str) -> anyhow::Result<String> {
    let mut name = name.trim();
    if let Some(rest) = name.strip_prefix(item) {
        name = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
    }
    if name.is_empty() {
        anyhow::bail!("the thread needs a short name besides {item}");
    }
    let words = name.split_whitespace().count();
    if words > NAME_WORDS || name.chars().count() > NAME_CHARS {
        anyhow::bail!("the short name is too long: at most {NAME_WORDS} words and {NAME_CHARS} characters, not '{name}'");
    }
    Ok(format!("{item} {}", name.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// A title without the ids it starts with: `S023`, a range like `S012-S014`, or "1.1".
fn bare_title(title: &str) -> &str {
    let mut t = title.trim();
    while let Some((first, rest)) = t.split_once(' ') {
        let ids: Vec<(usize, usize)> = ids_in(first).collect();
        let range = ids.first().is_some_and(|i| i.0 == 0)
            && first.char_indices().all(|(n, c)| ids.iter().any(|&(a, b)| n >= a && n < b) || "-–:".contains(c));
        let numbered = first.contains('.') && first.starts_with(|c: char| c.is_ascii_digit()) && first.chars().all(|c| c.is_ascii_digit() || c == '.');
        if !range && !numbered {
            break;
        }
        t = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
    }
    t
}

/// Where an old thread belongs: its item or fix (the id in its title, else the one given to it by
/// hand, else the first item in its first prompt, else none: Unsorted; a prompt's fix ids don't
/// count, they are often another thread's) and its new title. A short old name is
/// kept; a long one or "New thread" gives way to the first prompt's heading. A name written by hand
/// (`named`) wins over all of those.
pub fn sort(title: &str, prompt: Option<&str>, given: Option<&str>, named: Option<&str>) -> (Option<String>, String) {
    let in_prompt = |p: &str| ids_in(p).map(|(a, b)| p[a..b].to_string()).find(|id| !is_fix(id));
    let item = find_item(title).or_else(|| given.map(String::from)).or_else(|| prompt.and_then(in_prompt));
    if let Some(name) = named.map(str::trim).filter(|n| !n.is_empty()) {
        let new = match &item {
            Some(i) => format!("{i} {name}"),
            None => name.to_string(),
        };
        return (item, new);
    }
    let old = bare_title(title);
    let short = !old.is_empty() && old != "New thread" && old.split_whitespace().count() <= NAME_WORDS && old.chars().count() <= NAME_CHARS;
    let mut name = if short { old.to_string() } else { prompt.and_then(heading).map(short_name).unwrap_or_default() };
    if name.is_empty() {
        // An unnamed thread with nothing to go by keeps its words.
        if item.is_none() && prompt.is_none() {
            return (None, title.to_string());
        }
        name = short_name(old);
    }
    if name.is_empty() {
        name = "Thread".into();
    }
    let new = match &item {
        Some(i) => format!("{i} {name}"),
        None => name,
    };
    (item, new)
}

/// The folder without its `.worktrees/<name>/…` tail.
pub fn base_folder(cwd: &str) -> String {
    let parts: Vec<&str> = cwd.split_inclusive(['/', '\\']).collect();
    match parts.iter().position(|p| p.trim_end_matches(['/', '\\']) == ".worktrees") {
        Some(i) if i > 0 && i + 1 < parts.len() => parts[..i].concat().trim_end_matches(['/', '\\']).to_string(),
        _ => cwd.trim_end_matches(['/', '\\']).to_string(),
    }
}

/// The project a folder belongs to: the longest known project it is in, else its own folder (a
/// worktree's: the folder holding `.worktrees`).
pub fn project_for(known: &[String], cwd: &str) -> String {
    known
        .iter()
        .filter(|k| crate::inherit::under(cwd, k))
        .max_by_key(|k| crate::inherit::norm(k).len())
        .cloned()
        .unwrap_or_else(|| base_folder(cwd).replace('/', "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_come_from_the_plan_json() {
        let json = r#"[{"num":"1","name":"p","areas":[{"num":"1.1","name":"The module","items":[
            {"id":"S002","name":"Done one","status":"x"},
            {"id":"S003","name":"Threads and projects","status":" ","now":true}]}]}]"#;
        let l = parse_plan(json).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[1], Item { id: "S003".into(), name: "Threads and projects".into(), status: " ".into(), now: true, area: "The module".into() });
        assert!(parse_plan("ws progress: no").is_err());
    }

    #[test]
    fn items_ids_are_found_on_their_own() {
        assert_eq!(find_item("S012-S014 Street").as_deref(), Some("S012"));
        assert_eq!(find_item("Your item is **S006** in").as_deref(), Some("S006"));
        for no in ["RS485 bus", "S12 x", "S1234", "XS003", "s003", ""] {
            assert_eq!(find_item(no), None, "{no}");
        }
    }

    #[test]
    fn fixes_ids_are_items_too() {
        assert_eq!(find_item("F002 City textured").as_deref(), Some("F002"));
        for no in ["F12 x", "F1234", "XF003", "f003", "0xF000"] {
            assert_eq!(find_item(no), None, "{no}");
        }
        assert!(is_fix("F001"));
        assert!(!is_fix("S001") && !is_fix("F01") && !is_fix("F001 x"));
        // A thread titled with a fix is sorted under it, whatever its prompt names.
        assert_eq!(sort("F002 City textured", Some("# Make Alive S028"), None, None), (Some("F002".into()), "F002 City textured".into()));
        // A fix only mentioned in a prompt doesn't make an old thread a fix.
        assert_eq!(sort("Lamps", Some("F001 is another thread's, yours is S007"), None, None).0.as_deref(), Some("S007"));
    }

    #[test]
    fn fixes_come_from_fixes_md_next_to_the_plan() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let dir = |q: &std::path::Path| q.to_string_lossy().into_owned();
        assert!(fixes_of(&dir(p)).is_empty(), "no project");
        std::fs::write(p.join("project.toml"), "name = \"P\"\n").unwrap();
        assert!(fixes_of(&dir(p)).is_empty(), "no file");
        std::fs::write(p.join("FIXES.md"), "# Fixes\n- `## [ ] F### · name` is a fix.\n\n## [x] F001 · Rest\n> fixes: S001\n\n## [~] F002 · City · textured\n").unwrap();
        let sub = p.join("src");
        std::fs::create_dir_all(&sub).unwrap();
        let got: Vec<_> = fixes_of(&dir(&sub)).into_iter().map(|f| (f.id, f.name, f.status)).collect();
        assert_eq!(got, [("F001".into(), "Rest".into(), "x".into()), ("F002".into(), "City · textured".to_string(), "~".to_string())]);
        // A worktree also counts its project's file; its own entries come first.
        let wt = p.join(".worktrees").join("w");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join("project.toml"), "name = \"P\"\n").unwrap();
        std::fs::write(wt.join("FIXES.md"), "## [ ] F002 · Newer\n## [ ] F009 · Only here\n").unwrap();
        let got: Vec<_> = fixes_of(&dir(&wt)).into_iter().map(|f| (f.id, f.name)).collect();
        assert_eq!(got, [("F002".into(), "Newer".to_string()), ("F009".into(), "Only here".into()), ("F001".into(), "Rest".into())]);
    }

    #[test]
    fn items_short_names_are_trimmed_headings() {
        for (from, to) in [
            ("# Tandem (Duet) and the Workstation: real thread status and the default model", "Real thread status"),
            ("Tandem: the right pane shows Claude usage", "Right pane shows Claude"),
            ("Ember S003: every thread belongs to an item; each project is its own world", "Every thread belongs"),
            ("Finish the bench-modules branch (thread #22 ran out)", "Finish the bench-modules branch"),
            ("S007 — Categories, lots and building specs (Make Alive)", "Categories"),
            ("Make Alive: how the agents work here (S018 to S022)", "How the agents work"),
            ("Split Tandem into Shell and Ember, each its own project folder", "Split Tandem into Shell"),
            ("Esc settings page", "Esc settings page"),
        ] {
            assert_eq!(short_name(from.trim_start_matches("# ")), to, "{from}");
        }
        assert!(short_name(&"x".repeat(90)).chars().count() <= NAME_CHARS);
        assert_eq!(heading("intro\n\n## The head\n# later"), Some("The head"));
        assert_eq!(heading("#hashtag\nno heading"), None);
    }

    #[test]
    fn items_title_rule() {
        assert_eq!(titled("S003", "Thread items, projects").unwrap(), "S003 Thread items, projects");
        assert_eq!(titled("S003", " S003 · Projects ").unwrap(), "S003 Projects");
        assert!(titled("S003", "one two three four five").unwrap_err().to_string().contains("4 words"));
        assert!(titled("S003", &"y".repeat(41)).unwrap_err().to_string().contains("40"));
        assert!(titled("S003", "S003").is_err());
    }

    #[test]
    fn items_old_threads_sort_once_and_the_same_way() {
        let s = |title, prompt| sort(title, prompt, None, None);
        let to = |item: &str, title: &str| (Some(item.to_string()), title.to_string());
        // A title already in the new form is kept.
        assert_eq!(s("S007 Building lots and specs", Some("# S009 Other")), to("S007", "S007 Building lots and specs"));
        // A short old title stays; a leading range keeps its first id.
        assert_eq!(s("S018-S022 Agent tooling", Some("# Make Alive: how the agents work here
S019")), to("S018", "S018 Agent tooling"));
        assert_eq!(s("S012-S014 Street from buildings", Some("New task: S012")), to("S012", "S012 Street from buildings"));
        assert_eq!(s("Usage panel", Some("# Tandem: the right pane shows Claude usage")), (None, "Usage panel".into()));
        // A "1.1"-style id doesn't count, and goes.
        assert_eq!(s("1.1 Finish Bench modules", Some("# Finish the branch
see S004")), to("S004", "S004 Finish Bench modules"));
        // A long title, or "New thread": the first prompt's heading.
        assert_eq!(s("Burst icon and new name", Some("# Tandem: the burst icon in Claude orange")), (None, "Burst icon in Claude".into()));
        assert_eq!(s("New thread", Some("# Roof access
for S014")), to("S014", "S014 Roof access"));
        // Long and no heading: the title, trimmed.
        assert_eq!(s("S001 one two three four five", Some("no heading")), to("S001", "S001 One two three four"));
        // An item given by hand: used when the title has none, before the prompt's.
        assert_eq!(sort("1.1 Finish Bench modules", Some("S004"), Some("S001"), None), to("S001", "S001 Finish Bench modules"));
        assert_eq!(sort("S006 Split", None, Some("S001"), None), to("S006", "S006 Split"));
        // Nothing: Unsorted.
        assert_eq!(s("New thread", None), (None, "New thread".into()));
        assert_eq!(s("Mouse look debug", Some("The mouse does not work")), (None, "Mouse look debug".into()));
    }

    #[test]
    fn items_a_folder_has_one_project() {
        let known = vec![r"C:\G\Make Alive".to_string(), r"C:\G\Ember".to_string()];
        assert_eq!(project_for(&known, "C:/G/Make Alive"), r"C:\G\Make Alive");
        assert_eq!(project_for(&known, r"c:\g\ember\.worktrees\x\core"), r"C:\G\Ember");
        assert_eq!(project_for(&known, r"C:\G\Ember2"), r"C:\G\Ember2", "its own folder, never another's");
        assert_eq!(project_for(&known, r"C:\G\Other\.worktrees\y"), r"C:\G\Other");
        assert_eq!(base_folder("C:/G/Other/.worktrees/y/src"), "C:/G/Other");
        let nested = vec![r"C:\G".to_string(), r"C:\G\Ember".to_string()];
        assert_eq!(project_for(&nested, r"C:\G\Ember\ui"), r"C:\G\Ember", "the longest wins");
    }

    #[test]
    fn items_a_folder_without_a_plan_has_none() {
        let d = tempfile::tempdir().unwrap();
        let ws = WsPlans { script: d.path().join("nowhere.py") };
        assert!(ws.items(&d.path().to_string_lossy()).unwrap().is_empty());
    }

    /// Native Rust parser reads a real plan without `project.toml` or `ws.py`.
    #[test]
    fn items_native_reads_a_real_plan() {
        let plans = NativePlans;
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().to_string_lossy().into_owned();
        assert!(plans.items(&dir).unwrap().is_empty(), "no plan file yet");
        std::fs::write(d.path().join("PROGRESS.md"), "# 1 · P\nm\n\n## 1.1 · Área\n\n### [~] 1.1.1 · Café\n> id: S001 | needs: none\n").unwrap();
        let l = plans.items(&dir).unwrap();
        assert_eq!((l[0].id.as_str(), l[0].name.as_str(), l[0].status.as_str()), ("S001", "Café", "~"));
        // Fixes also work without project.toml when PROGRESS.md exists.
        assert!(fixes_file(&dir).is_some());
    }
}

/// This PC's saved threads, sorted as the next start will sort them. Reads copies only; run by
/// hand: `cargo test real_threads -- --ignored --nocapture`.
#[cfg(test)]
mod real {
    #[test]
    #[ignore]
    fn real_threads() {
        let data = std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Tandem");
        let d = tempfile::tempdir().unwrap();
        for f in ["threads.json", "settings.json"] {
            std::fs::copy(data.join(f), d.path().join(f)).unwrap();
        }
        let core = crate::threads::Core::new(d.path().to_path_buf(), Box::new(std::sync::Arc::new(crate::threads::testing::FakeSpawner::default())));
        let inherit = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/inheritance.json")).unwrap();
        core.set_inheritance(crate::inherit::Inheritance::parse(&inherit).unwrap());
        for t in core.saved() {
            let project = t.project.unwrap_or_default();
            let item = t.item.unwrap_or_else(|| "Unsorted".into());
            let known = core.plan_items(&project).map(|l| l.iter().any(|i| i.id == item)).unwrap_or(false);
            println!("| {} | {} | {} | {} | {}{} |", t.number, t.old_title.as_deref().unwrap_or(&t.title), t.title, std::path::Path::new(&project).file_name().unwrap_or_default().to_string_lossy(), item, if known || item == "Unsorted" { "" } else { " (not in that plan)" });
        }
    }
}
