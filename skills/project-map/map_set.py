"""Set one plan item's state on the project map: what an agent runs when it delivers.

    python map_set.py <id> <done|partial|running|todo|skipped> "<one-line note>" [--root <folder>]

Finds the project (the folder with map.json or project.toml, upwards from --root or here), checks
the id is in its plan, and writes the entry into the status file (map.json's `status`, default
`map_status.json` next to it). Ember's map reads that file and wins over thread states.
A part (`P202a`) is stored under its task (`P202`). Standard: skills/project-map/STANDARD.md.
"""
import json
import os
import pathlib
import re
import sys

STATES = ("done", "partial", "running", "todo", "skipped")


def project_root(start):
    for d in [start, *start.parents]:
        if (d / "map.json").is_file() or (d / "project.toml").is_file():
            return d
    sys.exit(f"map: no map.json or project.toml in {start} or above")


def plan_text(root, cfg):
    name = cfg.get("plan")
    if not name:
        toml = (root / "project.toml").read_text("utf-8") if (root / "project.toml").is_file() else ""
        m = re.search(r'^\s*progress\s*=\s*"([^"]+)"', toml, re.M)
        name = m.group(1) if m else "PROGRESS.md"
    try:
        return (root / name).read_text("utf-8-sig")
    except OSError as e:
        sys.exit(f"map: the plan can't be read: {e}")


def main(argv):
    args, root_arg = [], None
    it = iter(argv)
    for a in it:
        if a == "--root":
            root_arg = next(it, None)
        else:
            args.append(a)
    if len(args) < 2:
        sys.exit(__doc__)
    item, state, note = args[0], args[1], " ".join(args[2:])
    if state not in STATES:
        sys.exit(f"map: {state}: use one of {', '.join(STATES)}")
    m = re.fullmatch(r"([A-Z]\d{3})[a-z]?", item)
    if not m:
        sys.exit(f"map: {item}: an item id is a capital letter and three digits (P202), a part P202a counts as P202")
    item = m.group(1)
    root = project_root(pathlib.Path(root_arg or os.getcwd()).resolve())
    cfg = json.loads((root / "map.json").read_text("utf-8-sig")) if (root / "map.json").is_file() else {}
    if not re.search(rf"(?<![A-Za-z0-9]){item}(?!\d)", plan_text(root, cfg)):
        sys.exit(f"map: {item} is not in the plan: add its entry under the right phase first")
    file = root / cfg.get("status", "map_status.json")
    try:
        got = json.loads(file.read_text("utf-8-sig")) if file.is_file() else {}
    except ValueError:
        got = {}
    got[item] = [state, note]
    file.parent.mkdir(parents=True, exist_ok=True)
    tmp = file.with_name(file.name + ".tmp")          # written whole, then swapped in: a reader never sees half
    tmp.write_text(json.dumps(dict(sorted(got.items())), indent=1, ensure_ascii=False) + "\n", "utf-8", newline="\n")
    os.replace(tmp, file)
    print(f"map: {item} {state}")


if __name__ == "__main__":
    main(sys.argv[1:])
