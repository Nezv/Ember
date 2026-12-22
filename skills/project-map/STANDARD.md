# The project map · one standard for every project

One map per project: **Ember's map view** (`ui/map.ts` lays it out, `ui/MapView.svelte` draws it, the core's `plan_map` feeds it). Nothing else defines a project map. Make Alive's `tools\project_map.py` / `.html` is the design this one grew from; while it still redraws it reads the same plan and the same status file (below), and it is retired when Nez says.

Opened with the **Map** button of a project. It shows the project as a circle in the middle and its areas on both sides, each area a cluster of item boxes with a pill label. It fits the pane (nothing off the page), spreads sideways into more columns before it grows downwards, and an area folds to its pill (click the pill; kept per project). Hover = the item's full title, owner, note and threads; click a box = its newest thread's chat; legend chips pick a status, an owner or the gates out.

## What each project provides

1. **One plan file**, markdown, in the project's own folder. Default `PROGRESS.md`. Any other file is named in `map.json`.
2. **Optional `map.json`** at the project root (every key optional):

```json
{
  "name": "Make Alive",
  "plan": "library/prompts/WEEKLY_200_MASTER_PLAN.md",
  "status": "tools/map_status.json",
  "areas": { "0": "Baseline & unblock", "1": "Physics & ballistics" },
  "overrides": { "P013": { "status": "partial", "note": "Sanity walk only partly done." } }
}
```

`areas` gives an area its short pill name, by the area's number. `overrides` is what no thread or checkbox can know (Nez's skips, partial results); a status is one of `done`, `running`, `partial`, `todo`, `skipped`. `status` names the **status file** (default `map_status.json` next to `map.json`; Make Alive keeps its own at `tools\map_status.json`). A project with neither a `map.json` nor a `project.toml` nor a plan is a plain folder: no map, a New thread button.

A project root is the folder holding `map.json` (or `project.toml`), else the one holding `PROGRESS.md` / `FIXES.md`.

## The plan file's grammar (write it exactly like this)

An **item** is one piece of work for one agent in one session. Its id is a capital letter and three digits (`S012`, `P015`); ids never change and are never reused. A fix (`F###`, in `FIXES.md`) is not an item and is never on the map.

Two forms are read, and one file uses one of them. The first line `**Now:** S012 …` (or `P015`) marks the items being worked on.

**Form A · tree** (`PROGRESS.md`; areas are numbered):

```
# 1 · Phase name
## 1.1 · Area name
### [ ] 1.1.1 · Item name
> id: S012 | needs: S010, S011 | owner: Astra | tag: GATE-1 | size: M
- [ ] 1.1.1.1 · a detail
```

`[ ]` to do, `[~]` started (partial), `[x]` done. The `> ` line is the item's data: `id` and `needs` (ids, or `none`) are required; `owner`, `tag` are optional.

**Form B · flat** (a plan of many small tasks; the heading is the data):

```
### Phase 3 · Area name (anything in backticks here is dropped)
### P015 · [TAG] Item title — anything after a dash, colon or "(" is cut from the box
> **Slot:** `Code` · **Owner:** `Astra` (Nez, 12-13): why
```

`### Phase N · name` opens an area; `### X### · [TAG] title` is an item (the `[TAG]` is optional; a tag starting with `GATE` makes the item a milestone gate and draws a ring); a `> ` line with `**Owner:** \`Name\`` sets the owner (`Astra`, `Opus`…), shown as a tag on the box. Form B has no checkboxes: its status comes from threads and overrides. A box shows the title up to the first ` — `, ` (` or `: `, cut at the last `, ` / ` & ` / ` + ` while over 50 characters; the tooltip shows it whole.

## Statuses (the same five everywhere)

In this order, the first that applies:

1. the **status file** (what an agent set when it delivered).
2. `map.json` override.
3. a live thread on the item (running or starting) → `running` (a part or follow-up counts).
4. the plan says `[x]` → `done`.
5. the item's own newest thread has a report: `done` → `done`, any other (blocked, failed) → `partial`; a finished thread with no report → `partial`.
6. a part of it was delivered (a finished `P202a`) → `partial`.
7. the plan says `[~]` → `partial`.
8. otherwise `todo`.

## How a thread ties to an item

The **title starts with the item's id**: `P015 Gore subsystem`, `S012 Street lamps` (the core also records it as the thread's `item` for S/F ids). A task split in parts adds **one lowercase letter** (`P202a`, `P202b`): the parts count toward the task: hover and click list them, a live one shows it running, a delivered one makes it `partial` (never `done` by itself: the task's own thread, the plan or the status file says that). Any other suffix (`P155W2`, `P046H`) is a follow-up: it belongs to the item and shows it running while live, and decides nothing else. A thread whose id is not in the plan, or has none, gathers in an **Unsorted** area at the end (folded at first). Fix threads (`F###`) are left out.

## The status file · updating the map is part of delivering

`map_status.json` (path in `map.json`'s `status`) is one JSON object, item id → `["state", "one-line note"]` (`{"status", "note"}` is read too). It is tracked in the project's repo, one entry per item (the last write stands), and it beats every thread state, override and checkbox. The core reads it again when it changes; an entry with an unknown state is ignored.

**Every agent updates the map when it delivers**, as the last step before its report, with the standard writer, which works in any project:

```
python <Ember>\skills\project-map\map_set.py <id> <done|partial|running|todo|skipped> "<note>"
```

(from anywhere inside the project, or `--root <folder>`; it refuses an id the plan doesn't have, and a part `P202a` is stored as `P202`). Make Alive's `python tools\project_map.py --set <id> <state> "<note>"` writes the same file and redraws its HTML. An agent also ticks the item in the plan file when its checks pass.

### The worker prompt's header line

Every worker's system prompt carries this line near the top, so the step is never forgotten (the text for Ember's `core/prompts/worker.md`, `{{PROJECT_MAP_CMD}}` filled in per project, or the command above):

> **Map:** the project map is part of your delivery. Before you report, set your item's state: `python <Ember>\skills\project-map\map_set.py <your item id> <done|partial|running|todo|skipped> "<one line: what exists now>"` (`done` only when its checks passed; `partial` with what is left; `skipped` only when Nez said so). A task split in parts sets its own task's id, not the part's. Tick the item in the plan file too. If the project has no plan entry for your work, add one first.

## Rules for agents

- Edit the plan file, not the picture. The map reads the file again when it changes (or when `map.json` does).
- Add an item as a new heading with the next free id; never renumber. Tick `[x]` only when the item's checks pass, and set the item's state in the status file when you deliver. A human's standing skip or partial result goes in `map.json` `overrides`.
- Name a thread `ID Short name` (at most 4 words); that is the whole link.
- Colours are the theme's greys (black/white/grey, D19): areas are told apart by position and label, never by hue.
- Another project adopts the map by having a plan file in this grammar (and, for the delivery step, `map_set.py`). No script of its own, no HTML. Shell's and Breeze's `PROGRESS.md` already read as Form A.
- The core's thread picker and `item_title` still know only `S###` / `F###` ids and `PROGRESS.md`; a project with `P###` items names its threads by hand until the picker learns them.
