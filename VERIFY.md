# Ember · To verify by a person

What a person must judge by eye, ear or hand, and no test can.

## Format

- `## name` is a section of the page.
- `- [ ] **id** · title (S001) — what to judge` is one check; `[x]` once Nez has passed it. Only Nez ticks.
- Under a check: `- see: glob, glob` (pictures, `.wav` sounds, `.html` pages, from the project folder), `- ref: glob` (references shown beside them), `- make: command` (how to remake what it shows; for a play check, the exact command that starts it), `- src: glob` (the sources: a picture older than them is stale), `- note: text`, `- issue: text` (Nez's Issue verdict, until it is fixed).
- Every check has a path: what to look at under `see:`, or for a play check the command under `make:`.

These checks came from Tandem's VERIFY when Tandem was split (2026-12-03). Ember is part of the Shell app: every play check needs Shell built and installed (Shell's VERIFY, shell-install). The pictures are Shell's headless renders (`..\..\Shell\.probe\shot`).

## Threads and chat

- [ ] **duet-threads** · One line per thread — each thread is one line: status square with its word under it, name, account tag.
  - see: ../../Shell/.probe/shot/shell-ember-light.png, ../../Shell/.probe/shot/shell-ember-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **duet-composer** · The message box — model and effort sit under the message box; no folder path there.
  - see: ../../Shell/.probe/shot/shell-ember-light.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **duet-archive** · Archiving — ⋮ or right-click → Archive ends the session; the thread then shows only with History on, marked "archived"; "Take out of the archive" brings it back (S007: no Archived folder any more).
  - see: ../../Shell/.probe/shot/shell-ember-light.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **ember-ribbon** · Ember's icon — the ribbon's first icon under the divider is the burst in Claude orange; hovering it says Ember.
  - see: ../../Shell/.probe/shot/shell-ember-light.png, ../../Shell/.probe/shot/shell-ember-dark.png
