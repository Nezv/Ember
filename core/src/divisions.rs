//! A project's reports (D37): one Markdown file per division in its `reports/` folder, a `##` section per
//! theme. An agent rewrites the section its work changed, so a file always says how things are now.
//!
//! ```text
//! # D01 · Zombies & Enemy Groups
//!
//! ## S01 · Zombie Models
//! > 2026-12-23 · #200
//!
//! One to three sentences. ![what it shows](pictures/zombies_group.jpg)
//!
//! ### Details
//! ### Open
//! ```
//!
//! What was read is kept in `<data>/reports_read.json`, the same for every device: per project and
//! section, the sum of the text that was seen. A section that says something else is unread again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

pub const FOLDER: &str = "reports";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// `S01`.
    pub tag: String,
    pub name: String,
    /// `2026-12-23`, as its `> ` line says.
    pub date: String,
    /// The number of the thread that wrote it.
    pub by: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Division {
    /// `D01`.
    pub tag: String,
    pub name: String,
    pub file: PathBuf,
    pub sections: Vec<Section>,
}

/// `D01` or `S01` at the start of a text, and what follows it.
fn lead(text: &str, letter: u8) -> Option<(String, &str)> {
    let text = text.trim();
    let b = text.as_bytes();
    let is = b.len() >= 3 && b[0].eq_ignore_ascii_case(&letter) && b[1].is_ascii_digit() && b[2].is_ascii_digit() && !b.get(3).is_some_and(|c| c.is_ascii_alphanumeric());
    is.then(|| (text[..3].to_ascii_uppercase(), text[3..].trim_start_matches([' ', '·', ':', '-', '–', '—', '/', '.'])))
}

/// The section a text starts with, as `D01 S01` (`D01-S01` too), and what follows it.
pub fn tag_of(text: &str) -> Option<(String, &str)> {
    let (d, rest) = lead(text, b'D')?;
    let (s, rest) = lead(rest, b'S')?;
    Some((format!("{d} {s}"), rest))
}

/// `D01 S01`, or `D01` alone: a division, its section still open.
pub fn place_of(text: &str) -> Option<String> {
    tag_of(text).map(|(t, _)| t).or_else(|| lead(text, b'D').map(|(d, _)| d))
}

pub fn parse(file: &Path, text: &str) -> Option<Division> {
    let mut found: Option<Division> = None;
    let mut fence = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        let head = |marks: &str| (!fence).then(|| line.strip_prefix(marks)).flatten();
        match &mut found {
            None => {
                let Some(title) = head("# ") else { continue };
                let (tag, name) = lead(title, b'D')?;
                found = Some(Division { tag, name: name.trim().into(), file: file.into(), sections: vec![] });
            }
            Some(d) => {
                if let Some(title) = head("## ") {
                    let (tag, name) = lead(title, b'S').unwrap_or_else(|| (format!("S{:02}", d.sections.len() + 1), title));
                    d.sections.push(Section { tag, name: name.trim().into(), ..Default::default() });
                } else if let Some(s) = d.sections.last_mut() {
                    if s.text.is_empty() && s.date.is_empty() && line.starts_with("> ") {
                        let words = || line.split(|c: char| c.is_whitespace() || c == '·').filter(|w| !w.is_empty());
                        s.date = words().find(|w| w.len() == 10 && chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").is_ok()).unwrap_or_default().into();
                        s.by = words().find_map(|w| w.strip_prefix('#')?.parse().ok());
                        if !s.date.is_empty() {
                            continue;
                        }
                    }
                    if !(s.text.is_empty() && line.trim().is_empty()) {
                        s.text.push_str(line);
                        s.text.push('\n');
                    }
                }
            }
        }
    }
    let mut d = found?;
    for s in &mut d.sections {
        s.text.truncate(s.text.trim_end().len());
    }
    Some(d)
}

/// The project's divisions, by their tags.
pub fn of(root: &Path) -> Vec<Division> {
    let mut out: Vec<Division> = std::fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")))
        .filter_map(|p| parse(&p, &String::from_utf8_lossy(&std::fs::read(&p).ok()?)))
        .collect();
    out.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.file.cmp(&b.file)));
    out
}

