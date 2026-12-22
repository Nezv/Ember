---
name: claude-ember
description: >-
  Orchestrate synced Claude Code worker agents across both Claude accounts
  (Main and Sub) through Shell + Ember (or direct Claude CLI fallback), alongside
  Antigravity's native Gemini subagents. Use this skill whenever acting as an
  orchestrator across Gemini + Main + Sub, delegating tasks to Claude CLI,
  checking Claude account usage/limits, waiting for or steering Claude workers,
  or failing over a rate-limited worker between Main and Sub.
---

# Claude-Ember Tri-Account Orchestration Skill (Gemini + Main + Sub)

Use this skill to spawn, synchronize, steer, inspect, and fail over Claude Code workers across Nez's two Claude accounts (**Main** = `~/.claude-main`, **Sub** = `~/.claude`) while running your own **Gemini** subagents in Antigravity.

Every worker spawned through Ember appears **live in Shell's Ember window** so Nez can watch progress, view screenshots (`show_images`), monitor 5-hour/7-day usage bars, or type directly into any thread.

Helper CLI: [ember_ctl.py](./scripts/ember_ctl.py) (zero external dependencies; Python 3 stdlib).

## 1. Quick Preflight (Always Run First)

Check that Shell + Ember is online, both Claude accounts are signed in, and see current 5h/7d rate-limit headroom:

```powershell
python "<skill-dir>/scripts/ember_ctl.py" health
```

- If `ember.online` is `false`, start Shell automatically:
  ```powershell
  python "<skill-dir>/scripts/ember_ctl.py" launch-shell
  ```
- To get fresh rate-limit numbers before heavy work (costs 1 tiny Haiku probe per account):
  ```powershell
  python "<skill-dir>/scripts/ember_ctl.py" usage --refresh all --wait
  ```
- If an account shows `loggedIn: false`, ask Nez to sign that account in (never bypass auth).

## 2. Tri-Plan Orchestration Model (Gemini + Main + Sub)

Treat the three compute pools as parallel lanes:

1. **Gemini (Antigravity)**: Use `invoke_subagent` (`self` / `research` / `browser`) for architecture, synthesis, research, verification, and independent code streams.
2. **Claude Main (`--account main`)**: Dedicated Claude Pro pool (`C:\Users\Nez\.claude-main`).
3. **Claude Sub (`--account sub`)**: Dedicated Claude Pro pool (`C:\Users\Nez\.claude`).
4. **Auto-routing (`--account auto`)**: Ember automatically picks the non-limited account with the lowest combined 5h/7d utilization and fewest active workers.

### Parallel Isolation Rule (Critical)
- **Never point two concurrent editing workers (Gemini, Main, or Sub) at the same working directory.**
- Create an isolated git worktree per parallel editing worker (e.g. `git worktree add .worktrees/<branch> -b <branch>`) and pass `--cwd <worktree-path>` to `spawn`.
- Read-only / audit / review workers may share the main repo folder.

## 3. Spawning & Syncing Claude Workers

### A. Check Plan Items First (Projects with `PROGRESS.md`)
When working inside a project that has `PROGRESS.md` (such as `Make Alive`, `Ember`, `Shell`, or `Breeze`), check valid `S###` items and `F###` fixes first:

```powershell
python "<skill-dir>/scripts/ember_ctl.py" plan --cwd "C:\Users\Nez\Desktop\GitHub\Make Alive"
```

### B. Spawn a Worker
Pass the full self-contained brief (goal, exact file boundaries, verification command, and reminder to call `report_result`). For long prompts, write a file and use `--task-file`:

```powershell
# Tied to a PROGRESS.md item (or FIXES.md F###):
python "<skill-dir>/scripts/ember_ctl.py" spawn `
  --account auto `
  --cwd "C:\Users\Nez\Desktop\GitHub\Make Alive\.worktrees\my-task" `
  --item S115 `
  --title "Loot server RPC" `
  --model sonnet `
  --effort high `
  --task-file "brief.md"

