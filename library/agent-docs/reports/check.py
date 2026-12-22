"""Check reports against SPEC.md (next to this file).

  python -I check.py <project>\\reports             every report in the folder, and the folder itself
  python -I check.py <report.md> ...                 the files named
  python -I check.py --plain <report.md> [<out.md>]  write a copy whose carousels are plain pictures
Prints ok / FAIL per file with the line of each problem; exit 1 on any problem.
"""
import json, os, re, sys, tempfile, urllib.parse

DATE = re.compile(r"^\*(\d{4}-\d{2}-\d{2}) · \S.*\*$")
IMAGE = re.compile(r"!\[([^\]]*)\]\(([^)]*)\)")
ONE_IMAGE = re.compile(r"^!\[[^\]]*\]\([^)]*\)$")
HEADING = re.compile(r"^(#{1,6})\s+(\S.*)$")
FENCE = re.compile(r"^(`{3,})\s*(\S*)\s*$")
LISTED = re.compile(r"^- \*\*(.+?)\*\* · (\d{4}-\d{2}-\d{2})(?: — \S.*)?$")
SLIDE = "<!-- slide -->"
OWN = "Usage"  # a broad report's own last section, not a merged one


def slug(name):
    return re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")


def title_problems(name, what="title"):
    out = []
    if len(name.split()) > 4 or len(name) > 40:
        out.append(f"{what} '{name}' is longer than 4 words / 40 characters")
    if re.search(r"[`\[\](){}:—–]| - ", name):
        out.append(f"{what} '{name}' has code, brackets, ':' or a dash-subtitle (put those in the lead)")
    return out


def picture_file(path, folder):
    """The file a relative picture path names, or (None, problem)."""
    if "\\" in path or " " in path:
        return None, f"picture path has a raw space or a backslash (spaces are %20): {path}"
    if re.match(r"^(/|[A-Za-z]:|[A-Za-z][A-Za-z0-9+.-]*:)", path):
        return None, f"picture path must be relative, images/<folder>/<name>, never absolute: {path}"
    parts = path.split("/")
    if len(parts) != 3 or parts[0] != "images" or any(p in ("", ".", "..") for p in parts):
        return None, f"picture path must be images/<folder>/<name> (copy the picture there first): {path}"
    return os.path.join(folder, *(urllib.parse.unquote(p) for p in parts)), None


def picture_problems(caption, path, folder, own, cited=None):
    """own: the report's picture folder, its file name without .md; it cites pictures there only."""
    if not caption.strip():
        return ["picture without a caption"]
    file, problem = picture_file(path, folder)
    if problem:
        return [problem]
    out = []
    if urllib.parse.unquote(path.split("/")[1]) != own:
        out.append(f"picture outside the report's own folder images/{own}/ (a merge moves pictures "
                   f"into the receiving report's folder and rewrites the path): {path}")
    if not os.path.isfile(file):
        out.append(f"picture missing on disk: {path}")
    elif cited is not None:
        cited.add(os.path.normcase(os.path.abspath(file)))
    return out


def carousel_problems(lines):
    """lines: [(number, text)] inside one carousel fence."""
    seq = [t.strip() for _, t in lines if t.strip()]
    bad = [t for t in seq if t != SLIDE and not ONE_IMAGE.match(t)]
    if bad:
        return [f"carousel holds something other than pictures and {SLIDE}: {bad[0][:60]}"]
    pics = [t for t in seq if t != SLIDE]
    if len(pics) < 2:
        return ["carousel with fewer than 2 pictures (one picture goes on its own line)"]
    if seq != [x for p in pics for x in (p, SLIDE)][:-1]:
        return [f"carousel pictures must be separated by one {SLIDE} line each"]
    return []


def outside_fences(lines):
    """(number, line) of every line that is not inside a fence nor a fence line."""
    fence = None
    for n, line in enumerate(lines, 1):
        m = FENCE.match(line.strip())
        if fence:
            if m and not m.group(2) and len(m.group(1)) >= len(fence):
                fence = None
            continue
        if m:
            fence = m.group(1)
            continue
        yield n, line


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read().lstrip("﻿").split("\n")


