"""Keep every project's instructions in one place: AGENTS.md.

AGENTS.md = preamble.lf (CRLF on disk) + the project part. The project part starts at the
second line that begins with "# " (the first one is the preamble's own title).
CLAUDE.md and GEMINI.md are only the pointer below, so Claude Code and Gemini load AGENTS.md through its import.
  python -I sync.py           write the preamble into every AGENTS.md and the pointer into every CLAUDE.md and GEMINI.md
  python -I sync.py --check   only compare; exit 1 on any difference
  --accept-loss NAME          let the pointer replace a CLAUDE.md or GEMINI.md whose own part differs from AGENTS.md's
                              (merge it into AGENTS.md first; NAME is the project's name in projects.txt)
A project with no AGENTS.md yet gets one from its CLAUDE.md's project part.
"""
import os, sys

here = os.path.dirname(os.path.abspath(__file__))
pre = open(os.path.join(here, "preamble.lf"), encoding="utf-8", newline="").read().replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8")
POINTER = b"Instructions unified under AGENTS.md.\r\n@AGENTS.md\r\n"

def split(raw):
    """(preamble bytes, project bytes) of an existing file."""
    pos, seen = 0, 0
    for line in raw.splitlines(keepends=True):
        if line.startswith(b"# "):
            seen += 1
            if seen == 2:
                return raw[:pos], raw[pos:]
        pos += len(line)
    return raw, b""

def read(path):
    return open(path, "rb").read() if os.path.exists(path) else None

check = "--check" in sys.argv
accept = {sys.argv[i + 1] for i, a in enumerate(sys.argv) if a == "--accept-loss" and i + 1 < len(sys.argv)}
bad = 0
for row in open(os.path.join(here, "projects.txt"), encoding="utf-8").read().splitlines():
    if not row.strip():
        continue
    name, folder = row.split("|")
    agents_path, claude_path = os.path.join(folder, "AGENTS.md"), os.path.join(folder, "CLAUDE.md")
    gemini_path = os.path.join(folder, "GEMINI.md")
    agents, claude = read(agents_path), read(claude_path)

    # AGENTS.md: the preamble, then the project part
    if agents is None:
        if claude is None or claude == POINTER:
            print("MISSING", agents_path, "(and no CLAUDE.md to take it from)"); bad = 1; continue
        if check:
            print("MISSING", agents_path); bad = 1; continue
        agents = claude  # first run: CLAUDE.md's project part becomes AGENTS.md's
        old, rest = split(agents)
        open(agents_path, "wb").write(pre + rest)
        print("created", agents_path)
        agents = pre + rest
    else:
        old, rest = split(agents)
        if old == pre:
            print("same   ", agents_path)
        elif check:
            print("DIFFERS", agents_path); bad = 1
        else:
            agents = pre + rest
            open(agents_path, "wb").write(agents)
            print("written", agents_path)

    # CLAUDE.md and GEMINI.md: exactly the pointer
    for pointer_path in (claude_path, gemini_path):
        current = read(pointer_path)
        if current == POINTER:
            print("same   ", pointer_path); continue
        if check:
            print("DIFFERS", pointer_path); bad = 1; continue
        if current is not None:
            a_rest = split(read(agents_path))[1]
            c_rest = split(current)[1]
            if c_rest.strip() != a_rest.strip() and name not in accept:
                print("KEPT   ", pointer_path, "(its own part differs from AGENTS.md: merge it, then --accept-loss", name + ")"); bad = 1; continue
        open(pointer_path, "wb").write(POINTER)
        print("written", pointer_path)
sys.exit(bad)
