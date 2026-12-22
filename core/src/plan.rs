//! Native Rust parser for `PROGRESS.md` plans (replaces the removed `Workstation/ws.py`).
//!
//! Produces the exact JSON schema expected by `items::parse_plan` and `ui/map.ts`:
//! `[{"num":"1","name":"...","areas":[{"num":"1.1","name":"...","items":[{"num":"1.1.1","id":"S001","name":"...","status":"x","needs":"...","now":true}]}]}]`.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

/// Splits `<left><sep><right>` on the earliest supported heading separator (handling UTF-8
/// middle dot as well as common mojibake like `Ã‚Â·` or `Â·` found in older plans).
fn split_sep(s: &str) -> Option<(&str, &str)> {
    const SEPS: [&str; 5] = [" · ", " Ã‚Â· ", " Â· ", " — ", " - "];
    SEPS.iter()
        .filter_map(|sep| s.find(sep).map(|i| (i, *sep)))
        .min_by_key(|(i, _)| *i)
        .map(|(i, sep)| (s[..i].trim(), s[i + sep.len()..].trim()))
}

fn is_phase_num(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_dotted_num(s: &str) -> bool {
    !s.is_empty()
        && s.contains('.')
        && s.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// Extracts all standalone item ids (`S###`, `P###`: a capital and three digits) from the
/// `**Now:**` lines.
fn now_ids(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.contains("**Now:**") {
            continue;
        }
        let b = trimmed.as_bytes();
        for (i, c) in trimmed.char_indices() {
            if !c.is_ascii_uppercase() {
                continue;
            }
            let end = i + 4;
            let digits = b.get(i + 1..end).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
            let alone = !trimmed[..i].chars().next_back().is_some_and(char::is_alphanumeric)
                && !b.get(end).is_some_and(u8::is_ascii_alphanumeric);
            if digits && alone {
                out.insert(trimmed[i..end].to_string());
            }
        }
    }
    out
}

/// `P015`: a capital and three digits.
fn is_item_id(s: &str) -> bool {
    s.len() == 4 && s.as_bytes()[0].is_ascii_uppercase() && s.bytes().skip(1).all(|b| b.is_ascii_digit())
}

/// A heading's text as a name: backticks and parentheses that hold code removed.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let Some(close) = rest[open..].find(')') else { break };
        let inner = &rest[open + 2..open + close];
        if inner.contains('`') {
            out.push_str(&rest[..open]);
            rest = &rest[open + close + 1..];
        } else {
            out.push_str(&rest[..open + close + 1]);
            rest = &rest[open + close + 1..];
        }
    }
    out.push_str(rest);
    out.replace('`', "").trim().to_string()
}

/// The short name a box shows: the title up to its first ` — `, ` (` or `: `, then shortened at
/// its last `, ` / ` & ` / ` + ` while it is over 50 characters.
pub fn short_of(title: &str) -> String {
    let mut s = title;
    for cut in [" — ", " (", ": "] {
        if let Some(i) = s.find(cut) {
            s = &s[..i];
        }
    }
    let mut s = s.trim().to_string();
    while s.chars().count() > 50 {
        let at = [", ", " & ", " + "].iter().filter_map(|sep| s.rfind(sep)).max();
        match at {
            Some(i) => s.truncate(i),
            None => break,
        }
    }
    s
}

/// The first backtick-quoted word after `**Owner:**` of a `> ` line.
fn owner_of(line: &str) -> Option<String> {
    let rest = line.split_once("**Owner:**")?.1;
    let start = rest.find('`')? + 1;
    let len = rest[start..].find('`')?;
    Some(rest[start..start + len].trim().to_string()).filter(|o| !o.is_empty())
}

#[derive(Default)]
struct Phase {
    num: String,
    name: String,
    areas: Vec<Area>,
}

#[derive(Default)]
struct Area {
    num: String,
    name: String,
    items: Vec<PlanItem>,
}

#[derive(Default)]
struct PlanItem {
    num: String,
    id: String,
    name: String,
    status: String,
    needs: String,
    now: bool,
    short: String,
    tag: String,
    owner: String,
}