/// The first paragraph, without its marks: what a closed section shows.
fn about(text: &str) -> String {
    let para: Vec<&str> = text
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty() || l.starts_with(['!', '|', '#']))
        .take_while(|l| !l.is_empty() && !l.starts_with(['!', '|', '#']))
        .collect();
    crate::threads::truncate(&para.join(" ").replace(['*', '`'], ""), 260)
}

/// FNV-1a of what a section says.
fn sum(s: &Section) -> String {
    let h = s.name.bytes().chain(s.text.bytes().filter(|b| *b != b'\r')).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

type Seen = BTreeMap<String, BTreeMap<String, String>>;
static LOCK: Mutex<()> = Mutex::new(());

fn seen(file: &Path) -> Seen {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// What the window lists; with `whole`, that division with its text.
pub fn view(root: &Path, marks: &Path, whole: Option<&str>) -> Value {
    let seen = seen(marks).remove(&crate::inherit::norm(&root.to_string_lossy())).unwrap_or_default();
    let list = of(root).into_iter().filter(|d| whole.is_none_or(|w| w == d.tag)).map(|d| {
        let sections: Vec<Value> = d
            .sections
            .iter()
            .map(|s| {
                let mut v = json!({ "tag": s.tag, "name": s.name, "date": s.date, "by": s.by, "about": about(&s.text), "unread": seen.get(&format!("{} {}", d.tag, s.tag)) != Some(&sum(s)) });
                if whole.is_some() {
                    v["text"] = json!(s.text);
                }
                v
            })
            .collect();
        json!({ "tag": d.tag, "name": d.name, "folder": root.join(FOLDER).to_string_lossy(), "sections": sections })
    });
    Value::Array(list.collect())
}

/// Marks sections of a division as read (all of them when none is named).
pub fn read(root: &Path, marks: &Path, division: &str, sections: &[String]) -> anyhow::Result<()> {
    let _one = LOCK.lock().unwrap();
    let mut all = seen(marks);
    let mine = all.entry(crate::inherit::norm(&root.to_string_lossy())).or_default();
    for d in of(root).iter().filter(|d| d.tag == division) {
        for s in d.sections.iter().filter(|s| sections.is_empty() || sections.contains(&s.tag)) {
            mine.insert(format!("{} {}", d.tag, s.tag), sum(s));
        }
    }
    let tmp = marks.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string(&all)?)?;
    std::fs::rename(&tmp, marks)?;
    Ok(())
}

/// What a worker is told about the reports: its own section, or how to find it. Nothing in a project that has none
/// when it was given none.
pub fn told(root: &Path, section: Option<&str>, number: u32) -> String {
    let all = of(root);
    if all.is_empty() && section.is_none() {
        return String::new();
    }
    let which = match section.and_then(|s| s.split_once(' ')) {
        Some((d, s)) => {
            let division = all.iter().find(|x| x.tag == d);
            let file = division.map_or(format!("`{FOLDER}/{d}_<name>.md`, to be made, with `# {d} · Name` on top"), |x| format!("`{FOLDER}/{}`", x.file.file_name().unwrap_or_default().to_string_lossy()));
            let name = division.and_then(|x| x.sections.iter().find(|y| y.tag == s)).map_or(", new".into(), |y| format!(" · {}", y.name));
            format!("Yours is section `{s}`{name} of {file}.")
        }
        None => "Find the section your work changes, or add one with the next free `S##`; add no division.".into(),
    };
    format!(
        "- The person reads this project in `{FOLDER}/D##_*.md`: a file per division, a `## S## · Name` section per theme. {which} Before you report, rewrite that section in place so it says how things are now: the line `> {} · #{number}`, one to three plain sentences, the pictures that show it (`![what it shows](pictures/<name>.jpg)`, copied into `{FOLDER}/pictures/`), then `### Details` for numbers and tables and `### Open` for what is left. No history, no ids in names, no report file of your own. Others may be writing in the same file: read it again right before you edit, and touch only your section.",
        chrono::Local::now().format("%Y-%m-%d")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZOMBIES: &str = "# D01 · Zombies & Enemy Groups\n\n## S01 · Zombie Models\n> 2026-12-19 · #200\n\nEvery zombie is the **same** mesh.\nFour levels.\n\n![A group](pictures/g.jpg)\n\n### Details\n| a | b |\n\n```\n## not a heading\n```\n\n## S02 · Animations\n> 2026-12-21\n\n![x](y.jpg)\n\nFive clips.\n";

    fn project() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("reports")).unwrap();
        std::fs::write(d.path().join("reports/D01_zombies.md"), ZOMBIES).unwrap();
        std::fs::write(d.path().join("reports/notes.md"), "# Notes\n").unwrap();
        d
    }

    #[test]
    fn a_division_is_its_sections_with_their_dates_and_writers() {
        let d = project();
        let l = of(d.path());
        assert_eq!(l.len(), 1, "a file without a D## title is no division");
        assert_eq!((l[0].tag.as_str(), l[0].name.as_str(), l[0].sections.len()), ("D01", "Zombies & Enemy Groups", 2));
        let s = &l[0].sections[0];
        assert_eq!((s.tag.as_str(), s.name.as_str(), s.date.as_str(), s.by), ("S01", "Zombie Models", "2026-12-19", Some(200)));
        assert!(s.text.starts_with("Every zombie") && s.text.ends_with("```"), "{}", s.text);
        assert_eq!(about(&s.text), "Every zombie is the same mesh. Four levels.");
        assert_eq!(about(&l[0].sections[1].text), "Five clips.");
    }

    #[test]
    fn a_section_is_unread_until_seen_and_again_when_it_says_something_else() {
        let d = project();
        let marks = d.path().join("read.json");
        let unread = || view(d.path(), &marks, None)[0]["sections"].as_array().unwrap().iter().map(|s| s["unread"] == true).collect::<Vec<_>>();
        assert_eq!(unread(), [true, true]);
        read(d.path(), &marks, "D01", &["S01".into()]).unwrap();
        assert_eq!(unread(), [false, true]);
        read(d.path(), &marks, "D01", &[]).unwrap();
        assert_eq!(unread(), [false, false]);
        let file = d.path().join("reports/D01_zombies.md");
        std::fs::write(&file, ZOMBIES.replace("2026-12-19", "2026-12-20").replace('\n', "\r\n")).unwrap();
        assert_eq!(unread(), [false, false], "a date or the line ends alone are no news");
        std::fs::write(&file, ZOMBIES.replace("Five clips", "Six clips")).unwrap();
        assert_eq!(unread(), [false, true]);
        assert!(view(d.path(), &marks, None)[0]["sections"][0].get("text").is_none());
        assert_eq!(view(d.path(), &marks, Some("D01"))[0]["sections"][1]["text"], "![x](y.jpg)\n\nSix clips.");
    }

    #[test]
    fn a_tag_is_taken_from_the_front_of_a_name() {
        assert_eq!(tag_of("D01 S02 Zombie faces"), Some(("D01 S02".into(), "Zombie faces")));
        assert_eq!(tag_of("d01-s02: faces"), Some(("D01 S02".into(), "faces")));
        for no in ["Zombie D01 S02", "D01 faces", "D012 S01 x", "D01 S012 x", "D1 S1", ""] {
            assert_eq!(tag_of(no), None, "{no}");
        }
    }

    #[test]
    fn a_worker_is_told_its_section_and_nothing_where_there_are_no_reports() {
        let d = project();
        let said = told(d.path(), Some("D01 S01"), 7);
        assert!(said.contains("section `S01` · Zombie Models of `reports/D01_zombies.md`") && said.contains("· #7`"), "{said}");
        assert!(told(d.path(), Some("D01 S09"), 7).contains("section `S09`, new of"));
        assert!(told(d.path(), None, 7).contains("Find the section"));
        assert_eq!(told(tempfile::tempdir().unwrap().path(), None, 7), "");
    }
}