def scan(path, cited=None):
    """(problems as 'line N: …', the report's names: its # title and its ## headings)."""
    lines = read(path)
    folder = os.path.dirname(os.path.abspath(path))
    own = os.path.splitext(os.path.basename(path))[0]
    out, names = [], []

    def bad(n, msg):
        out.append(f"line {n}: {msg}")

    if os.path.basename(folder) != "reports":
        bad(1, "a report lives in the project's reports\\ folder")
    if ".worktrees" in folder.replace("\\", "/").split("/"):
        bad(1, "a report lives in the main project folder, never in a worktree")

    top = None
    first = re.match(r"^# (.+)$", lines[0]) if lines else None
    if not first:
        bad(1, "the first line must be '# Short name'")
    else:
        name = first.group(1).strip()
        names.append(name)
        for p in title_problems(name):
            bad(1, p)
        if os.path.basename(path) != slug(name) + ".md":
            bad(1, f"file name should be {slug(name)}.md for '# {name}'")
        d = DATE.match(lines[2].strip()) if len(lines) > 2 and not lines[1].strip() else None
        if not d:
            bad(3, "the third line must be the date line, like *2026-12-19 · #169 sub*")
        else:
            top = d.group(1)

    heads = [(n, len(h.group(1)), h.group(2).strip()) for n, l in outside_fences(lines) for h in [HEADING.match(l)] if h]
    broad = any(level == 3 for _, level, _ in heads)

    # every ## has its own date line; the top one is the newest; ## names are short and never twice
    sections, seen = [], {}
    for n, level, name in heads:
        if level == 1 and n != 1:
            bad(n, "more than one # heading (a merged report becomes a ## section)")
        elif level == 2:
            for p in title_problems(name, "## heading"):
                bad(n, p)
            if name in seen:
                bad(n, f"## '{name}' twice (line {seen[name]}): the newer gets a word that tells them apart")
            seen[name] = n
            nxt = next((i for i in range(n, len(lines)) if lines[i].strip()), None)
            d = DATE.match(lines[nxt].strip()) if nxt is not None else None
            if not d:
                bad(n, f"## '{name}' needs its own date line under it, like *2026-12-19 · #169 sub*")
            sections.append((n, name, d.group(1) if d else None))
            names.append(name)
        elif level == 3 and not sections:
            bad(n, "### before any ## (### only belongs inside a merged ## section)")
        elif level >= 4:
            bad(n, "#### heading: reports go at most to ### (a nested merge moves ## sections as they are)")
    dated = [s for s in sections if s[2]]
    if top and any(d > top for _, _, d in dated):
        bad(3, f"the top date line must be the newest date in the file ({max(d for _, _, d in dated)})")

    # a broad report: sections newest first, and its lead lists them
    merged = [s for s in sections if s[1] != OWN]
    if broad:
        for (n, name, d), (_, _, before) in zip(merged[1:], merged):
            if d and before and d > before:
                bad(n, f"## '{name}' ({d}) is newer than the section above it: newest on top")
    first_h2 = sections[0][0] if sections else len(lines) + 1
    listed = [(n, m.group(1), m.group(2)) for n, l in outside_fences(lines[:first_h2 - 1]) for m in [LISTED.match(l.strip())] if m]
    if broad or listed:
        want = [(name, d) for _, name, d in merged]
        got = [(name, d) for _, name, d in listed]
        if got != want:
            bad(listed[0][0] if listed else 3, "the broad lead's section list must name every ## in order, with its date: "
                + "; ".join(f"- **{name}** · {d} — verdict" for name, d in want))

    # pictures and carousels; each carousel has a picture above it in its report (single) or section (broad)
    fence, carousel, hero = None, None, False
    for n, line in enumerate(lines, 1):
        m = FENCE.match(line.strip())
        if fence:
            if m and not m.group(2) and len(m.group(1)) >= len(fence[0]):
                if carousel is not None:
                    out += [f"line {fence[1]}: {p}" for p in carousel_problems(carousel)]
                fence, carousel = None, None
            elif carousel is not None:
                carousel.append((n, line))
                for cap, src in IMAGE.findall(line):
                    for p in picture_problems(cap, src, folder, own, cited):
                        bad(n, p)
            continue
        if m:
            fence = (m.group(1), n)
            if m.group(2) == "carousel":
                carousel = []
                if len(m.group(1)) != 4:
                    bad(n, "a carousel opens with four backticks: ````carousel")
                if not hero:
                    bad(n, "a carousel needs a hero picture above it (a contact sheet): viewers without carousels show only that")
            continue
        if broad and line.startswith("## "):
            hero = False
        if "<img" in line.lower():
            bad(n, "pictures are written ![Caption](images/…), not <img>")
        for cap, src in IMAGE.findall(line):
            hero = True
            for p in picture_problems(cap, src, folder, own, cited):
                bad(n, p)
    if fence:
        kind = "carousel" if carousel is not None else "code fence"
        bad(fence[1], f"{kind} is never closed")
    return out, names