/// Parses a `PROGRESS.md` document into the phases JSON array.
pub fn parse_markdown(text: &str) -> Value {
    let text = text.trim_start_matches('\u{feff}');
    let active_now = now_ids(text);
    let mut phases: Vec<Phase> = vec![];
    let mut awaiting_meta = false;

    for raw in text.lines() {
        let line = raw.trim();

        // Phase: `# 1 · Setup`
        if let Some(rest) = line.strip_prefix("# ") {
            if let Some((num, name)) = split_sep(rest) {
                if is_phase_num(num) {
                    phases.push(Phase { num: num.into(), name: name.into(), areas: vec![] });
                    awaiting_meta = false;
                    continue;
                }
            }
            awaiting_meta = false;
            continue;
        }

        // Area: `## 1.1 · The module`
        if let Some(rest) = line.strip_prefix("## ") {
            if let Some((num, name)) = split_sep(rest) {
                if is_dotted_num(num) {
                    if phases.is_empty() {
                        let pnum = num.split('.').next().unwrap_or("1").to_string();
                        phases.push(Phase { num: pnum, name: "Plan".into(), areas: vec![] });
                    }
                    phases.last_mut().unwrap().areas.push(Area { num: num.into(), name: name.into(), items: vec![] });
                    awaiting_meta = false;
                    continue;
                }
            }
            awaiting_meta = false;
            continue;
        }

        // Item: `### [x] 1.1.1 · Name`
        if let Some(rest) = line.strip_prefix("### [") {
            if let Some((st, after)) = rest.split_once("] ") {
                let status = match st.trim() {
                    "x" | "X" => "x",
                    "~" => "~",
                    "" => " ",
                    _ => {
                        awaiting_meta = false;
                        continue;
                    }
                };
                if let Some((num, name)) = split_sep(after) {
                    if is_dotted_num(num) {
                        if phases.is_empty() {
                            phases.push(Phase { num: "1".into(), name: "Plan".into(), areas: vec![] });
                        }
                        let phase = phases.last_mut().unwrap();
                        if phase.areas.is_empty() {
                            phase.areas.push(Area { num: format!("{}.1", phase.num), name: phase.name.clone(), items: vec![] });
                        }
                        phase.areas.last_mut().unwrap().items.push(PlanItem {
                            num: num.into(),
                            id: String::new(),
                            name: name.into(),
                            status: status.into(),
                            needs: String::new(),
                            now: false,
                            ..Default::default()
                        });
                        awaiting_meta = true;
                        continue;
                    }
                }
            }
            awaiting_meta = false;
            continue;
        }

        // An owner line (`> **Owner:** `Astra` ...`, alone or after a Slot line) of the last item.
        if line.starts_with('>') && line.contains("**Owner:**") {
            if let (Some(owner), Some(item)) = (owner_of(line), phases.last_mut().and_then(|p| p.areas.last_mut()).and_then(|a| a.items.last_mut())) {
                item.owner = owner;
            }
            continue;
        }

        // Flat form. Area: `### Phase 3 · Animations (`P073`–`P096`)`.
        if let Some(rest) = line.strip_prefix("### Phase ") {
            if let Some((num, name)) = split_sep(rest) {
                if is_phase_num(num) {
                    let name = plain(name);
                    phases.push(Phase { num: num.into(), name: name.clone(), areas: vec![Area { num: num.into(), name, items: vec![] }] });
                    awaiting_meta = false;
                    continue;
                }
            }
        }
        // Flat form. Item: `### P015 · [TAG] Title`.
        if let Some(rest) = line.strip_prefix("### ") {
            if let Some((id, after)) = split_sep(rest).filter(|(id, _)| is_item_id(id)) {
                let (tag, title) = match after.strip_prefix('[').and_then(|r| r.split_once(']')) {
                    Some((t, n)) => (t.trim().to_string(), n.trim()),
                    None => (String::new(), after),
                };
                if phases.is_empty() {
                    phases.push(Phase { num: "1".into(), name: "Plan".into(), areas: vec![] });
                }
                let phase = phases.last_mut().unwrap();
                if phase.areas.is_empty() {
                    phase.areas.push(Area { num: phase.num.clone(), name: phase.name.clone(), items: vec![] });
                }
                let name = plain(title);
                phase.areas.last_mut().unwrap().items.push(PlanItem {
                    num: id.into(),
                    id: id.into(),
                    short: short_of(&name),
                    name,
                    status: " ".into(),
                    now: active_now.contains(id),
                    tag,
                    ..Default::default()
                });
                awaiting_meta = false;
                continue;
            }
        }

        // Item metadata line: `> id: S001 | needs: S000 | size: M | tags: #ember`
        if awaiting_meta {
            if let Some(meta) = line.strip_prefix('>') {
                if let Some(item) = phases.last_mut().and_then(|p| p.areas.last_mut()).and_then(|a| a.items.last_mut()) {
                    for part in meta.split('|') {
                        let Some((k, v)) = part.split_once(':') else { continue };
                        let key = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match key.as_str() {
                            "id" => {
                                item.id = val.to_string();
                                item.now = active_now.contains(&item.id);
                            }
                            "needs" => {
                                if !val.eq_ignore_ascii_case("none") && val != "-" {
                                    item.needs = val.to_string();
                                }
                            }
                            "owner" => item.owner = val.to_string(),
                            "tag" => item.tag = val.to_string(),
                            _ => {}
                        }
                    }
                }
                awaiting_meta = false;
                continue;
            }
            if !line.is_empty() {
                awaiting_meta = false;
            }
        }
    }

    Value::Array(
        phases
            .into_iter()
            .map(|p| {
                json!({
                    "num": p.num,
                    "name": p.name,
                    "areas": p.areas.into_iter().map(|a| {
                        json!({
                            "num": a.num,
                            "name": a.name,
                            "items": a.items.into_iter().map(|i| {
                                json!({
                                    "num": i.num,
                                    "id": i.id,
                                    "name": i.name,
                                    "status": i.status,
                                    "needs": i.needs,
                                    "now": i.now,
                                    "short": if i.short.is_empty() { short_of(&i.name) } else { i.short },
                                    "tag": i.tag,
                                    "owner": i.owner,
                                })
                            }).collect::<Vec<_>>()
                        })
                    }).collect::<Vec<_>>()
                })
            })
            .collect(),
    )
}

