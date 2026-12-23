// Projects are separate worlds: what each lists, opens, restores and counts (ui/projects.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as p from "../ui/projects.ts";

const A = "C:\\G\\Make Alive";
const B = "C:\\G\\Ember";
const t = (id: number, project: string, status = "idle", extra: Record<string, unknown> = {}) =>
  ({ id, number: id, project, cwd: project, status, item: "S001", archived: false, ...extra }) as any;
// What counts and what is shown never includes an archived thread as working.
const threads = [t(1, A, "running"), t(2, A, "attention"), t(3, B, "starting"), t(4, B, "idle", { item: null }), t(5, B, "running", { archived: true })];

test("a thread of one project never appears in another's list", () => {
  assert.deepEqual(p.inProject(threads, A).map((x) => x.id), [1, 2]);
  assert.deepEqual(p.inProject(threads, "c:/g/ember/").map((x) => x.id), [3, 4, 5]);
  assert.deepEqual(p.inProject(threads, "C:\\G"), [], "a parent folder is not its children's project");
});

const NOW = new Date(2026, 11, 22, 12).getTime();
const HOUR = 3_600_000;

test("the list: what needs you and what works on top, the rest newest to oldest", () => {
  const at = (id: number, status: string, hours: number, extra: Record<string, unknown> = {}) => t(id, A, status, { activityAt: NOW - hours * HOUR, promptAt: 0, background: 0, ...extra });
  const list = [
    at(1, "idle", 1),
    at(2, "running", 5, { promptAt: NOW - 2 * HOUR }),
    at(3, "attention", 9),
    at(4, "idle", 0.5),
    at(5, "exited", 2),
    at(6, "exited", 30),
    at(7, "exited", 34, { archived: true }),
    at(8, "running", 0, { role: "orchestrator" }),
    at(9, "running", 1, { promptAt: NOW - 3 * HOUR }),
    at(10, "idle", 200, { background: 1 }),
  ];
  const ids = (s: p.Section[]) => s.map((x) => [x.name, x.threads.map((t) => t.id)]);
  const off = p.sections(list, false, NOW);
  assert.deepEqual(ids(off.sections), [["Needs you", [3]], ["Working", [10, 9, 2]], ["Open", [4, 1]]], "the Orchestrator has its own place; one with work in the background works");
  assert.equal(off.hidden, 3);
  const on = p.sections(list, true, NOW);
  assert.deepEqual(ids(on.sections).slice(3), [["Ended today", [5]], ["Ended yesterday", [6, 7]]]);
  assert.equal(on.hidden, 0);
  assert.match(p.dayName(NOW - 72 * HOUR, NOW), /^Ended 19 Dec$/);
});

test("by division: in their order, the thread's own section first, else the report it wrote; no division last unless open", () => {
  const s = (by: number | null) => ({ tag: "S01", name: "x", date: "", by, about: "", unread: false });
  const divs = [{ tag: "D01", name: "Zombies", folder: "", sections: [s(5)] }, { tag: "D02", name: "City", folder: "", sections: [s(5), s(5), s(3)] }];
  const at = (id: number, status: string, extra = {}) => t(id, A, status, { activityAt: NOW - id * HOUR, promptAt: 0, background: 0, ...extra });
  const list = [at(1, "idle", { section: "D01 S01" }), at(2, "exited", { section: "D02 S01" }), at(3, "attention"), at(5, "exited"), at(6, "exited")];
  const ids = (l: any[], history: boolean) => p.byDivision(l, divs, history, NOW).sections.map((x) => [x.tag, x.threads.map((t) => t.id)]);
  assert.deepEqual(ids(list, true), [["D01", [1]], ["D02", [3, 2, 5]], ["", [6]]]);
  assert.deepEqual(ids(list, false), [["D01", [1]], ["D02", [3]]], "a division with nothing to show is not there");
  assert.deepEqual(ids([...list, at(7, "idle", { section: "D09 S01" })], true)[0], ["", [7, 6]], "an open one is not under all that ended");
  assert.deepEqual(p.byDivision(list, [], true, NOW), p.sections(list, true, NOW), "a project without divisions");
});

test("the switcher offers the saved projects, the current folder and every thread's", () => {
  const list = p.projectList([{ name: "MA", path: "C:/G/Make Alive" }], "C:\\G\\Vox", threads);
  assert.deepEqual(list.map((x) => x.name), ["Vox", "MA", "Ember"]);
});

test("each project's working and waiting threads are counted, and the others' total", () => {
  assert.deepEqual(p.counts(threads, A), { working: 1, waiting: 1 });
  assert.deepEqual(p.counts(threads, B), { working: 1, waiting: 0 });
  assert.deepEqual(p.elsewhere(threads, A), { working: 1, waiting: 0 });
  assert.deepEqual(p.elsewhere(threads, "C:\\G\\Vox"), { working: 2, waiting: 1 });
});
