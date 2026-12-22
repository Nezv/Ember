//! The window's workflow tests' server (`test/ui/`): Shell's built window in a browser, with
//! Ember installed as the package it is (the newest build in `--build`) and its core running as its
//! own program, through Shell's stand-in for Tauri (`shell_package::harness`, which lists the
//! bridge's addresses). Threads are real processes, of the fake claude (`fake_claude`), on two
//! accounts whose folders are in a scratch folder; the projects are fixtures there (Alpha and Beta
//! with a plan, Loose without).
//!
//! `ui_harness --dist <Shell/dist> --build <folder of builds> --fake <fake_claude.exe>
//! --dir <scratch folder> [--port N]`
//! prints one JSON line, `{"port":…,"dir":…}`, once it listens. The same `--dir` again is the app
//! opened again (its threads saved at the last close); a new one is a fresh install.

use std::path::{Path, PathBuf};

use serde_json::json;
use shell_package::{harness, pack, store::Store};

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const TOML: &str = r#"name = "{NAME}"

[files]
specs = "SPECS.md"
progress = "PROGRESS.md"
verify = "VERIFY.md"
inbox = "inbox.md"
references = "references"

[progress]
id_prefix = "S"
id_width = 3
tags = []
test = ""
check = ""

[specs]
decision_prefix = "D"
"#;

const ALPHA_PLAN: &str = "# Alpha · Progress

**Now:** S002 Street lamps

# 1 · The town
The town's streets and weather.

## 1.1 · Streets
> tags: #town

### [x] 1.1.1 · Streets and pavements
> id: S001 | needs: none | size: M | tags: #town
- [x] 1.1.1.1 · The street grid

### [~] 1.1.2 · Street lamps
> id: S002 | needs: S001 | size: M | tags: #town
- [ ] 1.1.2.1 · Lamps that switch on at dusk

### [ ] 1.1.3 · Shop signs
> id: S003 | needs: S002 | size: S | tags: #town
- [ ] 1.1.3.1 · A sign over every shop

## 1.2 · Weather
> tags: #town

### [ ] 1.2.1 · Rain on windows
> id: S004 | needs: none | size: M | tags: #town
- [ ] 1.2.1.1 · Drops that run down the glass
";

const ALPHA_FIXES: &str = "# Alpha · Fixes

## [x] F001 · Broken stairs
> thread: #1
";

const BETA_PLAN: &str = "# Beta · Progress

**Now:** nothing started

# 1 · Fans
How the fans follow the heat.

## 1.1 · Curves
> tags: #fans

### [ ] 1.1.1 · Fan curves
> id: S001 | needs: none | size: M | tags: #fans
- [ ] 1.1.1.1 · A curve per fan
";

/// A fresh install: the projects, the two accounts' folders and Ember's settings.
fn fixture(dir: &Path, fake: &str) {
    let p = |n: &str| dir.join("projects").join(n);
    write(&p("Alpha").join("project.toml"), &TOML.replace("{NAME}", "Alpha"));
    write(&p("Alpha").join("PROGRESS.md"), ALPHA_PLAN);
    write(&p("Alpha").join("FIXES.md"), ALPHA_FIXES);
    write(&p("Beta").join("project.toml"), &TOML.replace("{NAME}", "Beta"));
    write(&p("Beta").join("PROGRESS.md"), BETA_PLAN);
    std::fs::create_dir_all(p("Loose")).unwrap();
    std::fs::create_dir_all(dir.join("cfg-main")).unwrap();
    std::fs::create_dir_all(dir.join("cfg-sub")).unwrap();
    let s = |path: PathBuf| path.to_string_lossy().into_owned();
    let settings = json!({
        "appName": "Shell",
        "accounts": [
            { "id": "main", "label": "Main", "configDir": s(dir.join("cfg-main")) },
            { "id": "sub", "label": "Sub", "configDir": s(dir.join("cfg-sub")) },
        ],
        "claudePath": fake,
        "codexPath": fake,
        "agyPath": fake,
        "skipPermissions": true,
        "extraArgs": [],
        "projectDir": s(p("Alpha")),
        "projects": [{ "name": "Alpha", "path": s(p("Alpha")) }, { "name": "Beta", "path": s(p("Beta")) }],
        "defaultModel": "sonnet",
        "defaultEffort": "medium",
    });
    // What was used today: 7k tokens on Claude's two accounts, 5k on Codex.
    let at = chrono::Utc::now().to_rfc3339();
    for (config, id, tokens) in [("cfg-main", "m1", 4000), ("cfg-sub", "m2", 3000)] {
        let line = json!({ "type": "assistant", "timestamp": at, "message": { "id": id, "model": "claude-opus-5-6", "usage": { "input_tokens": tokens, "output_tokens": 0 } } });
        write(&dir.join(config).join("projects").join("before").join("used.jsonl"), &format!("{line}\n"));
    }
    let line = json!({ "type": "event_msg", "timestamp": at, "payload": { "type": "token_count", "info": {
        "total_token_usage": { "total_tokens": 5000 }, "last_token_usage": { "input_tokens": 4900, "cached_input_tokens": 0, "output_tokens": 100, "total_tokens": 5000 } } } });
    write(&dir.join("codex").join("sessions").join("used.jsonl"), &format!("{line}\n"));
    write(&dir.join("data").join("settings.json"), &serde_json::to_string_pretty(&settings).unwrap());
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = harness::options(&args)?;
    let fake = arg(&args, "--fake").ok_or_else(|| anyhow::anyhow!("--fake <fake_claude.exe> is needed"))?;
    let builds = PathBuf::from(arg(&args, "--build").ok_or_else(|| anyhow::anyhow!("--build <folder of builds> is needed"))?);
    let dir = options.dir.clone();
    if !dir.join("data").join("settings.json").is_file() {
        fixture(&dir, &fake);
        let build = pack::newest(&builds).ok_or_else(|| anyhow::anyhow!("no build of Ember in {} (npm run test:ui makes one)", builds.display()))?;
        Store::new(dir.join("packages")).install(&build, None)?;
    }
    // The fake claude notes its launches here; the env reaches it through the core (only CLAUDE* is
    // stripped).
    unsafe { std::env::set_var("EMBER_FAKE_LOG", dir.join("launches.jsonl")) };
    // Codex's own records too: the scratch folder's, never this PC's.
    unsafe { std::env::set_var("CODEX_HOME", dir.join("codex")) };
    harness::serve(options)
}
