#!/usr/bin/env python3
"""
ember_ctl.py — Full-control CLI bridge for Antigravity (Gemini) orchestrators
to spawn, synchronize, steer, failover, and inspect Claude Code worker threads
across both Claude accounts (`main` and `sub`) via Shell + Ember's local MCP
front door (with a direct Claude CLI fallback when Shell is closed).

Zero external dependencies (Python 3 standard library only).
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

# Ensure UTF-8 stdout/stderr on Windows PowerShell.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
if hasattr(sys.stderr, "reconfigure"):
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")


def tandem_data_dir() -> Path:
    override = os.environ.get("TANDEM_DATA_DIR")
    if override:
        return Path(override)
    appdata = os.environ.get("APPDATA")
    if appdata:
        return Path(appdata) / "Tandem"
    return Path.home() / "AppData" / "Roaming" / "Tandem"


def load_json(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text(encoding="utf-8"))


def load_external() -> dict[str, Any]:
    path = tandem_data_dir() / "external.json"
    if not path.is_file():
        raise RuntimeError(
            f"Ember front door config not found at {path}. "
            "Start Shell first (`python ember_ctl.py launch-shell`) or use `direct` mode."
        )
    return load_json(path)


def load_settings() -> dict[str, Any]:
    path = tandem_data_dir() / "settings.json"
    if path.is_file():
        return load_json(path)
    return {
        "accounts": [
            {"id": "main", "label": "Main", "configDir": str(Path.home() / ".claude-main")},
            {"id": "sub", "label": "Sub", "configDir": None},
        ],
        "claudePath": str(Path.home() / ".local" / "bin" / "claude.exe"),
        "skipPermissions": True,
    }


def mcp_rpc(method: str, params: dict[str, Any] | None = None, timeout: float = 30.0) -> dict[str, Any]:
    ext = load_external()
    payload = json.dumps(
        {"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}},
        ensure_ascii=False,
    ).encode("utf-8")
    req = urllib.request.Request(
        ext["url"],
        data=payload,
        headers={
            "Authorization": f"Bearer {ext['key']}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return json.loads(resp.read().decode("utf-8"))
    except urllib.error.URLError as exc:
        raise RuntimeError(
            f"Cannot reach Ember MCP server at {ext['url']} (pid {ext.get('pid')}): {exc}. "
            "Is Shell running? Try `python ember_ctl.py launch-shell`."
        ) from exc


def mcp_call(name: str, arguments: dict[str, Any] | None = None, timeout: float = 30.0) -> Any:
    res = mcp_rpc("tools/call", {"name": name, "arguments": arguments or {}}, timeout=timeout)
    if "error" in res:
        raise RuntimeError(f"MCP RPC error calling {name}: {res['error']}")
    result = res.get("result", {})
    content = result.get("content", [])
    text = content[0].get("text", "") if content else ""
    if result.get("isError"):
        if "unknown tool" in text.lower():
            raise RuntimeError(
                f"Ember rejected `{name}` ({text}). The running Shell instance likely needs a restart "
                "to load the newly installed Ember package."
            )
        raise RuntimeError(text or f"Tool {name} failed")
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        return text


def claude_env(account_id: str, settings: dict[str, Any]) -> dict[str, str]:
    accounts = {a["id"]: a for a in settings.get("accounts", [])}
    if account_id not in accounts:
        raise RuntimeError(f"Unknown account '{account_id}'. Configured: {', '.join(accounts.keys())}")
    acc = accounts[account_id]
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.upper().startswith("CLAUDE") and k.upper() not in ("TRACEPARENT", "TRACESTATE")
    }
    cfg = acc.get("configDir")
    if cfg:
        Path(cfg).mkdir(parents=True, exist_ok=True)
        env["CLAUDE_CONFIG_DIR"] = cfg
    return env


def claude_path(settings: dict[str, Any]) -> str:
    p = settings.get("claudePath")
    if p and Path(p).is_file():
        return p
    local = Path.home() / ".local" / "bin" / "claude.exe"
    return str(local) if local.is_file() else "claude"


def read_text_arg(value: str | None, file_path: str | None, label: str) -> str:
    if file_path:
        return Path(file_path).read_text(encoding="utf-8")
    if value is not None:
        return value
    raise RuntimeError(f"Either --{label} or --{label}-file is required.")


def print_out(data: Any) -> None:
    if isinstance(data, str):
        print(data)
    else:
        print(json.dumps(data, indent=2, ensure_ascii=False))


# --- Commands -----------------------------------------------------------------


def cmd_health(_args: argparse.Namespace) -> int:
    settings = load_settings()
    cli = claude_path(settings)
    report: dict[str, Any] = {"claudePath": cli, "ember": {}, "accounts": {}}

    # Claude version
    try:
        v = subprocess.run([cli, "--version"], capture_output=True, text=True, timeout=10)
        report["claudeVersion"] = (v.stdout or v.stderr).strip()
    except Exception as exc:
        report["claudeVersionError"] = str(exc)

    # Auth check per account
    for acc in settings.get("accounts", []):
        aid = acc["id"]
        try:
            proc = subprocess.run(
                [cli, "auth", "status"],
                env=claude_env(aid, settings),
                capture_output=True,
                text=True,
                timeout=15,
            )
            raw = (proc.stdout or proc.stderr).strip()
            try:
                parsed = json.loads(raw)
                report["accounts"][aid] = {
                    "label": acc.get("label", aid),
                    "configDir": acc.get("configDir") or str(Path.home() / ".claude"),
                    "loggedIn": parsed.get("loggedIn", False),
                    "email": parsed.get("email"),
                    "planTier": parsed.get("planTier") or parsed.get("subscriptionType"),
                    "loginExpiresAt": parsed.get("loginExpiresAt"),
                }
            except json.JSONDecodeError:
                report["accounts"][aid] = {"raw": raw, "returncode": proc.returncode}
        except Exception as exc:
            report["accounts"][aid] = {"error": str(exc)}

    # Ember MCP status
    try:
        ext = load_external()
        tools_res = mcp_rpc("tools/list", {}, timeout=5.0)
        tools = [t["name"] for t in tools_res.get("result", {}).get("tools", [])]
        report["ember"] = {
            "online": True,
            "url": ext["url"],
            "pid": ext.get("pid"),
            "toolCount": len(tools),
            "fullControlReady": all(
                t in tools
                for t in ("account_usage", "wait_for_threads", "move_thread", "stop_thread", "list_plan_items")
            ),
            "tools": tools,
        }
        if "account_usage" in tools:
            report["usage"] = mcp_call("account_usage", {}, timeout=10.0)
    except Exception as exc:
        report["ember"] = {"online": False, "error": str(exc)}

    print_out(report)
    return 0


def cmd_launch_shell(args: argparse.Namespace) -> int:
    # Already online?
    try:
        mcp_rpc("ping", {}, timeout=2.0)
        ext = load_external()
        print_out({"status": "already_running", "url": ext["url"], "pid": ext.get("pid")})
        return 0
    except Exception:
        pass

    localappdata = os.environ.get("LOCALAPPDATA") or str(Path.home() / "AppData" / "Local")
    exe = Path(localappdata) / "Shell" / "tandem.exe"
    if not exe.is_file():
        raise RuntimeError(f"Shell executable not found at {exe}.")

    if os.name == "nt":
        # Spawn via WMI Win32_Process.Create so Shell lives outside any calling job object / terminal.
        ps_cmd = (
            "Invoke-CimMethod -ClassName Win32_Process -MethodName Create "
            f"-Arguments @{{ CommandLine = '\"{exe}\"' }} | Out-Null"
        )
        res = subprocess.run(
            ["powershell", "-NoProfile", "-Command", ps_cmd],
            capture_output=True,
            text=True,
        )
        if res.returncode != 0:
            creationflags = 0x00000008 | 0x00000200 | 0x01000000  # DETACHED | NEW_GROUP | BREAKAWAY
            subprocess.Popen([str(exe)], creationflags=creationflags, close_fds=True)
    else:
        subprocess.Popen([str(exe)], start_new_session=True, close_fds=True)

    deadline = time.time() + args.wait_seconds
    while time.time() < deadline:
        time.sleep(0.5)
        try:
            mcp_rpc("ping", {}, timeout=2.0)
            ext = load_external()
            print_out({"status": "started", "url": ext["url"], "pid": ext.get("pid")})
            return 0
        except Exception:
            continue
    raise RuntimeError(f"Launched {exe}, but Ember did not respond within {args.wait_seconds}s.")


def cmd_usage(args: argparse.Namespace) -> int:
    params: dict[str, Any] = {}
    if args.refresh:
        params["refresh"] = args.refresh
    data = mcp_call("account_usage", params, timeout=15.0)
    if args.refresh and args.wait:
        deadline = time.time() + 60
        while isinstance(data, dict) and data.get("refreshing") and time.time() < deadline:
            time.sleep(2.0)
            data = mcp_call("account_usage", {}, timeout=15.0)
    print_out(data)
    return 0


def cmd_plan(args: argparse.Namespace) -> int:
    params: dict[str, Any] = {}
    if args.cwd:
        params["cwd"] = str(Path(args.cwd).resolve())
    print_out(mcp_call("list_plan_items", params, timeout=15.0))
    return 0


def cmd_list(args: argparse.Namespace) -> int:
    threads = mcp_call("list_threads", {}, timeout=15.0)
    if isinstance(threads, list):
        if args.project:
            needle = args.project.lower()
            threads = [
                t for t in threads
                if needle in (t.get("project") or "").lower() or needle in (t.get("cwd") or "").lower()
            ]
        if args.active:
            threads = [t for t in threads if t.get("state") in ("working", "waiting", "idle")]
        if not args.json:
            if not threads:
                print("(no matching threads)")
                return 0
            for t in threads:
                rep = t.get("report") or {}
                rep_s = f" | report={rep.get('status')}" if rep else ""
                print(
                    f"id={t['id']:>3}  #{t['number']:<3}  [{t['account']:<4}]  "
                    f"{t['state']:<8}  {t.get('model') or '-':<7}/{t.get('effort') or '-':<6}  "
                    f"{t['title']}{rep_s}"
                )
            return 0
    print_out(threads)
    return 0


def cmd_status(args: argparse.Namespace) -> int:
    print_out(mcp_call("thread_status", {"thread_id": args.thread_id}, timeout=15.0))
    return 0


def cmd_spawn(args: argparse.Namespace) -> int:
    task = read_text_arg(args.task, args.task_file, "task")
    params: dict[str, Any] = {
        "task": task,
        "account": args.account,
    }
    if args.cwd:
        params["cwd"] = str(Path(args.cwd).resolve())
    if args.item:
        params["item"] = args.item
    if args.unsorted:
        params["allow_unsorted"] = True
    if args.title:
        params["title"] = args.title
    if args.model:
        params["model"] = args.model
    if args.effort:
        params["effort"] = args.effort

    spawned = mcp_call("spawn_thread", params, timeout=30.0)
    if not args.wait:
        print_out(spawned)
        return 0

    tid = spawned["threadId"] if isinstance(spawned, dict) else None
    if tid is None:
        print_out(spawned)
        return 0

    waited = mcp_call(
        "wait_for_threads",
        {"thread_ids": [tid], "timeout_seconds": args.timeout},
        timeout=args.timeout + 30.0,
    )
    res = mcp_call("get_thread_result", {"thread_id": tid}, timeout=15.0)
    print_out({"spawned": spawned, "wait": waited, "result": res})
    return 0


def cmd_wait(args: argparse.Namespace) -> int:
    waited = mcp_call(
        "wait_for_threads",
        {"thread_ids": args.thread_ids, "timeout_seconds": args.timeout},
        timeout=args.timeout + 30.0,
    )
    print_out(waited)
    return 0


def cmd_send(args: argparse.Namespace) -> int:
    msg = read_text_arg(args.message, args.message_file, "message")
    params: dict[str, Any] = {"thread_id": args.thread_id, "message": msg}
    if args.model:
        params["model"] = args.model
    if args.effort:
        params["effort"] = args.effort
    if args.resume:
        params["resume"] = True
    out = mcp_call("send_to_thread", params, timeout=30.0)
    if not args.wait:
        print_out(out)
        return 0
    waited = mcp_call(
        "wait_for_threads",
        {"thread_ids": [args.thread_id], "timeout_seconds": args.timeout},
        timeout=args.timeout + 30.0,
    )
    res = mcp_call("get_thread_result", {"thread_id": args.thread_id}, timeout=15.0)
    print_out({"sent": out, "wait": waited, "result": res})
    return 0


def cmd_result(args: argparse.Namespace) -> int:
    print_out(mcp_call("get_thread_result", {"thread_id": args.thread_id}, timeout=15.0))
    return 0


def cmd_output(args: argparse.Namespace) -> int:
    print_out(mcp_call("read_thread_output", {"thread_id": args.thread_id, "lines": args.lines}, timeout=15.0))
    return 0


def cmd_interrupt(args: argparse.Namespace) -> int:
    print_out(mcp_call("interrupt_thread", {"thread_id": args.thread_id}, timeout=15.0))
    return 0


def cmd_stop(args: argparse.Namespace) -> int:
    print_out(mcp_call("stop_thread", {"thread_id": args.thread_id}, timeout=15.0))
    return 0


def cmd_resume(args: argparse.Namespace) -> int:
    print_out(mcp_call("resume_thread", {"thread_id": args.thread_id}, timeout=20.0))
    return 0


def cmd_move(args: argparse.Namespace) -> int:
    print_out(mcp_call("move_thread", {"thread_id": args.thread_id}, timeout=30.0))
    return 0


def cmd_config(args: argparse.Namespace) -> int:
    params: dict[str, Any] = {"thread_id": args.thread_id}
    if args.model:
        params["model"] = args.model
    if args.effort:
        params["effort"] = args.effort
    print_out(mcp_call("set_thread_config", params, timeout=15.0))
    return 0


def cmd_rename(args: argparse.Namespace) -> int:
    print_out(mcp_call("rename_thread", {"thread_id": args.thread_id, "title": args.title}, timeout=15.0))
    return 0


def cmd_archive(args: argparse.Namespace) -> int:
    print_out(mcp_call("archive_thread", {"thread_id": args.thread_id, "archived": not args.unarchive}, timeout=15.0))
    return 0


def cmd_close(args: argparse.Namespace) -> int:
    print_out(mcp_call("close_thread", {"thread_id": args.thread_id}, timeout=15.0))
    return 0


def cmd_direct(args: argparse.Namespace) -> int:
    """Headless direct Claude CLI fallback (when Shell+Ember is not running)."""
    settings = load_settings()
    cli = claude_path(settings)
    env = claude_env(args.account, settings)
    task = read_text_arg(args.task, args.task_file, "task")
    cwd = str(Path(args.cwd).resolve()) if args.cwd else os.getcwd()

    cmd = [cli, "-p", "--output-format", "json"]
    if settings.get("skipPermissions", True):
        cmd.append("--dangerously-skip-permissions")
    if args.model:
        cmd.extend(["--model", args.model])
    if args.effort:
        cmd.extend(["--effort", args.effort])
    if args.resume:
        cmd.extend(["--resume", args.resume])
    elif args.session_id:
        cmd.extend(["--session-id", args.session_id])

    proc = subprocess.run(cmd, input=task, env=env, cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.stdout.strip():
        print(proc.stdout.strip())
    if proc.stderr.strip() and proc.returncode != 0:
        print(proc.stderr.strip(), file=sys.stderr)
    return proc.returncode


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Control Shell + Ember Claude Code worker threads.")
    sub = p.add_subparsers(dest="cmd", required=True)

    sub.add_parser("health", help="Check Shell+Ember connectivity, Claude CLI version, and Main/Sub auth.").set_defaults(fn=cmd_health)

    ls = sub.add_parser("launch-shell", help="Launch Shell (Ember) if not running and wait until ready.")
    ls.add_argument("--wait-seconds", type=int, default=20)
    ls.set_defaults(fn=cmd_launch_shell)

    u = sub.add_parser("usage", help="Show 5h/7d rate limits, usage, and recommended account.")
    u.add_argument("--refresh", choices=["main", "sub", "all"], help="Trigger a fresh limit probe.")
    u.add_argument("--wait", action="store_true", help="Wait for refresh probe to finish.")
    u.set_defaults(fn=cmd_usage)

    pl = sub.add_parser("plan", help="List PROGRESS.md items (S###) and FIXES.md fixes (F###).")
    pl.add_argument("--cwd", help="Project folder.")
    pl.set_defaults(fn=cmd_plan)

    li = sub.add_parser("list", help="List Ember threads.")
    li.add_argument("--project", help="Filter by project/cwd substring.")
    li.add_argument("--active", action="store_true", help="Only working/waiting/idle threads.")
    li.add_argument("--json", action="store_true", help="Emit full raw JSON.")
    li.set_defaults(fn=cmd_list)

    st = sub.add_parser("status", help="Inspect one thread's status.")
    st.add_argument("thread_id", type=int)
    st.set_defaults(fn=cmd_status)

    sp = sub.add_parser("spawn", help="Spawn a synced Claude worker thread in Ember.")
    sp.add_argument("--account", required=True, choices=["main", "sub", "auto"])
    sp.add_argument("--cwd", required=True, help="Working directory (use isolated git worktree for parallel edits).")
    sp.add_argument("--item", help="Plan item (S###) or fix (F###).")
    sp.add_argument("--unsorted", action="store_true", help="Allow spawning without a plan item in a folder with PROGRESS.md.")
    sp.add_argument("--title", help="Short thread title (<= 4 words when paired with an item).")
    sp.add_argument("--model", help="opus, sonnet, haiku, or full model name.")
    sp.add_argument("--effort", choices=["low", "medium", "high", "xhigh", "max"])
    sp.add_argument("--task", help="Prompt text.")
    sp.add_argument("--task-file", help="Path to a markdown/text file containing the prompt.")
    sp.add_argument("--wait", action="store_true", help="Block until the worker settles and return its report.")
    sp.add_argument("--timeout", type=int, default=600, help="Wait timeout in seconds (default 600).")
    sp.set_defaults(fn=cmd_spawn)

    wa = sub.add_parser("wait", help="Wait synchronously until one or more threads settle.")
    wa.add_argument("thread_ids", type=int, nargs="+")
    wa.add_argument("--timeout", type=int, default=600)
    wa.set_defaults(fn=cmd_wait)

    se = sub.add_parser("send", help="Send a follow-up message to a thread.")
    se.add_argument("thread_id", type=int)
    se.add_argument("--message", help="Message text.")
    se.add_argument("--message-file", help="Path to file with message text.")
    se.add_argument("--model", help="Switch model before sending.")
    se.add_argument("--effort", choices=["low", "medium", "high", "xhigh", "max"])
    se.add_argument("--resume", action="store_true", help="Auto-resume thread if ended.")
    se.add_argument("--wait", action="store_true", help="Wait until the thread settles again.")
    se.add_argument("--timeout", type=int, default=600)
    se.set_defaults(fn=cmd_send)

    re_p = sub.add_parser("result", help="Read a thread's structured report_result and last message.")
    re_p.add_argument("thread_id", type=int)
    re_p.set_defaults(fn=cmd_result)

    ou = sub.add_parser("output", help="Read rendered conversation transcript lines.")
    ou.add_argument("thread_id", type=int)
    ou.add_argument("--lines", type=int, default=120)
    ou.set_defaults(fn=cmd_output)

    it = sub.add_parser("interrupt", help="Interrupt a running thread's current turn.")
    it.add_argument("thread_id", type=int)
    it.set_defaults(fn=cmd_interrupt)

    so = sub.add_parser("stop", help="Stop a thread's process (keeps it resumable).")
    so.add_argument("thread_id", type=int)
    so.set_defaults(fn=cmd_stop)

    rs = sub.add_parser("resume", help="Resume an ended/archived thread.")
    rs.add_argument("thread_id", type=int)
    rs.set_defaults(fn=cmd_resume)

    mv = sub.add_parser("move", help="Move a thread to the other account (main <-> sub) with transcript.")
    mv.add_argument("thread_id", type=int)
    mv.set_defaults(fn=cmd_move)

    cf = sub.add_parser("config", help="Switch model and/or effort on a thread.")
    cf.add_argument("thread_id", type=int)
    cf.add_argument("--model")
    cf.add_argument("--effort", choices=["low", "medium", "high", "xhigh", "max"])
    cf.set_defaults(fn=cmd_config)

    rn = sub.add_parser("rename", help="Rename or refile a thread.")
    rn.add_argument("thread_id", type=int)
    rn.add_argument("title")
    rn.set_defaults(fn=cmd_rename)

    ar = sub.add_parser("archive", help="Archive or unarchive a thread.")
    ar.add_argument("thread_id", type=int)
    ar.add_argument("--unarchive", action="store_true")
    ar.set_defaults(fn=cmd_archive)

    cl = sub.add_parser("close", help="Stop and remove a thread from Ember.")
    cl.add_argument("thread_id", type=int)
    cl.set_defaults(fn=cmd_close)

    dr = sub.add_parser("direct", help="Fallback: invoke claude.exe directly without Shell/Ember.")
    dr.add_argument("--account", required=True, choices=["main", "sub"])
    dr.add_argument("--cwd", required=True)
    dr.add_argument("--model")
    dr.add_argument("--effort", choices=["low", "medium", "high", "xhigh", "max"])
    dr.add_argument("--session-id")
    dr.add_argument("--resume")
    dr.add_argument("--task")
    dr.add_argument("--task-file")
    dr.set_defaults(fn=cmd_direct)

    return p


def main() -> int:
    parser = build_parser()
    args = parser.parse_args()
    try:
        return args.fn(args)
    except Exception as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