# Ad-hoc / exploratory / audit task in a folder with PROGRESS.md:
python "<skill-dir>/scripts/ember_ctl.py" spawn `
  --account main `
  --cwd "C:\Users\Nez\Desktop\GitHub\Make Alive" `
  --unsorted `
  --title "UE5 GAS audit" `
  --model opus `
  --effort xhigh `
  --task "Audit unreal/Source/MakeAlive for replication blockers and call report_result."
```

`spawn` prints JSON containing `threadId`, `number`, `title`, `account`, `model`, `effort`, and `cwd`.

### C. Sync Without Polling (Recommended Pattern)
Launch `wait` with `run_command` (low `WaitMsBeforeAsync`, e.g. `500`–`2000`, and `NotificationTimeoutSeconds: 600`) so Antigravity backgrounds the wait and **wakes you up automatically** when all Claude workers settle — letting you do Gemini work in parallel with zero polling loops!

```powershell
python "<skill-dir>/scripts/ember_ctl.py" wait 12 13 --timeout 600
```

Or for a single synchronous spawn-and-wait call, append `--wait --timeout 600` to `spawn`.

## 4. Inspecting, Steering, and Failover

| Action | Command |
| :--- | :--- |
| List active threads | `python "<skill-dir>/scripts/ember_ctl.py" list --active` |
| Full thread status | `python "<skill-dir>/scripts/ember_ctl.py" status <id>` |
| Read `report_result` + last message | `python "<skill-dir>/scripts/ember_ctl.py" result <id>` |
| Read rendered conversation log | `python "<skill-dir>/scripts/ember_ctl.py" output <id> --lines 150` |
| Send follow-up / answer `blocked` | `python "<skill-dir>/scripts/ember_ctl.py" send <id> --message "..." [--model opus] [--effort high] [--resume] [--wait]` |
| Interrupt runaway turn (keeps session) | `python "<skill-dir>/scripts/ember_ctl.py" interrupt <id>` |
| **Account failover (`main` <-> `sub`)** | `python "<skill-dir>/scripts/ember_ctl.py" move <id>` |
| Change model/effort mid-session | `python "<skill-dir>/scripts/ember_ctl.py" config <id> --model opus --effort high` |
| Rename / refile thread | `python "<skill-dir>/scripts/ember_ctl.py" rename <id> "S116 New name"` |
| Stop process (resumable) / Resume | `python "<skill-dir>/scripts/ember_ctl.py" stop <id>` / `resume <id>` |
| Archive / Close completed thread | `python "<skill-dir>/scripts/ember_ctl.py" archive <id>` / `close <id>` |

### Automatic Rate-Limit Failover Procedure
If `wait` or `status` shows a thread entered `state: "limited"` (hit the 5-hour limit on `main` or `sub`):
1. Check `usage` to confirm the other account has headroom.
2. Run `python "<skill-dir>/scripts/ember_ctl.py" move <id>` — Ember copies the session transcript to the other account's config dir and resumes the exact conversation seamlessly!
3. Run `send <id> --message "Continue from where you left off and call report_result when done."` and `wait <id>`.

## 5. Headless Fallback (If Shell Cannot Be Started)

If Shell is closed and cannot be launched, run Claude CLI directly with proper environment sanitization (`CLAUDE_CONFIG_DIR` isolated per account):

```powershell
python "<skill-dir>/scripts/ember_ctl.py" direct `
  --account main `
  --cwd "C:\Users\Nez\Desktop\GitHub\Make Alive" `
  --model sonnet `
  --effort medium `
  --task "Your task here"
```

## 6. Verification Checklist for Orchestrators

Before reporting delegated work back to Nez:
1. Verify each worker reported `status: "done"` via `result <id>` (never trust a silent exit — inspect `output <id>` if `idle` or `ended` without a report).
2. Verify actual diffs/tests in the worker's worktree (`git status`, `git diff`, project tests) before merging into `main`.
3. Archive finished worker threads (`archive <id>`) to keep Ember's sidebar clean.
