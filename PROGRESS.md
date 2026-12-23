# Ember · Progress

The plan, as a tree: phases, areas, items (one piece of work one agent finishes in one session) and details (what an item must have, each ticked on its own).

This item came from Tandem's plan when Tandem was split into Shell and Ember (2026-12-03), with its id; the work before it (threads, chat, status, usage) was done before Tandem kept a plan. The split itself is an item of Shell's plan.

**Now:** S018 done (reports by division and section, chats without ids; in use at Workstation's next start). S017 done (the design Nez chose: no settings page, choices in the message box, Evaluator page, named Quotas; in use at Workstation's next start). S016 done (Quotas: one panel, one heatmap of every provider; in use at Workstation's next start). S015 done but for the phone over Tailscale and the install (VERIFY ws-*). S014 done (one map for every project: STANDARD.md, Make Alive's 214-item plan in Ember's map, fit to the pane, areas fold; waits for the new install). S013 done (a new chat is a composer: account, kind/item, short name, model/effort and the first message at the bottom, the symbol in the middle; sending with none starts an empty waiting thread). Breeze's S006 done in Breeze's plan (modes with no lock, on the page; Shell's tray and start-with-Windows are Shell's). S011+S012 done (black/white/grey Light and Dark, icons excepted; project selection on top with the tool row below, no tabs/search/keys/report pane; the map is Make Alive's project_map.html design in Ember). S010 done (no questions at a restart: saved threads back ended under History, none relaunched; switching project shows its own list and lands on a new chat; waits for the new install). S009 done (pictures in the chat: pasted, read, shown; merged 2026-12-05, waits for the new install). S008 done (the Master's routine automated: tandem usage, wait, start --account auto, result --report; ws fix, worktree, merge-check, eol; Workstation's and Make Alive's branches s008-automation wait for the Master's merge). S007 done (workflow tests, the bugs they found, History; branch s007-workflows, Shell's s007-panes); Ember's checks wait on Nez (VERIFY.md).

## Format

- `# N · name` is a phase, followed by one line of what it means.
- `## N.M · name` is an area; the line under it starting `?` is its question; `> tags: ...` its tags.
- `### [ ] N.M.K · name` is an item (`[x]` done, `[~]` started). The `> ` line under it is its data: `id`, `from`, `needs` (ids), `size` (S, M, L), `tags`, `test`, `see`, separated by ` | `.
- `- [ ] N.M.K.D · text #tag` is a detail; an indented `- [ ]` is a sub-detail; a plain `- ` bullet is a note.
- A new item gets the next free id; ids never change.
- The `**Now:**` line above says what is being worked on; the agent keeps it current.

# 1 · Ember as a module of Shell
The threads, the chat and the usage pane as one module (D2).

## 1.1 · The module
> tags: #ember

### [x] 1.1.1 · Ember as a module, unchanged
> id: S002 | needs: none | size: M | tags: #ember | test: cargo test --manifest-path core/Cargo.toml | see: ../../Shell/.probe/shot/shell-ember-light.png, ../../Shell/.probe/shot/shell-ember-dark.png
- [x] 1.1.1.1 · Everything thread-related in Ember's own views and core; every test passes; the screenshots look the same

# 2 · Projects and their map
Every thread belongs to an item of its project; each project is its own world; the project opens as a map built from its PROGRESS.md.

## 2.1 · Threads and projects
> tags: #ember

### [x] 2.1.1 · Every thread belongs to an item; projects apart
> id: S003 | needs: S002 | size: L | tags: #ember | test: npm test in Shell; Workstation's unit tests | see: ../../Shell/.probe/shot/projects.png, ../../Shell/.probe/shot/new-thread.png
- [x] 2.1.1.1 · A thread has an item (S### of its project) and a short title `S### Short name`; tandem.py and the front door require it
- [x] 2.1.1.2 · New thread from the window picks the item and a short name
- [x] 2.1.1.3 · Existing threads sorted once, deterministically, by S### in title or first prompt, else Unsorted; old titles kept
- [x] 2.1.1.4 · The project switcher changes the root, the list, tabs and history; a thread shows only in its own project
- [x] 2.1.1.5 · The switcher shows which projects have working threads, and one waiting for Nez

### [x] 2.1.2 · The project map
> id: S004 | needs: S003 | size: L | tags: #ember | test: npm test in Shell | see: library/reference/ref_project_map.png, ../../Shell/.probe/shot/map.png, ../../Shell/.probe/shot/map-area.png, ../../Shell/.probe/shot/map-report.png
- [x] 2.1.2.1 · The project in the middle as a diagram from PROGRESS.md (`ws progress --json`), cached by the file's time
- [x] 2.1.2.2 · Areas as boxes around the project, done/started/open bars, `needs` lines with short labels; same input, same picture
- [x] 2.1.2.3 · Click an area: its items and their threads; click a thread: its final report in the left pane
- [x] 2.1.2.4 · Opens in well under 100 ms after the data is cached; light and dark; Esc collapses
- Measured in headless Edge with Make Alive's plan and the real thread list: 3 to 18 ms to open again, 22 ms the first time, 16 to 24 ms to open an area; the layout alone 0.1 ms. The core reads the plan in about 70 ms, then 0.2 ms from its cache.

### [x] 2.1.3 · Names for the unnamed threads
> id: S005 | needs: S003 | size: S | tags: #ember | test: npm test in Shell
- [x] 2.1.3.1 · Every thread titled "New thread" (and #20's clumsy name) gets a short name from what it did, written by hand into Shell's inheritance list
- [x] 2.1.3.2 · The list can give a thread its name; applied once at the first start, like its item

### [x] 2.1.4 · Fix threads, outside the plan
> id: S006 | needs: S004 | size: S | tags: #ember | test: npm test in Ember, then in Shell; Workstation's unit tests | from: D11 | see: ../../Shell/.probe/shot/fix-threads.png, ../../Shell/.probe/shot/fix-threads-area.png
- [x] 2.1.4.1 · A thread may work under a fix `F###` of its project's FIXES.md instead of an item: tandem.py and the front door accept it, titled `F### Short name`; an F### not in FIXES.md is refused
- [x] 2.1.4.2 · The project map leaves fix threads out entirely (not in an area, not in Unsorted); the thread list still shows them
- [x] 2.1.4.3 · Old threads whose title starts with F### are sorted as fixes, not Unsorted
- [x] 2.1.4.4 · Threads #34 and #36 (Make Alive) are renamed `F001 Ragdolls rest` and `F002 City textured`, with their fixes as items, through Shell's inheritance list at the new build's first start

# 3 · The window in use
Everything a person does in Ember's window works, and a test does it the way a person would (D12, D13).

## 3.1 · Workflows
> tags: #ember

### [x] 3.1.1 · Every workflow tested in the real window; the bugs found fixed; History
> id: S007 | needs: S006 | size: L | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D12, D13 | see: test/ui/threads.test.ts, test/ui/app.test.ts
- [x] 3.1.1.1 · A harness runs Shell's built window in headless Edge against the real core, with a fake claude.exe that logs every launch's account folder and arguments
- [x] 3.1.1.2 · New thread asks the account, the item or fix and the short name before anything starts, and runs on the account picked (Main went to Sub was the bug)
- [x] 3.1.1.3 · Rename keeps or changes the item's id in front, never two ids (`S016 F003 Latest Fixes` was the bug); a new fix is written to FIXES.md
- [x] 3.1.1.4 · History replaces Fold: one flat list, the ended and archived threads only with History on, under "Ended"; no folders
- [x] 3.1.1.5 · Tests for opening, new thread on each account, names and items, fixes, a folder with no plan, talking, stopping, rename, move, end/resume/close, project switching, the account filter, History, archive, keys, the map, search, panes, close and reopen, model and effort, usage
- The tests found five more bugs, all fixed: Esc in rename saved the name; the New thread dialog and Search never took the focus; Esc didn't close the dialog unless the focus was in it; ⋮ → Archive archived the thread a closing tab showed next, not the one the menu opened on; bringing back the saved threads with none ticked left the list empty until the next change.

### [x] 3.1.2 · No questions at a restart; a project switch lands on a new chat
> id: S010 | needs: S007 | size: S | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D18 | see: test/ui/app.test.ts, VERIFY reopen-list, projects-switcher
- [x] 3.1.2.1 · At a restart nothing is asked and nothing relaunches: the saved threads come back listed, ended, under History; Resume on a thread still starts it by hand
- [x] 3.1.2.2 · Switching project shows that project's own list at once (no filter carried over), keeps its tabs, and lands on a new chat page with nothing selected; the Map tab still opens the map

### [x] 3.1.3 · Black, white and grey, in Light and in Dark
> id: S011 | needs: S007 | size: S | tags: #ember #shell | test: npm test in Ember, then in Shell; screenshots in both themes | from: D19 | see: VERIFY theme-mono
- [x] 3.1.3.1 · Every token in Shell's app.css is a grey in both themes; the accent is inverted ink, status a ladder of greys; the module icons keep their colours
- [x] 3.1.3.2 · Dark is the first-run default; Light/Dark/System stay choosable; map fills come in fill+text pairs readable in both themes

### [x] 3.1.4 · The left panel on top, no tabs; the map from project_map.html
> id: S012 | needs: S011 | size: L | tags: #ember | test: npm test in Ember, then in Shell | from: D21 | see: test/ui/app.test.ts, test/map.test.ts, VERIFY projects-switcher, map-overview, map-filter
- [x] 3.1.4.1 · Project selection at the top of the left pane (list symbol and centred name open it downwards, config at the right end); below it Threads, New Thread, Map, Filter, History, Theme; search gone
- [x] 3.1.4.2 · No tab strip, no Ember keys, no report pane: the list and the map open threads; Threads/Map switch the page, everything else falls back to the new-chat page
- [x] 3.1.4.3 · The map is tools/project_map.html's design (stage, box clusters, pills, legend filter, hover tooltip) drawn from the plan and threads; clicking a box opens its newest thread's chat; the old overview/area layout logic is gone

### [x] 3.1.5 · A new chat is a composer, not a dialog
> id: S013 | needs: S012 | size: M | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D22 | see: test/ui/app.test.ts, test/ui/threads.test.ts, VERIFY new-thread-account, f002-dialog
- [x] 3.1.5.1 · With no thread open the page keeps the symbol in the middle and a message box at the bottom: account, kind/item or fix, short name (offered from the item or the first line), model and effort chosen there
- [x] 3.1.5.2 · Sending starts the thread (on that account, with that model/effort) and delivers the message as its first prompt; sending with none starts an empty waiting thread, its chat showing the symbol too
- [x] 3.1.5.3 · The new-thread dialog is gone; +, project switches and the map's plain/problem pages fall back to this page

### [x] 3.1.6 · One map for every project
> id: S014 | needs: S012 | size: L | tags: #ember | test: npm test (with npm run test:ui) in Ember | from: D10, D21 | see: skills/project-map/STANDARD.md, test/map.test.ts, test/ui/map.test.ts, VERIFY map-make-alive
- [x] 3.1.6.1 · skills/project-map/STANDARD.md: one plan file per project (PROGRESS.md or the `plan` of map.json), two heading forms, five statuses, a thread's title starts with its item's id; the map view is the only map definition
- [x] 3.1.6.2 · The core reads Make Alive's weekly plan (flat form: `### Phase N`, `### P### · [TAG] title`, `**Owner:**`), map.json's short area names and overrides; all items (220 in 14 areas with Survivor minds), same ids, short names, tags and owners as project_map.py
- [x] 3.1.6.3 · The layout picks the box columns that fill the pane best and scales to fit, so nothing is off the page at 1920x1080 and at smaller panes; the circle stays in the middle
- [x] 3.1.6.4 · An area folds to its pill (click the pill; Fold all / Unfold all), kept per project; Unsorted starts folded
- [x] 3.1.6.5 · Statuses done / running / partly done / to do / skipped, owner tags and gate rings as project_map.html had them; a title starting with `P015` (or `P155W2`) lands on its item
- [x] 3.1.6.6 · The status file (map.json `status`, default map_status.json; agents write it with skills/project-map/map_set.py or Make Alive's project_map.py --set) wins over every thread state; parts (`P202a`) count toward their task; the standard carries the worker prompt's "update the map on delivery" line

## 3.2 · Pictures
> tags: #ember

### [x] 3.2.1 · Pictures in the chat
> id: S009 | needs: S007 | size: M | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D14, D15, D16 | see: test/ui/pictures.test.ts, ../../Shell/.probe/shot/pictures-chat-light.png
- [x] 3.2.1.1 · A picture pasted from the clipboard goes with the message: the agent sees it and gets the file's path
- [x] 3.2.1.2 · A picture an agent reads shows small under its step in the chat
- [x] 3.2.1.3 · An agent can show pictures: large and centred in the chat, `<` `>` between them; any picture opens over the window on click

# 4 · The Master's routine
What the Master chat and the workers do over and over by hand becomes one command or one hook.

## 4.1 · Automation
> tags: #workstation

### [x] 4.1.1 · Repetitive tasks found in the chats, automated
> id: S008 | size: L | tags: #workstation | test: Workstation's unit tests (python -m unittest discover tests), plus a test for each new command | from: Nez · chat 2026-12-04 | see: ../Workstation/README.md
- Nez · chat 2026-12-04: "Send off Opus xHigh to read a few chats and automate repetitive tasks."
- [x] 4.1.1.1 · A ranked list of the repeated tasks, from the Master chats and the worker threads, each with how often it came up and what it cost
  - Workstation `library/reference/S008_repetitive_tasks.md`: 5 Master chats (951 turns) and 25 worker threads (1,928 tool calls) read through digests (`tools/chat_digest.py`). Most repeated: waiting for threads (29 hand-written waits), merging (19 merges, 15 conflict passes), line endings (20 of 25 worker threads), picking the account (18 reads of usage.json), worktrees, fixes, results.
- [x] 4.1.1.2 · The top ones built as commands, skills or hooks of the Workstation (and Make Alive's tools where the task is Make Alive's), each with a test
  - `tandem.py usage`, `start --account auto`, `wait`, `result --report`; `ws fix`, `ws worktree`, `ws merge-check`, `ws eol`. Workstation branch `s008-automation` (47feb16, 6c82b29; 104 tests pass); Make Alive branch `s008-automation` (efe60f4: `[worktree] copy` in project.toml). Not merged: the Master's.
- [x] 4.1.1.3 · CLAUDE.md, the README and the skills tell the Master and the workers to use them; the rest proposed in the report
  - The README, the `tandem` skill (before a start, threads, merging) and `/ws:close` (`ws eol` before a commit). The root CLAUDE.md wording is proposed in the report (that file is outside the repos). Proposals A to G in the reference file.

# 5 · Workstation, desktop and phone
One app on both: the same chats, settings and work (D23).

## 5.1 · The redesign
> tags: #ember

### [~] 5.1.1 · Every chat a real session; Android's design on both devices
> id: S015 | needs: S013 | size: L | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D23, D24, D25, D26, D27, D28, D29 | see: test/ui/work.test.ts, test/ui/app.test.ts, core/src/evals.rs
- [x] 5.1.1.1 · What the old bridge did (Orchestrator, Evaluator, Codex, Gemini, cards, wakes, quotas, reports) in Ember's core
- [x] 5.1.1.2 · What a chat is doing is always seen: its step, its task list, its subagents; its questions are answered in the chat
- [x] 5.1.1.3 · Android's design on the desktop too, with the side panes there only; New Thread without items and fixes
- [x] 5.1.1.4 · Controls follow the provider; the list is newest first, what works or asks on top
- [x] 5.1.1.5 · The theme's button beside the gear
- [x] 5.1.1.6 · Run opens Evaluate; batches split, appended, sent; the Evaluator sees one line, the instructions and the report
- Tried once with the real Claude (Haiku on Sub): card, worker, evaluation, 25 s.
- [ ] 5.1.1.7 · Seen on the phone over Tailscale, after the install

### [x] 5.1.2 · Quotas: one compact panel, one heatmap
> id: S016 | needs: S015 | size: S | tags: #ember | test: npm test (with npm run test:ui) in Ember, then npm test in Shell | from: D33, D34 | see: ui/Quotas.svelte, core/src/usage.rs
- [x] 5.1.2.1 · A mark and two bars per provider, no names, on the page and in the right pane
- [x] 5.1.2.2 · Codex's and Gemini's tokens counted per day, in one heatmap with Claude's
- [x] 5.1.2.3 · A compaction shows as Resume; the context size is chosen in Configuration
- [x] 5.1.2.4 · Carried from the old Ember folder into the Workstation tree, on its newest design (package 0.6.3)

### [x] 5.1.3 · The design Nez chose: the chat first
> id: S017 | needs: S016 | size: L | tags: #ember | test: npm test (with npm run test:ui) in Ember | from: D35, D36 | see: test/ui/app.test.ts, test/ui/work.test.ts, VERIFY blend-*
- [x] 5.1.3.1 · No settings page: model, effort, account, access and context size are in every message box; the arrow is Stop while it works; the gear has the accounts, programs and paired devices
- [x] 5.1.3.2 · The phone: one bar (Chats, Evaluator, Reports, Quotas), the project's name opens the others, a chat has the whole screen
- [x] 5.1.3.3 · The Evaluator is a page on both: what waits, the last verdicts, its message box; Run's pop-up shows the same list
- [x] 5.1.3.4 · Quotas with names and reset times, filling the phone's height; on the desktop it shares the right pane with Reports, each with its own button
- [x] 5.1.3.5 · Reports and the thread list carry the company's mark in its colour; the second Claude account's is paler

### [x] 5.1.4 · Reports by division and section
> id: S018 | needs: S017 | size: M | tags: #ember | test: npm test (with npm run test:ui) in Ember | from: D37 | see: library/agent-docs/reports/SPEC.md, core/src/divisions.rs, test/ui/app.test.ts, VERIFY reports-*
- [x] 5.1.4.1 · `reports/D##_*.md`: a file per division, a section per theme; Ember lists the divisions by name, nothing else
- [x] 5.1.4.2 · Sections open on a press, their numbers and open points on a second one; pictures in the middle, large on a press
- [x] 5.1.4.3 · Unread until opened, on every device; unread again when an agent rewrites it
- [x] 5.1.4.4 · A worker has a section (`section: "D01 S01"`): on its card, in its instructions, reached from its chat's menu
- [x] 5.1.4.5 · Chats are shown without the plan's ids
