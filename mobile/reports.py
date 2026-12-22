"""Project reports. Only open entries from the same enumerated list."""
from pathlib import Path
import jobs


def documents(root):
    for folder in ("reports", "docs/reports", ".ws/reports"):
        base = root / folder
        if not base.is_dir() or not base.resolve().is_relative_to(root):
            continue
        for path in base.rglob("*.md"):
            if path.is_file() and path.resolve().is_relative_to(base.resolve()):
                yield path
    for path in root.glob("*report*.md"):
        if path.is_file() and path.resolve().parent == root:
            yield path


def read(root, selected=None):
    rows = []
    with jobs.connect() as db:
        sql = """SELECT id, title, brief, state, updated_at FROM jobs
                 WHERE COALESCE(NULLIF(origin,''), NULLIF(cwd,''),?) = ? COLLATE NOCASE
                 AND (result != '' OR review != '' OR error != '') ORDER BY id DESC"""
        for job in db.execute(sql,(str(jobs.DEFAULT_CWD),str(root))):
            key = "job:"+str(job["id"])
            if key == selected:
                row = db.execute("SELECT result, review, error FROM jobs WHERE id=?",(job["id"],)).fetchone()
                sections = ["# Assignment\n\n"+job["brief"]]
                sections.extend("## "+name+"\n\n"+value for name,value in zip(("Result","Evaluation","Error"),row) if value)
                return {"markdown":"\n\n".join(sections)}
            title = job["title"] or job["brief"].strip().partition("\n")[0][:100]
            rows.append(dict(id=key,title=title,detail=f"#{job['id']} · {job['state']}",at=job["updated_at"] or 0))
    for path in documents(root):
        relative = path.relative_to(root).as_posix()
        key = "file:"+relative
        if key == selected:
            with path.open("rb") as f:
                raw = f.read(1024*1024+1)
            if len(raw)>1024*1024:
                return {"markdown":"Report exceeds the 1 MB mobile preview limit."}
            return {"markdown":raw.decode("utf-8-sig","replace")}
        rows.append(dict(id=key,title=path.stem,detail=relative,at=int(path.stat().st_mtime)))
    if selected is not None:
        raise ValueError("Report is no longer available.")
    return {"reports":sorted(rows,key=lambda r:r["at"],reverse=True)}
