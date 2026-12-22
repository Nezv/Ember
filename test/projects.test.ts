// Projects are separate worlds: what each lists, opens, restores and counts (ui/projects.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as p from "../ui/projects.ts";

const A = "C:\\G\\Make Alive";
const B = "C:\\G\\Ember";
const t = (id: number, project: string, status = "idle", extra: Record<string, unknown> = {}) =>
  ({ id, number: id, project, cwd: project, status, item: "S001", archived: false, ...extra }) as any;
const threads = [t(1, A, "running"), t(2, A, "attention"), t(3, B, "starting"), t(4, B, "idle", { item: null }), t(5, B, "running", { archived: true })];

test("a thread of one project never appears in another's list", () => {
  assert.deepEqual(p.inProject(threads, A).map((x) => x.id), [1, 2]);
  assert.deepEqual(p.inProject(threads, "c:/g/ember/").map((x) => x.id), [3, 4, 5]);
  assert.deepEqual(p.inProject(threads, "C:\\G"), [], "a parent folder is not its children's project");
});

test("the list is flat: live threads first; ended ones only with History, after them", () => {
  const list = [
    t(1, A, "running"),
    t(2, A, "exited", { cwd: A + "\.worktrees\city" }),
    t(3, A, "idle", { item: "F002", cwd: A + "\.worktrees\stairs" }),
    t(4, A, "idle", { item: null }),
    t(5, A, "exited", { archived: true }),
    t(6, A, "done"),
  ];
  const off = p.flat(list, false);
  assert.deepEqual(off.live.map((x) => x.id), [1, 3, 4, 6], "worktrees, fixes and unsorted threads all in one list");
  assert.deepEqual(off.ended, [], "History off: no ended thread shows");
  assert.equal(off.hidden, 2);
  const on = p.flat(list, true);
  assert.deepEqual(on.live.map((x) => x.id), [1, 3, 4, 6]);
  assert.deepEqual(on.ended.map((x) => x.id), [2, 5], "History on: the ended ones, archived too, after the live ones");
  assert.equal(on.hidden, 0);
  assert.ok(p.isEnded(t(9, A, "exited")) && p.isEnded(t(9, A, "idle", { archived: true })) && !p.isEnded(t(9, A, "limited")));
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
  assert.deepEqual(view, { ...p.emptyView(), fresh: false, map: false }, "a project opened for the first time lands on a new chat, with nothing selected");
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

test("the tabs kept before projects were apart go to their threads' projects", () => {
  const views = p.viewsFromTabs([3, 1, 99, 2], threads);
  assert.deepEqual([views[p.norm(A)].tabs, views[p.norm(B)].tabs], [[1, 2], [3]]);
});

test("the item picker: Now first, then started, open, done; a name to start with", () => {
  const item = (id: string, status: string, now = false) => ({ id, name: "Item " + id, status, now, area: "Map" });
  const items = [item("S001", "x"), item("S002", " "), item("S003", "~"), item("S004", " ", true)];
  assert.deepEqual(p.pickerItems(items, "").map((i) => i.id), ["S004", "S003", "S002", "S001"]);
  assert.deepEqual(p.pickerItems(items, "s002").map((i) => i.id), ["S002"]);
  assert.equal(p.suggestName("Every thread belongs to an item; projects apart"), "Every thread belongs");
  assert.equal(p.shortNameError("one two three four five"), "At most 4 words and 40 characters");
  assert.equal(p.shortNameError("Map data"), "");
});

test("the map is the project's page: showing it keeps the tabs, opening a thread or the chat page leaves it", () => {
  const v = p.emptyView();
  p.openIn(v, 3);
  p.showMapIn(v);
  assert.equal(v.map, true);
  assert.deepEqual([v.tabs, v.selected], [[3], 3], "the tabs stay as they were");
  p.showChatIn(v);
  assert.equal(v.map, false, "the Threads button leaves the map");
  p.newChatIn(v);
  assert.deepEqual([v.tabs, v.selected, v.map], [[3], null, false], "a new chat clears the selection and the map, keeping the tabs");
  p.fixView(v, p.inProject(threads, A));
  assert.equal(v.selected, null, "and stays on the new chat: fixView does not reopen a thread");
  assert.equal(v.fresh, false);
  p.showMapIn(v);
  p.openIn(v, 4);
  assert.equal(v.map, false);
  p.showMapIn(v);
  const kept = p.switchRoot({}, "a", v, "b");
  assert.equal(kept.map, false, "another project opens on a new chat, not on the map");
  assert.equal(p.switchRoot({ a: v }, "b", kept, "a").map, false, "coming back lands fresh too; the Map tab shows the map again");
});

test("the picker's fixes: started, then open, then merged; found by id or name", () => {
  const fixes = [
    { id: "F001", name: "Ragdolls rest", status: "x", now: false, area: "" },
    { id: "F002", name: "City textured", status: "~", now: false, area: "" },
    { id: "F003", name: "Lamp flicker", status: " ", now: false, area: "" },
  ];
  assert.deepEqual(p.pickerFixes(fixes, "").map((f) => f.id), ["F002", "F003", "F001"]);
  assert.deepEqual(p.pickerFixes(fixes, "lamp").map((f) => f.id), ["F003"]);
  assert.deepEqual(p.pickerFixes(fixes, "f001").map((f) => f.id), ["F001"]);
});

test("an id typed at the start of a name picks it", () => {
  assert.deepEqual(p.typedId("F003 Latest fixes"), { id: "F003", rest: "Latest fixes" });
  assert.deepEqual(p.typedId("S016 · Map"), { id: "S016", rest: "Map" });
  assert.deepEqual(p.typedId("F003"), { id: "F003", rest: "" });
  assert.equal(p.typedId("Fix F003 later"), null);
  assert.equal(p.typedId("F0034 x"), null);
  assert.deepEqual(p.typedId("f003 Latest fixes"), { id: "F003", rest: "Latest fixes" }, "a small f is a fix too");
});

const known = { items: ["S002", "S003"], fixes: ["F001"], canFix: true };

test("a typed id picks its kind: a plan item, a listed fix, a new fix", () => {
  assert.deepEqual(p.takeTyped("S003 Shop signs", false, known), { kind: "item", id: "S003", name: "Shop signs" });
  assert.deepEqual(p.takeTyped("F001 Stairs", false, known), { kind: "fix", id: "F001", name: "Stairs" });
  assert.deepEqual(p.takeTyped("f003 Latest fixes", false, known), { kind: "fix", id: "F003", name: "Latest fixes" });
  assert.equal(p.takeTyped("F003", false, known), null, "still being typed");
  assert.deepEqual(p.takeTyped("F003", true, known), { kind: "fix", id: "F003", name: "" });
  assert.equal(p.takeTyped("S099 Nowhere", true, known), null, "the plan doesn't have it");
  assert.equal(p.takeTyped("F003 Latest", true, { ...known, canFix: false }), null);
});

test("starting is refused until a kind and an id are picked", () => {
  const at = { kind: null, id: null, name: "Lamps", hasPlan: true, canFix: true } as const;
  assert.equal(p.startError(at), "Pick the kind first: a plan item or a fix");
  assert.equal(p.startError({ ...at, kind: "item" }), "Pick the item the thread works under");
  assert.equal(p.startError({ ...at, kind: "fix" }), "Pick a fix, or New fix");
  assert.equal(p.startError({ ...at, kind: "fix", id: "F003" }), "");
  assert.equal(p.startError({ ...at, kind: "item", id: "S002", name: "" }), "A short name is needed");
  assert.equal(p.startError({ ...at, kind: "item", id: "S002", name: "S099 Nowhere" }), "There is no S099 here: pick from the list");
  // A project with no plan: no item, or a fix, still the person's choice.
  assert.equal(p.startError({ ...at, hasPlan: false }), "Pick the kind first: no item or a fix");
  assert.equal(p.startError({ ...at, hasPlan: false, kind: "item" }), "");
  // A folder that is in no project has nothing to pick.
  assert.equal(p.startError({ ...at, hasPlan: false, canFix: false }), "");
});