def check_file(path):
    """The problems of one report; [] when it follows SPEC.md."""
    return scan(path)[0]


def check_folder(folder):
    """{path: problems} for every report in a reports\\ folder and the folder's own files."""
    result, cited, names = {}, set(), {}
    for f in sorted(os.listdir(folder)):
        p = os.path.join(folder, f)
        if f.endswith(".md") and os.path.isfile(p):
            result[p], names[f[:-3]] = scan(p, cited)
    for f in sorted(os.listdir(folder)):
        p = os.path.join(folder, f)
        if os.path.isdir(p):
            if f != "images":
                result[p] = [f"only reports, their .json and images\\ go in reports\\: {f}\\"]
        elif f.endswith(".json") and not f.endswith(".md.metadata.json"):
            result[p] = json_problems(p, names.get(f[:-5]))
        elif not f.endswith(".md"):
            result[p] = [f"only reports, their .json and images\\ go in reports\\: {f}"]
    images = os.path.join(folder, "images")
    for root, _, files in os.walk(images):
        for f in sorted(files):
            p = os.path.join(root, f)
            if os.path.normcase(os.path.abspath(p)) not in cited:
                result[p] = ["no report cites this picture: delete it"]
    return result


def json_problems(path, names):
    if names is None:
        return [f"no report {os.path.basename(path)[:-5]}.md for this .json"]
    try:
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError) as e:
        return [f"not valid JSON: {e}"]
    if not isinstance(data, dict):
        return ["a report's .json is one object keyed by section names"]
    extra = [k for k in data if k not in names]
    return [f"key '{k}' is not the report's # name nor one of its ## names" for k in extra]


def plain_path(src, report_dir, out_dir):
    """src (relative to the report) as a path that works from out_dir."""
    file = os.path.abspath(os.path.join(report_dir, urllib.parse.unquote(src)))
    try:
        rel = os.path.relpath(file, out_dir)
    except ValueError:  # another drive
        return "file:///" + urllib.parse.quote(file.replace("\\", "/"), safe="/:")
    return urllib.parse.quote(rel.replace("\\", "/"), safe="/")


def plain(report, out=None):
    """Write a copy of the report whose carousels are plain pictures, each with its caption under it."""
    report_dir = os.path.dirname(os.path.abspath(report))
    if out is None:
        project = os.path.basename(os.path.dirname(report_dir))
        out = os.path.join(tempfile.gettempdir(), "reports_plain", slug(project), os.path.basename(report))
    out_dir = os.path.dirname(os.path.abspath(out))
    os.makedirs(out_dir, exist_ok=True)
    fix = lambda m: f"![{m.group(1)}]({plain_path(m.group(2), report_dir, out_dir)})"
    text, fence, carousel = [], None, None
    for line in read(report):
        m = FENCE.match(line.strip())
        if fence:
            if m and not m.group(2) and len(m.group(1)) >= len(fence):
                if carousel is not None:
                    pics = [IMAGE.search(l) for l in carousel if IMAGE.search(l)]
                    text.append("\n\n".join(f"{fix(p)}\n\n*{p.group(1)}*" for p in pics))
                else:
                    text.append(line)
                fence, carousel = None, None
            elif carousel is not None:
                carousel.append(line)
            else:
                text.append(line)
            continue
        if m:
            fence = m.group(1)
            if m.group(2) == "carousel":
                carousel = []
                continue
        text.append(IMAGE.sub(fix, line))
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(text))
    return out


def main(argv):
    if argv[:1] == ["--plain"]:
        if len(argv) not in (2, 3):
            print("usage: check.py --plain <report.md> [<out.md>]")
            return 2
        print(plain(*argv[1:]))
        return 0
    result = {}
    for arg in argv:
        if os.path.isdir(arg):
            result.update(check_folder(arg))
        else:
            result[arg] = check_file(arg)
    if not result:
        print("no reports given or found")
        return 0
    for f, problems in result.items():
        print(("FAIL " if problems else "ok   ") + f)
        for p in problems:
            print("     " + p)
    return 1 if any(result.values()) else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main(sys.argv[1:]))
