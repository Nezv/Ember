# Ember · To verify by a person

What a person must judge by eye, ear or hand, and no test can. `ws verify` draws the page (`.ws/verify.html`): every check with its pictures, sounds and pages, OK / Issue and a note kept in the browser, and "Copy verdicts" to paste them back.

## Format (ws verify reads it)

- `## name` is a section of the page.
- `- [ ] **id** · title (S001) — what to judge` is one check; `[x]` once Nez has passed it. Only Nez ticks.
- Under a check: `- see: glob, glob` (pictures, `.wav` sounds, `.html` pages, from the project folder), `- ref: glob` (references shown beside them), `- make: command` (how to remake what it shows; for a play check, the exact command that starts it), `- src: glob` (the sources: a picture older than them is stale), `- note: text`, `- issue: text` (Nez's Issue verdict, until it is fixed).
- Every check has a path: what to look at under `see:`, or for a play check the command under `make:`.

These checks came from Tandem's VERIFY when Tandem was split (2026-12-03). Ember is part of the Shell app: every play check needs Shell built and installed (Shell's VERIFY, shell-install). The pictures are Shell's headless renders (`..\Shell\.probe\shot`).

## Threads and chat

- [ ] **duet-threads** · One line per thread — each thread is one line: status square with its word under it, name, account tag.
  - see: ../Shell/.probe/shot/shell-ember-light.png, ../Shell/.probe/shot/shell-ember-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **duet-composer** · The message box — model and effort sit under the message box; no folder path there.
  - see: ../Shell/.probe/shot/shell-ember-light.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **duet-archive** · Archiving — ⋮ or right-click → Archive ends the session; the thread then shows only with History on, marked "archived"; "Take out of the archive" brings it back (S007: no Archived folder any more).
  - see: ../Shell/.probe/shot/shell-ember-light.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **ember-ribbon** · Ember's icon — the ribbon's first icon under the divider is the burst in Claude orange; hovering it says Ember.
  - see: ../Shell/.probe/shot/shell-ember-light.png, ../Shell/.probe/shot/shell-ember-dark.png
- [ ] **ember-unchanged** · Ember as before (S002) — threads, tabs, chat, message box, usage pane, Ctrl+N / Ctrl+W / Ctrl+Tab and the saved-threads question at start all behave as before the split. The only visible difference from before the modules is the module switch.
  - see: ../Shell/.probe/shot/base-ember-light.png, ../Shell/.probe/shot/shell-ember-light.png, ../Shell/.probe/shot/base-ember-dark.png, ../Shell/.probe/shot/shell-ember-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"

## Thread status as data

- [ ] **status-list** · A Master's thread list — it says what each thread is doing (working, waiting, done, idle, ended, limited), when it last did something, and a usage limit's reset time, with "(stale)" once that time has passed.
  - see: core/src/threads.rs
  - make: python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py list
  - note: With Shell open, run `python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py list` and `python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py status <id>`; the states match the sidebar.
- [ ] **status-limit-tooltip** · The limit's reset — when a thread hits the usage limit, hovering its square in the sidebar says when the limit resets; after that time (within a minute) the square leaves "limit" by itself.
  - see: ui/Sidebar.svelte
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **status-output-header** · A thread's output — `tandem.py output <id>` starts with a line giving the thread's state, its newest activity and the time now; for a resumed thread, a line "this session starts here" separates the earlier sessions' text from the current one.
  - see: core/src/chat.rs
  - make: python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py output <id> --lines 30
- [ ] **status-default-model** · The default model — a thread a Master starts without naming a model runs Sonnet at medium effort (shown under its message box).
  - see: C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py
  - note: From a Master chat, start a thread with `/ws:tandem` and no model; check its model menu in Shell.

## Usage pane