/// Resolves the plan file for `folder` (`project.toml` `[files] progress`, else `PROGRESS.md`).
pub fn resolve_plan_file(folder: &Path) -> std::path::PathBuf {
    let root = crate::map::project_root(folder);
    let toml = std::fs::read_to_string(root.join("project.toml")).unwrap_or_default();
    root.join(crate::map::toml_value(&toml, "files", "progress").unwrap_or_else(|| "PROGRESS.md".into()))
}

/// A project's `map.json` (the map's one config, next to the plan; see skills/project-map/STANDARD.md):
/// `{"name", "plan", "status", "areas": {"<area num>": "Short name"}, "overrides": {"<id>": {"status", "note"}}}`.
/// `status` names the status file agents write when they deliver (default `map_status.json` next to
/// `map.json`): `{"<id>": ["done", "note"]}` or `{"<id>": {"status", "note"}}`; it wins over `overrides`.
/// Every key is optional; a project without the file is read as before.
#[derive(Clone, Debug, Default)]
pub struct MapConfig {
    pub name: Option<String>,
    pub plan: Option<String>,
    pub status: Option<String>,
    pub areas: Vec<(String, String)>,
    pub overrides: Vec<(String, String, String)>,
}

pub const MAP_STATUSES: [&str; 5] = ["done", "running", "partial", "todo", "skipped"];

pub fn load_config(root: &Path) -> Result<MapConfig, String> {
    let file = root.join("map.json");
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(MapConfig::default()) };
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{} is not JSON: {e}", file.display()))?;
    let get = |k: &str| v[k].as_str().map(str::to_string).filter(|s| !s.is_empty());
    let mut cfg = MapConfig { name: get("name"), plan: get("plan"), status: get("status"), ..Default::default() };
    for (k, n) in v["areas"].as_object().into_iter().flatten() {
        cfg.areas.push((k.clone(), n.as_str().unwrap_or_default().to_string()));
    }
    for (id, o) in v["overrides"].as_object().into_iter().flatten() {
        let status = o["status"].as_str().unwrap_or_default();
        if !MAP_STATUSES.contains(&status) {
            return Err(format!("{}: {id} has status \"{status}\"; use one of {}", file.display(), MAP_STATUSES.join(", ")));
        }
        cfg.overrides.push((id.clone(), status.to_string(), o["note"].as_str().unwrap_or_default().to_string()));
    }
    // What agents set on delivery wins over the config's overrides. A typo or a half-written file
    // is left out rather than costing the map; the writer (`map_set.py`) checks what it writes.
    let set: Value = std::fs::read_to_string(status_file(root, &cfg))
        .ok()
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or(Value::Null);
    for (id, e) in set.as_object().into_iter().flatten() {
        let (status, note) = match e {
            Value::Array(a) => (a.first().and_then(Value::as_str), a.get(1).and_then(Value::as_str)),
            o => (o["status"].as_str(), o["note"].as_str()),
        };
        let Some(status) = status.filter(|s| MAP_STATUSES.contains(s)) else { continue };
        let entry = (id.clone(), status.to_string(), note.unwrap_or_default().to_string());
        match cfg.overrides.iter_mut().find(|(k, _, _)| k == id) {
            Some(o) => *o = entry,
            None => cfg.overrides.push(entry),
        }
    }
    Ok(cfg)
}

