// The standard's writer (skills/project-map/map_set.py): what an agent runs when it delivers.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const script = path.join(import.meta.dirname, "..", "skills", "project-map", "map_set.py");
const run = (cwd: string, ...a: string[]) => spawnSync("python", ["-I", script, ...a], { cwd, encoding: "utf8" });

test("map_set.py writes the status file the core reads, and refuses what the map would not know", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mapset-"));
  fs.mkdirSync(path.join(dir, "tools"));
  fs.mkdirSync(path.join(dir, "game"));
  fs.writeFileSync(path.join(dir, "map.json"), JSON.stringify({ plan: "PLAN.md", status: "tools/map_status.json" }));
  fs.writeFileSync(path.join(dir, "PLAN.md"), "### Phase 0 · A\n### P202 · [X] Two\n### P203 · Three\n");
  const file = path.join(dir, "tools", "map_status.json");
  let r = run(path.join(dir, "game"), "P202a", "partial", "half", "done");   // from a subfolder; a part counts toward its task
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(JSON.parse(fs.readFileSync(file, "utf8")), { P202: ["partial", "half done"] });
  assert.equal(run(dir, "P203", "done", "").status, 0);
  assert.deepEqual(JSON.parse(fs.readFileSync(file, "utf8")), { P202: ["partial", "half done"], P203: ["done", ""] });
  assert.equal(run(dir, "P202", "done", "all").status, 0);
  assert.equal(JSON.parse(fs.readFileSync(file, "utf8")).P202[0], "done", "one entry per item: the last one stands");
  assert.match(run(dir, "P999", "done", "").stderr, /not in the plan/);
  assert.match(run(dir, "P203", "nearly", "").stderr, /use one of/);
  assert.match(run(dir, "oops", "done", "").stderr, /item id/);
  assert.deepEqual(Object.keys(JSON.parse(fs.readFileSync(file, "utf8"))), ["P202", "P203"]);
  // no map.json: the standard name next to project.toml, the plan from PROGRESS.md
  const plain = fs.mkdtempSync(path.join(os.tmpdir(), "mapset-"));
  fs.writeFileSync(path.join(plain, "project.toml"), 'name = "x"\n');
  fs.writeFileSync(path.join(plain, "PROGRESS.md"), "### [ ] 1.1 · Thing\n> id: S014 | needs: none\n");
  assert.equal(run(plain, "S014", "running", "on it").status, 0);
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(plain, "map_status.json"), "utf8")), { S014: ["running", "on it"] });
});
