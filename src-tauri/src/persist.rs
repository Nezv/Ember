//! The thread list kept on disk (`%APPDATA%\Tandem\threads.json`), rewritten on every change, so
//! after the app closes (or crashes) the next start can offer to resume each conversation.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::threads::ThreadInfo;

#[derive(Serialize, Deserialize, Default)]
struct File {
    threads: Vec<ThreadInfo>,
}

pub fn load(path: &Path) -> Vec<ThreadInfo> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<File>(&s).ok())
        .map(|f| f.threads)
        .unwrap_or_default()
}

pub fn save(path: &Path, threads: &[ThreadInfo]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&File { threads: threads.to_vec() })?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn clear(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_broken_file_is_an_empty_list() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("threads.json");
        assert!(load(&p).is_empty());
        std::fs::write(&p, "{ broken").unwrap();
        assert!(load(&p).is_empty());
        save(&p, &[]).unwrap();
        assert!(load(&p).is_empty());
        clear(&p).unwrap();
        clear(&p).unwrap();
    }
}
