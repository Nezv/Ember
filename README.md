# Ember

**Ember** is the agentic-coding module of [Shell](../Shell/README.md): Claude Code threads on two accounts in one chat window, a viewer and runner of **worker threads** (Thread #1, #2, …). Threads are started from outside, by a Claude chat through the `tandem` skill of the ws plugin; Ember shows them and runs them, and you can type into any of them. The Master is that chat, not a thread in Ember.

Ember runs the official `claude.exe` in print mode with JSON in and out (`-p --input-format stream-json --output-format stream-json`), so each thread is an ordinary Claude Code session signed in with its own account, and Ember draws the chat itself. It never reads or uses the accounts' tokens.

Ember was the whole of Tandem until 2026-12-03, when Tandem was split into Shell (the window) and Ember. It is a package of Shell: a Rust program (`core/`) and Svelte views (`ui/`), built here and installed into Shell, which loads them.

## What you see

- **Items**: every thread belongs to an item of its project's PROGRESS.md and is titled `S023 Short name`. New thread (+ or Ctrl+N) asks for the item (the Now and started ones on top) and a short name. Threads from before are sorted once from their title or first prompt; the rest sit under **Unsorted**.
- **Projects are separate**: the project switcher at the bottom left changes the thread list, the tabs, the selection, back/forward and where new threads start; each project comes back as you left it. It shows each project's working threads and those waiting for you; closed, the total for the others. Switching never touches a thread.
- **The project map**: with no thread open, or on the **Map** tab (always first in the tab strip), the middle shows the project as a diagram drawn from its PROGRESS.md: the project and its Now line in the middle, its areas around it in colour (number, done/total, a thin done/started/open bar), and lines with short labels where items of one area need items of another. Click an area: its items, each with its id, name, status and the threads that worked under it (`#5 S007 Building lots and specs`), lines where one needs another; the threads with no item are in **Unsorted**. Click a thread: its final report opens in the left pane, with a button to its chat. Esc goes back to the whole map. The plan is read through the workstation's parser and read again only when the file changes; if it has a problem, the map shows the parser's message.
- **Left pane**: the current project's threads, one line each: a status square with its word under it, the name, the account. Worktree threads sit in a folder per worktree; archived ones in **Archived**. Tools on top: new thread, the account new threads start on, which accounts to show, fold all; a search tab. At the bottom the **project switcher** (like Obsidian's vault switcher: new threads start in that folder; "Open another folder…" adds one) and settings.
- **Tabs**: each open thread is a tab; + starts a thread; Ctrl+W closes a tab, Ctrl+Tab moves between them.
- **Page header**: back and forward, project / thread name and account, rename (or double-click the name), ⋮ for the thread's menu: rename, stop the turn, end, resume, move to the other account, copy the session id, **archive** (ends the session, keeps the conversation) or take out of the archive, close.
- **The chat**: the thread's name as the page title, then the conversation drawn from Claude Code's JSON stream. Under the message box: the model (Opus, Sonnet, Haiku or a full name) and the effort slider; a change applies at once, mid-conversation, and becomes what new threads start with. Enter sends, Shift+Enter starts a new line, Esc stops the turn.
- **Quotas** (a page, and the desktop's right pane): a line per provider with its mark and two thin bars, the 5-hour and the 7-day window; DeepSeek's line is its balance. Hovering a mark says whose it is and how old the reading is (one older than six hours is dimmed), a bar when it resets; a full window shows when it comes back instead of 100%. The ↻ button asks every provider for fresh numbers (one tiny Haiku call per Claude account; never by itself: it costs a little usage). Under them one heatmap of the last 16 weeks, a square a day, shaded by the tokens all providers used together.
- **Status line** (bottom right): how many threads, how many working, how many wait for you.
- **Status**: starting, working, ready, needs you, done / blocked / failed (the worker's report), usage limit, ended.
- When Shell closes, the thread list is kept. The next start brings the list back with every conversation readable, and runs again only the ones you tick (ticked already: the ones that were working).
- **Big sessions**: long tool inputs and outputs (a big file read or written) are cut to their head and tail in the window (the transcript keeps everything); a long chat shows its last part, with "Show earlier"; a subagent's steps show as lines under its Task call; a thread you are not looking at doesn't stream to the window.

- **Threads from before the split**: the threads that ran in Tandem's folder show under the project they were assigned to (Shell or Ember; `core/data/inheritance.json`).

## How orchestration works

Each thread is launched with:
- `--session-id <uuid>` (or `--resume <uuid>`), so Ember always knows where its transcript is;
- `--settings <hooks.json>`: `SessionStart`, `UserPromptSubmit`, `Stop` and `Notification` hooks that `curl.exe` their JSON to `http://127.0.0.1:<port>/hook/<thread token>` (status);
- `--mcp-config <mcp.json>`: Ember's own MCP server at `http://127.0.0.1:<port>/mcp` with the thread's bearer token, which decides its tools;
- `--append-system-prompt-file`: `prompts/worker.md`.

**The front door**: at startup Ember writes `%APPDATA%\Tandem\external.json` (`port`, `key`, `url`; the port and key are kept between runs). That key, as a bearer token on `POST /mcp`, may only call: `list_threads`, `spawn_thread(task, account, item?, title?, cwd?)` (a folder with a plan needs an `item` of it), `send_to_thread(thread_id, message)` (one user message), `get_thread_result(thread_id)` (the report and the last assistant message) and `read_thread_output(thread_id, lines?)` (the conversation as text). Nothing else: no stop, move or report.

**Worker tool**: `report_result(status: done | blocked | failed, summary, details?)`.

**Pictures**: paste from the clipboard into the message box (the agent gets the picture and its file's path; very large ones are made smaller). A picture an agent reads shows small under that step. Every thread, however it was started, has `show_images(images: [{path, caption?}], title?)`: the pictures appear large and centred in its chat, with `<` `>` between them. A click on any picture opens it over the window (arrow keys, Esc).


## Usage

- **Limits** come from the CLI's own stream: every reply carries a `rate_limit_event` with both windows (`unifiedWindows`). Ember keeps the latest per account, with when it came; a window whose reset has passed reads 0%. Nothing is fetched on a timer.
- **Tokens** come from each account's saved conversations (`<config folder>\projects\**\*.jsonl`, subagents included): every assistant message's `usage`, counted once by its id. Files are read incrementally (only what was added since the last look, every 30 seconds) and the totals per day are kept in `%APPDATA%\Tandem\usage.json`. A conversation copied to the other account (moving a thread) stays counted on the account it ran on.
- **Codex's tokens** come from its own records (`<codex home>\sessions\**\*.jsonl`), **Gemini's** from the turns that ran here, counted as they end (what it does outside the Workstation isn't seen). DeepSeek only tells its balance.
- **Prices**: `core/src/prices.json`, per model (input, output, 5-minute and 1-hour cache writes, cache reads, per million tokens), with its source and date. Checked against the CLI's own `total_cost_usd` for five sessions: the same to the cent.

## Accounts

`%APPDATA%\Tandem\settings.json` (also in Settings; the file is Shell's, these are Ember's fields):

```json
{
    "accounts": [
    { "id": "main", "label": "Main", "configDir": "C:\\Users\\you\\.claude-main" },
    { "id": "sub", "label": "Sub", "configDir": null }
  ],
  "claudePath": "C:\\Users\\you\\.local\\bin\\claude.exe",
  "skipPermissions": true,
  "extraArgs": [],
  "projectDir": null
}
```

`configDir: null` means Claude Code's default folder (`~\.claude`). Like the `claude-main` / `claude-sub` launchers, every inherited `CLAUDE*` variable and `TRACEPARENT` is removed before a thread starts, and `CLAUDE_CONFIG_DIR` is set for accounts that have a folder.

## Building

Ember is built here and installed into Shell ([Shell's PACKAGES.md](../Shell/PACKAGES.md)). Here:

```powershell
npm test         # Ember's core (registry, hooks, MCP server, items, inheritance, commands) and the project rules
npm run check    # the views' types (through Shell)
npm run export   # build Ember into builds\ (add it, or upload it as a new version, in Shell)
```
