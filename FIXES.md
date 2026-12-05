# Ember · Fixes

Repairs to finished work, kept outside the plan: "If a thread is a fix then it's not a step, it's F### and doesn't count to the project bigger picture, hotfixes can't appear in the project graph." (Nez · chat 2026-12-03, D11)

## Format

- `## [ ] F### · name` is a fix (`[x]` merged, `[~]` started). The `> ` line under it: `fixes` (the items it repairs), `thread`, `branch`, `see`, separated by ` | `.
- `- ` bullets say what was wrong and what changed.
- A fix's thread is titled with its id (`F001 Extra panel`). A fix never adds, ticks or reopens anything in PROGRESS.md; its checks go to VERIFY.md like any other.

## [x] F001 · The empty extra panel beside the usage pane
> fixes: S007 (Shell's S007, resizable panes) | thread: #39 | branch: f001-panel | see: references/F001_extra_panel.png
- Wrong (Nez · chat 2026-12-04, "a F### thread for this extra panel here"): in the installed app an empty grey column sits between the chat and the right pane; the right pane is pushed right and cut off (the heatmap and its cost clipped, a sideways scrollbar under it).
- Seen again (Nez · chat 2026-12-05: "There's a huge piece of panel between the Ember chat and the usage status panel to the right. It's a blank space."): the installed app was built 2026-12-03 21:36, before this fix merged, so it needs a new install. A window test now holds it (`test/ui/app.test.ts`).
- Changed (merged 2026-12-04): the right pane's resize edge shared the pane's style name, so it took the pane's whole width: that was the empty column. Now only the pane gets the width (Shell's App.svelte), and the heatmap's columns narrow to fit the narrowest pane. Check: f001-panel.

## [x] F002 · The New thread dialog can't start a fix
> fixes: S006, S007 | thread: #40 | branch: f002-dialog | see: references/F002_new_thread_dialog.png
- Wrong (Nez · chat 2026-12-04): "It also doesn't allow me to choose the type of thread, if it's F003 it would be created as S002 which is even worse because there's already S002." The dialog opens on S002 (a done item) with its prefix on the name, and the New fix row does not make the thread a fix.
- Changed (merged 2026-12-04): the dialog has two tabs, Plan item and Fix, and picks nothing by itself; Start stays off until a kind and an id are picked. New fix offers the next free F###; typing `F003 …` or `f003 …` picks it too. Check: f002-dialog.

## [x] F003 · Threads aren't limited to a context window
> fixes: S007
- Wrong: Nothing set a window: a Sonnet thread could grow to 1 million tokens (Nez · chat 2026-12-05: "You may limit threads to 256k.").

## [~] F004 · Threads in plain folders
> fixes: S003 | thread: #61 | branch: f004-no-plan
- Wrong: Nez can't start threads in Support, a folder with no project: Shell says it has no PROGRESS.md