/// The status file agents write: `map.json`'s `status`, else `map_status.json` next to it.
pub fn status_file(root: &Path, cfg: &MapConfig) -> std::path::PathBuf {
    root.join(cfg.status.as_deref().unwrap_or("map_status.json"))
}

/// The map's plan file: `map.json`'s `plan`, else project.toml's `[files] progress`, else `PROGRESS.md`.
pub fn map_plan_file(root: &Path, cfg: &MapConfig) -> std::path::PathBuf {
    if let Some(p) = &cfg.plan {
        return root.join(p);
    }
    let toml = std::fs::read_to_string(root.join("project.toml")).unwrap_or_default();
    root.join(crate::map::toml_value(&toml, "files", "progress").unwrap_or_else(|| "PROGRESS.md".into()))
}

/// The config's short area names and per-item overrides, written into the parsed phases
/// (`area.name` becomes the short name, the heading's own kept as `area.full`; an item gets
/// `override` and `note`).
pub fn apply_config(phases: &mut Value, cfg: &MapConfig) {
    for area in phases.as_array_mut().into_iter().flatten().flat_map(|p| p["areas"].as_array_mut().into_iter().flatten()) {
        let num = area["num"].as_str().unwrap_or_default().to_string();
        if let Some((_, short)) = cfg.areas.iter().find(|(k, _)| *k == num) {
            area["full"] = area["name"].clone();
            area["name"] = json!(short);
        }
        for it in area["items"].as_array_mut().into_iter().flatten() {
            let id = it["id"].as_str().unwrap_or_default().to_string();
            if let Some((_, status, note)) = cfg.overrides.iter().find(|(k, _, _)| *k == id) {
                it["override"] = json!(status);
                it["note"] = json!(note);
            }
        }
    }
}