- [ ] **usage-look** · The usage pane's look — the right pane shows the accounts' usage, minimal and in the window's look: the Both / Main / Sub switch, two thin clay bars per account (5 h, week), the session and month rows (in, cache, out, $), and the 16-week heatmap. Light and dark both read well.
  - see: ../Shell/.probe/shot/usage-light.png, ../Shell/.probe/shot/usage-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **usage-limits** · The limit bars — after any thread replies, its account's bars match what `/usage` says in a Claude Code terminal on that account (within a few percent); hovering a bar shows when it resets. A reading older than ten minutes says how old it is.
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **usage-refresh** · The refresh button — the ↻ next to an account's name turns while it asks, and the bars update within about half a minute. It is never pressed by itself (no timer).
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **usage-numbers** · The dollars — the month's dollars look right against what you know of your use (the price is what the same tokens would cost on the API, not what the subscription costs). The switch's choice is kept after a restart.
  - see: core/src/prices.json
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **usage-smooth** · Smooth with many threads — with several threads working, the chat stays as smooth as before (the pane updates at most every 15 seconds; the first start after installing reads all transcripts once, in the background).
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"

## Items and projects

- [ ] **projects-switcher** · Projects apart (S003) — the button at the bottom left lists the projects with a count of working threads (clay square) and a mark for ones waiting for you; closed, it shows the total for the other projects. Switching changes the thread list, tabs, selection and back/forward, each as that project last had them.
  - see: ../Shell/.probe/shot/projects.png, ../Shell/.probe/shot/projects-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **new-thread-item** · New thread picks an item (S003) — Ctrl+N or + asks which item of the project's plan the thread works under (the Now and started ones on top) and a short name; a folder with no plan asks only the account and the name (S007).
  - see: ../Shell/.probe/shot/new-thread.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **threads-sorted** · The old threads, sorted (S003) — after installing, each old thread is titled `S### Short name` under its item, or sits in Unsorted; short old names are kept; long ones and "New thread" take the first prompt's heading (rename by hand if one reads badly; the old title is kept).
  - see: core/src/items.rs
  - make: cargo test --manifest-path C:\Users\Nez\Desktop\GitHub\Ember\core\Cargo.toml --target-dir C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target real_threads -- --ignored --nocapture

