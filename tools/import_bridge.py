"""Hands the phone's old conversations (the Python bridge's journal) to Ember, which takes them in at
its next start (core/src/import.rs). Only reads the bridge's database.

python -I tools/import_bridge.py [--from <AntigravityRemote>] [--data <Tandem>]
"""
import argparse, json, os, sqlite3, sys
from pathlib import Path

roaming = Path(os.environ["APPDATA"])
a = argparse.ArgumentParser()
a.add_argument("--from", dest="source", type=Path, default=roaming / "AntigravityRemote")
a.add_argument("--data", type=Path, default=roaming / "Tandem")
a.add_argument("--home", type=Path, default=Path(__file__).resolve().parents[1], help="the folder of the chats that name no project (the bridge's own default)")
a = a.parse_args()

out = a.data / "import"
if (out / "bridge.done").exists():
    sys.exit("The phone's old chats were handed over before.")
if not (a.source / "jobs.sqlite3").is_file():
    sys.exit("No old bridge here: nothing to bring over.")
db = sqlite3.connect(f"file:{(a.source / 'jobs.sqlite3').as_posix()}?mode=ro", uri=True)
seats = {r[0]: r[1:] for r in db.execute("SELECT role, choice, effort FROM seats")}
chats = {}
for role, kind, body, picture in db.execute("SELECT role, kind, body, picture IS NOT NULL FROM journal WHERE kind NOT IN ('legacy', 'pending') ORDER BY id"):
    body = (body or "").strip()
    if picture:
        body = f"{body}\n(a picture was sent with this)".strip()
    if body:
        chats.setdefault(role, []).append({"kind": kind, "text": body})
out.mkdir(parents=True, exist_ok=True)
for n, (role, messages) in enumerate(sorted(chats.items()), 1):
    name, _, folder = role.partition("|")
    # The bridge kept folders in small letters: as they are on disk.
    cwd = Path(folder).resolve() if folder else a.home
    if folder and not cwd.is_dir():
        print(f"{cwd} is gone: its chat is left where it is")
        continue
    choice, effort = seats.get(role, ("", ""))
    model = choice if choice in ("opus", "sonnet", "haiku", "fable") else None
    chat = {"role": "orchestrator" if name == "Orchestration" else "evaluator", "cwd": str(cwd), "model": model, "effort": effort or None, "account": "sub", "messages": messages}
    (out / f"bridge-{n}.json").write_text(json.dumps(chat, ensure_ascii=False), encoding="utf-8")
    print(f"{name}, {cwd.name}: {len(messages)} messages")
(out / "bridge.done").write_text("", encoding="utf-8")