/// Reads and parses the map's plan of `folder` as a JSON string.
pub fn parse_folder_json(folder: &Path) -> Result<String, String> {
    let root = crate::map::project_root(folder);
    let cfg = load_config(&root)?;
    let file = map_plan_file(&root, &cfg);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("The plan can't be read ({}): {e}", file.display()))?;
    Ok(parse_markdown(&text).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_mojibake_progress_markdown() {
        let md = "\u{feff}# Make Alive · Progress\n\n\
            **Now:** S002 Street lamps\n\n\
            # 1 · The town\n\
            Intro line.\n\n\
            ## 1.1 · Streets\n\
            > tags: #town\n\n\
            ### [x] 1.1.1 · Streets and pavements\n\
            > id: S001 | needs: none | size: M\n\
            - [x] 1.1.1.1 · Detail\n\n\
            ### [~] 1.1.2 Ã‚Â· Street lamps\n\
            > id: S002 | needs: S001 | size: M\n\n\
            ### [ ] 1.1.3 · Shop signs\n\
            > id: S003 | needs: S001, S002\n";
        let v = parse_markdown(md);
        let phases = v.as_array().unwrap();
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0]["num"], "1");
        assert_eq!(phases[0]["name"], "The town");
        let items = phases[0]["areas"][0]["items"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!((items[0]["id"].as_str(), items[0]["status"].as_str(), items[0]["needs"].as_str(), items[0]["now"].as_bool()), (Some("S001"), Some("x"), Some(""), Some(false)));
        assert_eq!((items[1]["id"].as_str(), items[1]["name"].as_str(), items[1]["status"].as_str(), items[1]["now"].as_bool()), (Some("S002"), Some("Street lamps"), Some("~"), Some(true)));
        assert_eq!((items[2]["id"].as_str(), items[2]["needs"].as_str()), (Some("S003"), Some("S001, S002")));
    }

    #[test]
    fn parses_a_flat_plan_with_owners_tags_and_a_map_config() {
        let md = "# Weekly\n\n### Phase 0 · Unblock Halted Tasks & Stabilize Baseline (`P001`–`P002`)\n\n\
            ### P001 · [S127-M1] Finish Wave 3 Knit Polo Male & Review Sheets\n\
            > **Slot:** `Blender` · **Needs:** `none`\n\
            > **Owner:** `Astra` (Nez, 12-13): models are Astra's.\n\
            - **Read:** `x`\n\n\
            ### P002 · [GATE-1] Physics gate (`UPhysicsAsset`): everything, in detail\n\
            > **Slot:** `Code` · **Owner:** `Opus`\n\n\
            ### Phase 1 · Zombies\n\
            ### P003 · Mass crowd\n";
        let mut v = parse_markdown(md);
        let phases = v.as_array().unwrap();
        assert_eq!(phases.len(), 2);
        assert_eq!(phases[0]["areas"][0]["name"], "Unblock Halted Tasks & Stabilize Baseline");
        let it = &phases[0]["areas"][0]["items"];
        assert_eq!((it[0]["id"].as_str(), it[0]["tag"].as_str(), it[0]["owner"].as_str(), it[0]["status"].as_str()), (Some("P001"), Some("S127-M1"), Some("Astra"), Some(" ")));
        assert_eq!(it[1]["short"], "Physics gate");
        assert_eq!(it[1]["name"], "Physics gate: everything, in detail");
        assert_eq!((it[1]["owner"].as_str(), it[1]["tag"].as_str()), (Some("Opus"), Some("GATE-1")));
        assert_eq!(phases[1]["areas"][0]["items"][0]["id"], "P003");

        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("map.json"), r#"{"name":"Make Alive","plan":"w.md","areas":{"0":"Baseline"},"overrides":{"P002":{"status":"skipped","note":"Nez skipped it"}}}"#).unwrap();
        let cfg = load_config(tmp.path()).unwrap();
        assert_eq!(map_plan_file(tmp.path(), &cfg), tmp.path().join("w.md"));
        apply_config(&mut v, &cfg);
        assert_eq!((v[0]["areas"][0]["name"].as_str(), v[0]["areas"][0]["full"].as_str().is_some()), (Some("Baseline"), true));
        assert_eq!((v[0]["areas"][0]["items"][1]["override"].as_str(), v[0]["areas"][0]["items"][1]["note"].as_str()), (Some("skipped"), Some("Nez skipped it")));
        std::fs::write(tmp.path().join("map.json"), r#"{"overrides":{"P002":{"status":"nearly"}}}"#).unwrap();
        assert!(load_config(tmp.path()).unwrap_err().contains("use one of"));
    }

    #[test]
    fn the_status_file_wins_over_overrides_and_bad_entries_are_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("tools")).unwrap();
        let md = "### Phase 0 · Base\n### P001 · One\n### P002 · Two\n### P003 · Three\n";
        std::fs::write(root.join("map.json"), r#"{"status":"tools/map_status.json","overrides":{"P001":{"status":"skipped","note":"old"},"P002":{"status":"done"}}}"#).unwrap();
        // both shapes an agent may have written; a typo and a stray key are left out
        std::fs::write(root.join("tools/map_status.json"), r#"{"P001":["partial","part one"],"P003":{"status":"running","note":"live"},"P002":["nearly","x"],"zz":["done",""]}"#).unwrap();
        let cfg = load_config(root).unwrap();
        assert_eq!(status_file(root, &cfg), root.join("tools/map_status.json"));
        let mut v = parse_markdown(md);
        apply_config(&mut v, &cfg);
        let it = &v[0]["areas"][0]["items"];
        let g = |i: usize| (it[i]["override"].as_str().map(str::to_string), it[i]["note"].as_str().map(str::to_string));
        assert_eq!(g(0), (Some("partial".into()), Some("part one".into())), "the status file wins over map.json");
        assert_eq!(g(1), (Some("done".into()), Some("".into())), "a bad entry leaves the override alone");
        assert_eq!(g(2), (Some("running".into()), Some("live".into())));
        // without a `status` key the standard name next to map.json is read
        std::fs::write(root.join("map.json"), "{}").unwrap();
        std::fs::write(root.join("map_status.json"), r#"{"P002":["done","d"]}"#).unwrap();
        let cfg = load_config(root).unwrap();
        assert_eq!(status_file(root, &cfg), root.join("map_status.json"));
        let mut v = parse_markdown(md);
        apply_config(&mut v, &cfg);
        assert_eq!(v[0]["areas"][0]["items"][1]["override"], "done");
        // a half-written file is no reason to lose the map
        std::fs::write(root.join("map_status.json"), "{\"P00").unwrap();
        assert!(load_config(root).is_ok());
    }
}
