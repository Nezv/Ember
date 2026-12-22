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

test("switching keeps each project's own tabs and history, and lands on a new chat", () => {
  const views: Record<string, p.View> = {};
  let view = p.emptyView();
  p.openIn(view, 1);
  p.openIn(view, 2);
  const a = structuredClone(view);
  view = p.switchRoot(views, p.norm(A), view, p.norm(B));
  assert.deepEqual(view, { ...p.emptyView(), fresh: false, page: null, seat: null }, "a project opened for the first time lands on a new chat, with nothing selected");
  p.fixView(view, p.inProject(threads, B));
  assert.equal(view.selected, null, "switching does not open the newest thread for you");
  p.openIn(view, 3);
  view = p.switchRoot(views, p.norm(B), view, p.norm(A));
  p.fixView(view, p.inProject(threads, A));
  assert.deepEqual([view.tabs, view.selected, view.back], [a.tabs, null, a.back], "Alpha's tabs and history are kept; the page lands fresh");
  view = p.switchRoot(views, p.norm(A), view, p.norm(B));
  assert.deepEqual([view.tabs, view.selected, view.back], [[3], null, []], "Beta's tabs are kept too, still with nothing selected");
});

test("a view only ever holds its project's threads", () => {
  const view = { ...p.emptyView(), tabs: [1, 3], selected: 3, back: [3, 1], fresh: false };
  p.fixView(view, p.inProject(threads, A));
  assert.deepEqual([view.tabs, view.selected], [[1], 1]);
  p.goIn(view, "back", (id) => id !== 3);
  assert.equal(view.selected, 1);
  // A tab whose thread is not in this project's list is dropped, never held for later.
  const waiting = { ...p.emptyView(), tabs: [9], selected: null };
  p.fixView(waiting, []);
  assert.deepEqual(waiting.tabs, []);
  // Closing every tab stays closed.
  const closed = { ...p.emptyView(), tabs: [1], selected: 1, fresh: false };
  p.closeIn(closed, 1);
  p.fixView(closed, p.inProject(threads, A));
  assert.deepEqual([closed.tabs, closed.selected], [[], null]);
});

test("the pages of a project: map, reports, Orchestrator and a new chat; opening a thread leaves them", () => {
  const v = p.emptyView();
  p.openIn(v, 1);
  p.showPageIn(v, "map");
  assert.deepEqual([v.page, v.selected], ["map", 1], "what was open stays underneath");
  p.showChatIn(v);
  assert.equal(v.page, null);
  p.showSeatIn(v, "orchestrator");
  assert.deepEqual([v.seat, v.selected, v.back], ["orchestrator", null, [1]]);
  p.openIn(v, 2);
  assert.deepEqual([v.seat, v.page, v.selected], [null, null, 2]);
  p.newChatIn(v);
  assert.deepEqual([v.selected, v.seat, v.back], [null, null, [1, 2]]);
  p.goIn(v, "back", () => true);
  assert.equal(v.selected, 2);
});