- [ ] **threads-named** · Names for the unnamed threads (S005) — after installing, Make Alive shows "Chat redesign and models" (#10), "S009 Finish building models" (#11), "Plan generated street" (#13), "Empty thread" (#14) and "Obsidian-style layout" (#16), and Shell shows "Bench icon and name" (#20); none is "New thread". #10 and #16 were Tandem's work run in Make Alive's folder, so they stay under Make Alive.
  - see: ../Shell/data/inheritance.json (in the app: the sidebar)
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"

## The project map

- [ ] **map-overview** · The project map (S004) — with no thread open, or on the Map tab (first in the tab strip), the middle shows the project: its name and the Now line in the middle, its areas around it in colour, each with its number, done/total and a thin done/started/open bar; lines between areas say which items one needs from the other. It reads like the reference picture, in light and dark.
  - see: ../Shell/.probe/shot/map.png, ../Shell/.probe/shot/map-dark.png
  - ref: library/reference/ref_project_map.png
  - make: cd ..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/map.png light ember .probe/shot/map/map.js
  - src: ui/map.ts, ui/MapView.svelte
- [ ] **map-area** · An area opened (S004) — clicking an area shows its items (id, name, a status square) with the threads that worked under each (`#5 S007 Building lots and specs`); lines show which item needs which; Unsorted has its own box. Esc goes back to the whole map.
  - see: ../Shell/.probe/shot/map-area.png
  - make: cd ..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/map-area.png light ember .probe/shot/map/map-area.js
  - src: ui/map.ts, ui/MapView.svelte
- [ ] **map-report** · A thread's final report (S004) — clicking a thread on the map shows its last report in the left pane (status, time, the text as Markdown), with "Open the chat"; × gives the thread list back.
  - see: ../Shell/.probe/shot/map-report.png
  - make: cd ..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/map-report.png light ember .probe/shot/map/map-report.js
  - src: ui/ReportPane.svelte
- [ ] **map-live** · The map in the app (S004) — in the installed Shell, the map opens at once, follows the project switcher, and redraws within a few seconds of PROGRESS.md being saved; a broken PROGRESS.md shows the parser's message, never a blank page.
  - see: ../Shell/.probe/shot/map.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **fix-threads** · Fix threads (S006) — Make Alive's #34 and #36 are listed as `F001 Ragdolls rest` and `F002 City textured` in the one list with the other threads (S007 took the groups away); the map shows neither of them anywhere (S025 has only #31, Unsorted still counts only the threads with no item). In the installed Shell, after the new build's first start, the two have their new names, and a rename by hand stays.
  - see: ../Shell/.probe/shot/fix-threads.png, ../Shell/.probe/shot/fix-threads-area.png
  - make: cd ..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/fix-threads.png light ember .probe/shot/map/fix-threads.js; python .probe/shot/shot.py dist .probe/shot/fix-threads-area.png light ember .probe/shot/map/fix-threads-area.js
  - src: ui/map.ts, ui/projects.ts, core/src/items.rs

## The window in use (S007)

Every step below is also done by a test in `test/ui/` (`npm run test:ui`), in Shell's built window in headless Edge; these checks are for how it looks and feels in the installed app.

- [ ] **new-thread-account** · New thread on the account you pick (S007) — + or Ctrl+N opens one dialog before anything starts: Main or Sub (the last one picked is chosen), the kind (Plan item or Fix, see f002-dialog) and the item or fix (search; the Now item first), the short name (a typed `S003` or `F004` in front picks that item or fix). A thread started on Main shows "main" in the list and runs on Main; Esc closes the dialog and starts nothing.
  - see: ui/NewThreadDialog.svelte, test/ui/threads.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **rename-ids** · Rename keeps one id (S007) — renaming `S002 Lamps` to `Signs` gives `S002 Signs`; typing `F003 Latest fixes` gives `F003 Latest fixes` (never `S016 F003 …`) and lists F003 in the project's FIXES.md; an id the plan doesn't have shows an error and the name stays; Esc leaves the name as it was.
  - see: core/src/threads.rs, test/ui/threads.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **history** · History instead of Fold (S007) — the clock button at the top of the threads pane shows the ended and archived threads under a line "Ended", below the live ones; off, they are hidden and a line says how many History would show. No folders or dropdowns anywhere. The choice is kept after a restart.
  - see: ui/Sidebar.svelte, ui/projects.ts, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **thread-menu-target** · The ⋮ menu acts on its own thread (S007) — with two threads open, ⋮ → Archive (or End session, Move to the other account) acts on the thread whose menu you opened, even though closing its tab shows the other one.
  - see: ui/ThreadMenu.svelte, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **reopen-list** · Bringing back the threads (S007) — after a restart, "Bring back" with no thread ticked lists them all at once, ended: with History on, or with the hidden count shown.
  - see: core/src/threads.rs, ui/ResumeDialog.svelte
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"

## The Master's routine (S008)

These commands work once the Master has merged Workstation's branch `s008-automation`; none of them starts, merges or deletes anything.

- [ ] **s008-ranking** · What the chats repeat (S008) — the list reads true to how the threads have been run: waiting for threads, merging, line endings, picking the account, worktrees, fixes and results at the top, each with how often it came up and what replaces it; the proposals at the end (A to G) are ones worth deciding.
  - see: ../Workstation/library/reference/S008_repetitive_tasks.md
  - make: python C:\Users\Nez\Desktop\GitHub\Workstation\tools\chat_digest.py $env:TEMP\s008_digest --threads 41 42 43 44 45 46 47 48
- [ ] **s008-usage** · Which account a new thread takes (S008) — one line per account (5-hour and weekly use, when each resets, threads working), then "New threads: …" naming the account the Master is not on, unless that one is nearly full. It should match the usage pane on the right of Shell.
  - see: ../Workstation/tandem.py
  - make: python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py usage --master main
- [ ] **s008-worktrees** · A project's worktrees at a glance (S008) — every worktree of Make Alive with its branch, how many commits it is ahead, merged or not, and any uncommitted work: the merged ones can go.
  - see: ../Workstation/wslib/worktree.py
  - make: cd "C:\Users\Nez\Desktop\GitHub\Make Alive"; python C:\Users\Nez\Desktop\GitHub\Workstation\ws.py worktree list
- [ ] **s008-merge-check** · The check before a merge (S008) — for a branch waiting to merge it says, in plain lines, whether it merges cleanly, and what would go wrong (conflicts, line endings, .import files, unsaved work); nothing is merged. Today F004's branch shows a conflict in PROGRESS.md and 14 changed .import files.
  - see: ../Workstation/wslib/worktree.py
  - make: cd "C:\Users\Nez\Desktop\GitHub\Make Alive"; python C:\Users\Nez\Desktop\GitHub\Workstation\ws.py merge-check f004-body-density
- [ ] **s008-report** · A thread's report as text (S008) — F004's report in plain words, then the line "4 pictures in …library\gated\F004: …" naming its pictures.
  - see: ../Workstation/tandem.py
  - make: python C:\Users\Nez\Desktop\GitHub\Workstation\tandem.py result 48 --report

## Fixes

- [ ] **f001-panel** · No empty column beside the usage pane (F001) — only the chat and the usage pane on the right, also with the pane dragged to its narrowest: nothing cut off, no sideways scrollbar; dragging the pane's edge resizes it as before. The picture is the narrowest pane in a 1920 x 1080 window at 125 %.
  - see: ../Shell/.probe/shot/f001-panel.png, test/ui/app.test.ts
  - make: cd C:\Users\Nez\Desktop\GitHub\Shell; npm run build; $env:SHOT_SIZE='1536,864'; $env:SHOT_SCALE='1.25'; python .probe/shot/shot.py dist .probe/shot/f001-panel.png light ember .probe/shot/f001-panel.js
- [ ] **f002-dialog** · New thread: plan item or fix (F002) — the dialog has two tabs, Plan item and Fix, and picks nothing by itself; Start stays off, saying what is missing, until a kind and an id are picked. Fix → New fix gives the next free F### in front of the name; typing `F003 …` (or `f003 …`) first does the same; the thread starts as that fix and the project's FIXES.md gains it.
  - see: ../Shell/.probe/shot/f002-item.png, ../Shell/.probe/shot/f002-fix.png
  - make: cd ..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/f002-item.png dark ember .probe/shot/f002-item.js; python .probe/shot/shot.py dist .probe/shot/f002-fix.png dark ember .probe/shot/f002-fix.js
  - src: ui/NewThreadDialog.svelte, ui/projects.ts
- [ ] **f003-window** · Threads stop at 256k (F003) — after the next install, start a thread and type `/context` in it: the total reads 256k, not 1m.
  - see: core/src/hooks.rs
- [ ] **f004-plain-folder** · A folder with no project (F004) — after installing, pick Support at the bottom left: the middle shows "Support", "A plain folder. A thread here needs only a short name." and a New thread button; the dialog asks the account and a short name only, and the thread starts. Ember adds nothing to the folder. (before.png is what it showed until now; the pictures use the tests' folder, Loose.)
  - see: library/gated/F004/plain-folder.png, library/gated/F004/before.png
  - make: cd "C:\Users\Nez\Desktop\GitHub\Ember"; npm run export; cargo run --manifest-path ..\Shell\package\Cargo.toml --target-dir ..\Shell\src-tauri\target -- install .
  - src: ui/MapView.svelte, core/src/map.rs

## Pictures

These need the branch `s009-images` merged and a new install.

- [ ] **pictures-paste** · Pasting a picture (S009) — copy a screenshot, Ctrl+V in the message box: it waits above the text with a ✕; sent, it shows small in your message and the agent can say what is in it.
  - see: ../Shell/.probe/shot/pictures-box-light.png, ../Shell/.probe/shot/pictures-box-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **pictures-read** · A picture an agent reads (S009) — ask a thread to look at a picture file: a small thumbnail sits under the Read line; a click opens it over the window.
  - see: ../Shell/.probe/shot/pictures-chat-light.png, ../Shell/.probe/shot/pictures-chat-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
- [ ] **pictures-show** · Work shown (S009) — ask a thread to show you two pictures: one is large and centred in the chat, `<` `>` go round them; a click opens it over the window, arrow keys and Esc work. Also say whether it should open over the window by itself (SPECS Q1).
  - see: ../Shell/.probe/shot/pictures-chat-light.png, ../Shell/.probe/shot/pictures-viewer-light.png, ../Shell/.probe/shot/pictures-viewer-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Shell\src-tauri\target\release\bundle\nsis\Shell_0.5.0_x64-setup.exe"
