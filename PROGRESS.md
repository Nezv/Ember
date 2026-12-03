# Ember · Progress

The plan, as a tree: phases, areas, items (one piece of work one agent finishes in one session) and details (what an item must have, each ticked on its own). `ws progress` checks it and draws it; `ws progress --next` lists what can start now.

This item came from Tandem's plan when Tandem was split into Shell and Ember (2026-12-03), with its id; the work before it (threads, chat, status, usage) was done before Tandem kept a plan. The split itself is an item of Shell's plan.

**Now:** nothing started (S006 merged in Ember, Shell and Workstation, 3 Dec 2026; #34 and #36 become fixes at the next Shell build's first start); Ember's checks wait on Nez (VERIFY.md).

## Format (ws progress reads this)

- `# N · name` is a phase, followed by one line of what it means.
- `## N.M · name` is an area; the line under it starting `?` is its question; `> tags: ...` its tags.
- `### [ ] N.M.K · name` is an item (`[x]` done, `[~]` started). The `> ` line under it is its data: `id`, `from`, `needs` (ids), `size` (S, M, L), `tags`, `test`, `see`, separated by ` | `.
- `- [ ] N.M.K.D · text #tag` is a detail; an indented `- [ ]` is a sub-detail; a plain `- ` bullet is a note.
- A new item gets the next free id (`ws progress --next-id`); ids never change, display numbers may (`ws progress --renumber`).
- The `**Now:**` line above says what is being worked on; the agent keeps it current.

# 1 · Ember as a module of Shell
The threads, the chat and the usage pane as one module (D2).

## 1.1 · The module
> tags: #ember

### [x] 1.1.1 · Ember as a module, unchanged
> id: S002 | needs: none | size: M | tags: #ember | test: cargo test --manifest-path core/Cargo.toml | see: ../Shell/.probe/shot/shell-ember-light.png, ../Shell/.probe/shot/shell-ember-dark.png
- [x] 1.1.1.1 · Everything thread-related in Ember's own views and core; every test passes; the screenshots look the same

# 2 · Projects and their map
Every thread belongs to an item of its project; each project is its own world; the project opens as a map built from its PROGRESS.md.

## 2.1 · Threads and projects
> tags: #ember

### [x] 2.1.1 · Every thread belongs to an item; projects apart
> id: S003 | needs: S002 | size: L | tags: #ember | test: npm test in Shell; Workstation's unit tests | see: ../Shell/.probe/shot/projects.png, ../Shell/.probe/shot/new-thread.png
- [x] 2.1.1.1 · A thread has an item (S### of its project) and a short title `S### Short name`; tandem.py and the front door require it
- [x] 2.1.1.2 · New thread from the window picks the item and a short name
- [x] 2.1.1.3 · Existing threads sorted once, deterministically, by S### in title or first prompt, else Unsorted; old titles kept
- [x] 2.1.1.4 · The project switcher changes the root, the list, tabs and history; a thread shows only in its own project
- [x] 2.1.1.5 · The switcher shows which projects have working threads, and one waiting for Nez

### [x] 2.1.2 · The project map
> id: S004 | needs: S003 | size: L | tags: #ember | test: npm test in Shell | see: library/reference/ref_project_map.png, ../Shell/.probe/shot/map.png, ../Shell/.probe/shot/map-area.png, ../Shell/.probe/shot/map-report.png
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
> id: S006 | needs: S004 | size: S | tags: #ember | test: npm test in Ember, then in Shell; Workstation's unit tests | from: D11 | see: ../Shell/.probe/shot/fix-threads.png, ../Shell/.probe/shot/fix-threads-area.png
- [x] 2.1.4.1 · A thread may work under a fix `F###` of its project's FIXES.md instead of an item: tandem.py and the front door accept it, titled `F### Short name`; an F### not in FIXES.md is refused
- [x] 2.1.4.2 · The project map leaves fix threads out entirely (not in an area, not in Unsorted); the thread list still shows them
- [x] 2.1.4.3 · Old threads whose title starts with F### are sorted as fixes, not Unsorted
- [x] 2.1.4.4 · Threads #34 and #36 (Make Alive) are renamed `F001 Ragdolls rest` and `F002 City textured`, with their fixes as items, through Shell's inheritance list at the new build's first start