- [ ] **ember-unchanged** · Ember as before (S002) — threads, chat, message box and usage pane all behave as before the split. (Since changed on purpose: no tabs or Ember keys, and nothing is asked at start — S010, S012.)
  - see: ../../Shell/.probe/shot/base-ember-light.png, ../../Shell/.probe/shot/shell-ember-light.png, ../../Shell/.probe/shot/base-ember-dark.png, ../../Shell/.probe/shot/shell-ember-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **theme-mono** · Black, white and grey (S011, D19) — in Light and in Dark the whole app is grey-scale: no orange, no blue anywhere except the module icons in the ribbon (Ember's burst stays clay, Breeze's waves stay slate). Text, muted text and every filled chip (including the map's) stay readable in both.
  - see: ../../Shell/.probe/shot/shell-ember-light.png, ../../Shell/.probe/shot/shell-ember-dark.png, ../../Shell/.probe/shot/map.png, ../../Shell/.probe/shot/map-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
  - src: ../../Shell/src/app.css

## Thread status as data

- [ ] **status-limit-tooltip** · The limit's reset — when a thread hits the usage limit, hovering its square in the sidebar says when the limit resets; after that time (within a minute) the square leaves "limit" by itself.
  - see: ui/Sidebar.svelte
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"

## Quotas

- [ ] **quotas-look** · The Quotas page (S016) — on the phone and the desktop: a mark and two thin bars per provider, no names, and one heatmap of all of them. Light and dark both read well.
  - see: ui/Quotas.svelte
- [ ] **usage-limits** · The limit bars — after any thread replies, its account's bars match what `/usage` says in a Claude Code terminal on that account (within a few percent); hovering a bar shows when it resets. A reading older than six hours is dimmed.
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **usage-refresh** · The refresh button — the ↻ above the bars turns while it asks, and the bars update within about half a minute. It is never pressed by itself (no timer).
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **usage-smooth** · Smooth with many threads — with several threads working, the chat stays as smooth as before (the pane updates at most every 15 seconds; the first start after installing reads all transcripts once, in the background).
  - see: core/src/usage.rs
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"

## Items and projects

- [ ] **projects-switcher** · Projects apart (S003, S010, S012) — the project name centred at the top of the left pane (and the list symbol beside it) opens the projects menu downwards, with a count of working threads and a mark for ones waiting for you per project. Switching changes the thread list to that project's own and lands on a new chat page (nothing selected) until a row is clicked; the Map button opens the map. There is no tab strip and no search.
  - see: ../../Shell/.probe/shot/projects.png, ../../Shell/.probe/shot/projects-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **new-thread-item** · New thread picks an item (S003) — + asks which item of the project's plan the thread works under (the Now and started ones on top) and a short name; a folder with no plan asks only the account and the name (S007).
  - see: ../../Shell/.probe/shot/new-thread.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **threads-sorted** · The old threads, sorted (S003) — after installing, each old thread is titled `S### Short name` under its item, or sits in Unsorted; short old names are kept; long ones and "New thread" take the first prompt's heading (rename by hand if one reads badly; the old title is kept).
  - see: core/src/items.rs
  - make: cargo test --manifest-path C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Modules\Ember\core\Cargo.toml --target-dir C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target real_threads -- --ignored --nocapture

- [ ] **threads-named** · Names for the unnamed threads (S005) — after installing, Make Alive shows "Chat redesign and models" (#10), "S009 Finish building models" (#11), "Plan generated street" (#13), "Empty thread" (#14) and "Obsidian-style layout" (#16), and Shell shows "Bench icon and name" (#20); none is "New thread". #10 and #16 were Tandem's work run in Make Alive's folder, so they stay under Make Alive.
  - see: ../../Shell/data/inheritance.json (in the app: the sidebar)
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"

## The project map

- [ ] **map-overview** · The project map (S004, S012, S014) — on the Map button, the middle shows the one map (STANDARD.md): the project as a circle in the middle (name, done/total), each area a cluster of small item boxes on its side joined by curves to a pill label; done boxes are filled, a live thread's box glows. Black/white/grey in both Light and Dark, every fill readable.
  - see: ../../Shell/.probe/shot/map.png, ../../Shell/.probe/shot/map-dark.png
  - ref: Make Alive/tools/project_map.html
  - make: cd ..\..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/map.png light ember .probe/shot/map/map.js; python .probe/shot/shot.py dist .probe/shot/map-dark.png dark ember .probe/shot/map/map.js
  - src: ui/map.ts, ui/MapView.svelte
- [ ] **map-make-alive** · Make Alive's map (S014) — open Make Alive and press Map: all 220 tasks in 14 areas (Survivor minds last) around the circle, the whole map inside the pane (nothing below or beside it), areas on both sides spreading into columns. Click an area's pill: it folds to the pill and the rest gets bigger; click again to open; Fold all / Unfold all in the legend; close and open the app: the same areas stay folded. Boxes show Astra/Opus tags and gate rings; hover gives the full title, owner and note; click opens the newest thread's chat. Run `python tools\project_map.py --set P197 partial "test"` in Make Alive: within a few seconds P197 shows partly done on the map (then set it back as it was).
  - see: library/gated/map/map-make-alive.png, library/gated/map/map-make-alive-folded.png
  - ref: skills/project-map/STANDARD.md
  - make: install the new build (npm run export; cargo run --manifest-path ..\..\Shell\package\Cargo.toml --target-dir ..\..\Shell\src-tauri\target -- install .), then open Make Alive in Shell
  - src: ui/map.ts, ui/MapView.svelte, core/src/plan.rs, core/src/map.rs
- [ ] **map-filter** · Picking out on the map (S012) — hover a box: its item, area, needs and threads (`#5 S007 Building lots`). Click a legend chip (Done / Running now / Partly done / To do / Skipped, an owner, Gate): the rest dim; Esc clears. A pill folds its area. Click a box with threads: its newest thread's chat opens. Threads under no item gather in an Unsorted pill and boxes. There is no report pane any more.
  - src: ui/map.ts, ui/MapView.svelte
- [ ] **map-live** · The map in the app (S004) — in the installed Shell, the map opens at once, follows the project switcher, and redraws within a few seconds of PROGRESS.md being saved; a broken PROGRESS.md shows the parser's message, never a blank page.
  - see: ../../Shell/.probe/shot/map.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **fix-threads** · Fix threads (S006) — Make Alive's #34 and #36 are listed as `F001 Ragdolls rest` and `F002 City textured` in the one list with the other threads (S007 took the groups away); the map shows neither of them anywhere (S025 has only #31, Unsorted still counts only the threads with no item). In the installed Shell, after the new build's first start, the two have their new names, and a rename by hand stays.
  - see: ../../Shell/.probe/shot/fix-threads.png
  - make: cd ..\..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/fix-threads.png light ember .probe/shot/map/fix-threads.js
  - src: ui/map.ts, ui/projects.ts, core/src/items.rs

## The window in use (S007)

Every step below is also done by a test in `test/ui/` (`npm run test:ui`), in Shell's built window in headless Edge; these checks are for how it looks and feels in the installed app.

- [ ] **new-thread-account** · New thread on the account you pick (S007, S013) — + lands on the new-chat page (symbol in the middle, message box at the bottom): Main or Sub (the last one picked is chosen), the kind (Plan item or Fix, see f002-dialog) and the item or fix (search; the Now item first), the short name (offered from the item or your first line; a typed `S003` or `F004` in front picks that item or fix), model and effort for the new thread. Sending starts it (a typed message becomes its first prompt; none starts it empty and waiting). A thread started on Main shows "main" in the list and runs on Main.
  - see: ui/NewChat.svelte, test/ui/threads.test.ts, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **new-chat-first-message** · The first message starts the thread (S013) — on the new-chat page, pick Sub, Haiku and low effort, type a message and send: the thread opens on Sub with `--model haiku --effort low` and the message is its first prompt, echoed back. Sending with no message starts an empty thread whose chat shows the symbol and its message box.
  - see: ui/NewChat.svelte, ui/ChatView.svelte, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **rename-ids** · Rename keeps one id (S007) — renaming `S002 Lamps` to `Signs` gives `S002 Signs`; typing `F003 Latest fixes` gives `F003 Latest fixes` (never `S016 F003 …`) and lists F003 in the project's FIXES.md; an id the plan doesn't have shows an error and the name stays; Esc leaves the name as it was.
  - see: core/src/threads.rs, test/ui/threads.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **history** · History instead of Fold (S007) — the clock button at the top of the threads pane shows the ended and archived threads under a line "Ended", below the live ones; off, they are hidden and a line says how many History would show. No folders or dropdowns anywhere. The choice is kept after a restart.
  - see: ui/Sidebar.svelte, ui/projects.ts, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **thread-menu-target** · The ⋮ menu acts on its own thread (S007) — with two threads, ⋮ → Archive (or End session, Move to the other account) acts on the thread whose menu you opened, even though the menu closing changes the one the header shows.
  - see: ui/ThreadMenu.svelte, test/ui/app.test.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **reopen-list** · The threads at a restart (S007, S010) — after a restart nothing is asked and nothing relaunches: every saved thread is listed at once, ended, under History (or the hidden count shown, with History off); Resume on a thread still starts it again by hand.
  - see: core/src/threads.rs, ui/index.ts, ui/projects.ts
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"

## Fixes

- [ ] **f001-panel** · No empty column beside the usage pane (F001) — only the chat and the usage pane on the right, also with the pane dragged to its narrowest: nothing cut off, no sideways scrollbar; dragging the pane's edge resizes it as before. The picture is the narrowest pane in a 1920 x 1080 window at 125 %.
  - see: ../../Shell/.probe/shot/f001-panel.png, test/ui/app.test.ts
  - make: cd C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell; npm run build; $env:SHOT_SIZE='1536,864'; $env:SHOT_SCALE='1.25'; python .probe/shot/shot.py dist .probe/shot/f001-panel.png light ember .probe/shot/f001-panel.js
- [ ] **f002-dialog** · New thread: plan item or fix (F002, S013) — on the new-chat page the kind has two tabs, Plan item and Fix, and picks nothing by itself; Send stays off, saying what is missing, until a kind and an id are picked. Fix → New fix gives the next free F### in front of the name; typing `F003 …` (or `f003 …`) first does the same; the thread starts as that fix and the project's FIXES.md gains it.
  - see: ../../Shell/.probe/shot/f002-item.png, ../../Shell/.probe/shot/f002-fix.png
  - make: cd ..\..\Shell; npm run build; python .probe/shot/shot.py dist .probe/shot/f002-item.png dark ember .probe/shot/f002-item.js; python .probe/shot/shot.py dist .probe/shot/f002-fix.png dark ember .probe/shot/f002-fix.js
  - src: ui/NewChat.svelte, ui/projects.ts
- [ ] **f003-window** · Threads stop at 256k (F003) — after the next install, start a thread and type `/context` in it: the total reads 256k, not 1m.
  - see: core/src/hooks.rs
- [ ] **f004-plain-folder** · A folder with no project (F004) — after installing, pick Support at the top of the left pane: on the Map button the middle shows "Support", "A plain folder. A thread here needs only a short name." and a New thread button; the new-chat page asks the account and a short name only, and the thread starts. Ember adds nothing to the folder. (before.png is what it showed until now; the pictures use the tests' folder, Loose.)
  - see: library/gated/F004/plain-folder.png, library/gated/F004/before.png
  - make: cd "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Modules\Ember"; npm run export; cargo run --manifest-path ..\..\Shell\package\Cargo.toml --target-dir ..\..\Shell\src-tauri\target -- install .
  - src: ui/MapView.svelte, core/src/map.rs

## Pictures

These need the branch `s009-images` merged and a new install.

- [ ] **pictures-paste** · Pasting a picture (S009) — copy a screenshot, Ctrl+V in the message box: it waits above the text with a ✕; sent, it shows small in your message and the agent can say what is in it.
  - see: ../../Shell/.probe/shot/pictures-box-light.png, ../../Shell/.probe/shot/pictures-box-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **pictures-read** · A picture an agent reads (S009) — ask a thread to look at a picture file: a small thumbnail sits under the Read line; a click opens it over the window.
  - see: ../../Shell/.probe/shot/pictures-chat-light.png, ../../Shell/.probe/shot/pictures-chat-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"
- [ ] **pictures-show** · Work shown (S009) — ask a thread to show you two pictures: one is large and centred in the chat, `<` `>` go round them; a click opens it over the window, arrow keys and Esc work. Also say whether it should open over the window by itself (SPECS Q1).
  - see: ../../Shell/.probe/shot/pictures-chat-light.png, ../../Shell/.probe/shot/pictures-viewer-light.png, ../../Shell/.probe/shot/pictures-viewer-dark.png
  - make: & "C:\Users\Nez\Desktop\GitHub\Workstation\Desktop\Shell\src-tauri\target\release\bundle\nsis\Workstation_0.5.0_x64-setup.exe"

## Workstation, desktop and phone (S015)

These need a new install: `& "C:\Users\Nez\Desktop\GitHub\Workstation\installer.ps1"`, then the setup file it names.

- [ ] **ws-look** · The desktop — the project, Orchestrator, Evaluator and threads at the left, no tabs; Quotas and Reports share the right pane; five models and no provider to pick; Ctrl and the wheel zoom.
  - make: node test/ui/_look.ts .probe/shot dark desk
- [ ] **ws-phone** · The phone — Settings → Workstation Remote on the PC, then the phone: the same chats as the desktop, a message sent on one shows on the other, no side panel.
  - make: node test/ui/_look.ts .probe/shot dark phone
- [ ] **ws-evaluate** · Run, then Evaluate — the pop-up opens on Run; Show text has the one line, the instructions and the report; split, append and Evaluate all do what they say.
  - make: node --test test/ui/work.test.ts
- [ ] **ws-old-chats** · The phone's old chats — each project's Orchestrator holds the old conversation; the Evaluators' are under History.
  - make: python -I tools/import_bridge.py --data .probe/import

## The design Nez chose (S017)

In use after Workstation is closed (Quit in the tray menu) and opened again.

- [ ] **blend-desktop** · The desktop — no settings page; the model, effort, account, access and context size are inside every message box; Quotas and Reports at the top right open the right pane, and close it when pressed again.
  - make: node test/ui/_look.ts .probe/shot light desk
- [ ] **blend-phone** · The phone — Chats, Evaluator, Reports, Quotas at the bottom and nothing else to get around; Quotas fills the screen with names and reset times; a chat's choices come up from its message box.
  - make: node test/ui/_look.ts .probe/shot dark phone
- [ ] **blend-evaluator** · The Evaluator's page — what waits, Evaluate for each and for all, the last verdict; the ⋮ of a thread splits it off, joins it to another or takes it off.
  - make: node --test test/ui/work.test.ts

## Reports (S018)

In use after Workstation is closed (Quit in the tray menu) and opened again.

- [ ] **reports-divisions** · Make Alive's reports — eight cards by name; a section opens on a press and is read from then on; its pictures stand in the middle and open large.
  - make: node --test --test-name-pattern "Reports" test/ui/app.test.ts
- [ ] **reports-worker** · A real worker rewrites its section — run a card whose worker has a section, then see that section unread with what it did and its company's mark.
  - make: node --test --test-name-pattern "worker's section" test/ui/app.test.ts
