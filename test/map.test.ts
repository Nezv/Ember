// The project map (ui/map.ts): the Make Alive project_map.html design adapted to a plan —
// areas as clusters of item boxes on both sides of the project, pills, spines and curves.
// Pure layout, deterministic, sturdy against a thin plan; threads land on their items.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import * as m from "../ui/map.ts";

const A = "C:\\G\\Make Alive";
const B = "C:\\G\\Ember";
const item = (id: string, status: string, needs = "none", extra = {}) => ({ id, name: `Item ${id}`, status, needs, ...extra });
const phases = [
  {
    num: "1",
    name: "Street",
    areas: [
      { num: "1.1", name: "Setup", items: [item("S001", "x"), item("S002", "x", "S001")] },
      { num: "1.2", name: "Street", items: [item("S003", "~", "S002"), item("S004", " ", "S003")] },
      { num: "1.3", name: "Buildings", items: [item("S005", " "), item("S006", " "), item("S007", "x"), item("S008", " "), item("S009", "~", "S005, S001")] },
    ],
  },
];
const data = (p: unknown = phases): m.MapData => ({ name: "Make Alive", root: A, file: A + "\\PROGRESS.md", now: "S003 the street", phases: p, error: null, stamp: 1 });
const th = (id: number, project: string, item: string | null, title = `${item ?? ""} Thread ${id}`.trim(), extra = {}) =>
  ({ id, number: id, project, cwd: project, item, title, status: "exited", archived: false, report: null, ...extra }) as any;
const threads = [th(5, A, "S005"), th(6, A, "S006"), th(7, A, "S005"), th(2, A, null, "Mouse look"), th(9, B, "S005"), th(8, A, "S404", "S404 Gone")];

test("same plan, same picture: the layout is deterministic, whatever order threads arrive in", () => {
  assert.deepEqual(m.layout(data(), threads, A), m.layout(JSON.parse(JSON.stringify(data())), [...threads].reverse(), A));
  const o = m.layout(data(), threads, A);
  assert.deepEqual(o.areas.filter((a) => a.num).map((x) => x.num), ["1.1", "1.2", "1.3"], "areas in plan order, Unsorted last");
  // Everything sits inside the stage, and no two boxes overlap.
  assert.ok(o.w > 0 && o.h > 0);
  const boxes = o.areas.flatMap((a) => a.boxes);
  for (const b of boxes) assert.ok(b.x >= 0 && b.y >= 0 && b.x + b.w <= o.w && b.y + b.h <= o.h, `${b.key} inside the stage`);
  for (const p of boxes) for (const q of boxes) if (p !== q) assert.ok(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, `${p.key} overlaps ${q.key}`);
  assert.equal(o.center.name, "Make Alive");
  assert.equal(o.center.now, "S003 the street");
  assert.deepEqual([o.center.done, o.center.total], [3, 9]);
});

test("areas count their items; boxes carry their status and threads", () => {
  const o = m.layout(data(), threads, A);
  const byNum = Object.fromEntries(o.areas.map((a) => [a.num, a]));
  assert.deepEqual([byNum["1.1"].done, byNum["1.1"].partial, byNum["1.1"].todo, byNum["1.1"].total], [2, 0, 0, 2]);
  assert.deepEqual([byNum["1.3"].done, byNum["1.3"].partial, byNum["1.3"].todo], [1, 1, 3]);
  const boxes = Object.fromEntries(o.areas.flatMap((a) => a.boxes).map((b) => [b.id ?? b.key, b]));
  assert.equal(boxes["S001"].status, "done");
  assert.equal(boxes["S003"].status, "partial");
  assert.equal(boxes["S004"].status, "todo");
  assert.deepEqual(boxes["S005"].threads.map((t) => t.number), [5, 7], "#5 and #7 under S005, none of Ember's");
  assert.deepEqual(boxes["S009"].needs, ["S005", "S001"]);
  assert.equal(byNum["1.3"].threads, 3);
  // A live thread puts its item's box in the running state, whatever the plan says.
  const live = m.layout(data(), [th(3, A, "S004", "S004 Digging", { status: "running" }), th(4, A, "S003", "S003 Paving", { status: "starting" })], A);
  const liveBoxes = Object.fromEntries(live.areas.flatMap((a) => a.boxes).map((b) => [b.id ?? b.key, b]));
  assert.equal(liveBoxes["S004"].status, "running");
  assert.equal(liveBoxes["S003"].status, "running");
  // A thread's line: its number and its title, with the item's id in front.
  assert.equal(m.threadLine(th(5, A, "S007", "Building lots")), "#5 S007 Building lots");
  assert.equal(m.threadLine(th(5, A, "S007", "S007 Building lots")), "#5 S007 Building lots");
});

test("threads under no item of the plan gather in an Unsorted area at the end", () => {
  const o = m.layout(data(), threads, A);
  const u = o.areas.at(-1)!;
  assert.equal(u.name, "Unsorted");
  assert.deepEqual(u.boxes.flatMap((b) => b.threads.map((t) => t.number)), [2, 8]);
  assert.equal(u.boxes.length, 2, "one box per unsorted thread");
});

test("fix threads are left off the map altogether", () => {
  const fixes = [th(40, A, "F001"), th(41, A, "F002", "F002 City textured"), th(42, A, null, "F003 Old one")];
  assert.deepEqual(m.layout(data(), [...threads, ...fixes], A), m.layout(data(), threads, A));
  assert.ok(!m.layout(data(), fixes, A).areas.some((a) => a.name === "Unsorted"), "fixes alone make no Unsorted area");
});

test("a view picks the stage's columns and scale so it always fits", () => {
  const sizes = [{ w: 800, h: 600 }, { w: 1200, h: 800 }, { w: 2600, h: 1000 }];
  for (const view of sizes) {
    const o = m.layout(data(), threads, A, { view });
    assert.ok(o.w * o.scale <= view.w + 0.5 && o.h * o.scale <= view.h + 0.5, `fits ${view.w}x${view.h}: ${o.w}x${o.h} * ${o.scale}`);
    const boxes = o.areas.flatMap((a) => a.boxes);
    for (const b of boxes) assert.ok(b.x >= 0 && b.y >= 0 && b.x + b.w <= o.w && b.y + b.h <= o.h, `${b.key} inside the stage`);
    for (const p of boxes) for (const q of boxes) if (p !== q) assert.ok(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, `${p.key} overlaps ${q.key}`);
    assert.deepEqual(m.layout(data(), threads, A, { view }), o, "same view, same picture");
  }
});

test("a plan with missing fields still draws", () => {
  const thin = [{ areas: [{ items: [{}, { id: "S002", needs: "S001, S999" }] }, {}] }, {}, null];
  const o = m.layout(data(thin), threads, A);
  assert.ok(o.areas.length >= 2);
  assert.ok(o.w > 0 && o.h > 0 && Number.isFinite(o.w));
  for (const p of [null, undefined, "x", {}]) {
    const e = m.layout({ ...data(), phases: p }, threads, A);
    assert.equal(e.areas.filter((a) => a.num).length, 0, "no plan areas");
    assert.equal(e.center.total, 0);
  }
  const empty = m.layout({ ...data(), phases: null }, [], A);
  assert.equal(empty.areas.length, 0);
  assert.ok(empty.w > 0 && empty.h > 0);
});

// --- Make Alive's plan: 214 items in 13 areas, the weekly plan's shape --------------------------------

const COUNTS = [14, 20, 38, 24, 32, 12, 14, 18, 12, 10, 4, 2, 14];
const OWNERS = new Set([1, 2, 5, 40, 41, 100, 155, 156, 160, 170, 200]);
let n = 0;
const weekly = COUNTS.map((c, ai) => ({
  num: String(ai),
  name: `Area ${ai}`,
  areas: [
    {
      num: String(ai),
      name: `Area ${ai}`,
      items: Array.from({ length: c }, () => {
        n++;
        const id = `P${String(n).padStart(3, "0")}`;
        return { id, num: id, name: `Task ${id} with a long title that needs two lines`, short: `Task ${id}`, status: " ", needs: "", tag: n % 20 === 0 ? "GATE-1" : "X", owner: OWNERS.has(n) ? "Astra" : "" };
      }),
    },
  ],
}));
const wdata = (): m.MapData => ({ name: "Make Alive", root: A, file: A + "\\plan.md", now: "", phases: weekly, error: null, stamp: 1 });
const overlaps = (boxes: m.MapBox[]) => {
  for (const p of boxes) for (const q of boxes) if (p !== q && !(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y)) return `${p.key} overlaps ${q.key}`;
  return null;
};
const VIEWS = [{ w: 1920, h: 1080 }, { w: 1400, h: 900 }, { w: 1100, h: 800 }, { w: 800, h: 700 }, { w: 500, h: 600 }];

test("Make Alive: all 214 items in 13 areas, inside the stage, no overlaps, the stage fits the view", () => {
  assert.equal(n, 214);
  for (const view of VIEWS) {
    const o = m.layout(wdata(), [], A, { view });
    assert.equal(o.areas.length, 13, "13 areas");
    const boxes = o.areas.flatMap((a) => a.boxes);
    assert.equal(boxes.length, 214, `all 214 boxes at ${view.w}x${view.h}`);
    for (const b of boxes) assert.ok(b.x >= 0 && b.y >= 0 && b.x + b.w <= o.w && b.y + b.h <= o.h, `${b.key} inside the stage at ${view.w}x${view.h}`);
    assert.equal(overlaps(boxes), null);
    for (const a of o.areas) assert.ok(a.x >= 0 && a.x + a.w <= o.w && a.y >= 0 && a.y + a.h <= o.h, `pill ${a.name} inside the stage`);
    for (let i = 0; i < o.areas.length; i++)
      for (let j = i + 1; j < o.areas.length; j++) {
        const p = o.areas[i], q = o.areas[j];
        assert.ok(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, `pills ${p.name} and ${q.name} overlap`);
      }
    assert.ok(o.w * o.scale <= view.w + 0.5 && o.h * o.scale <= view.h + 0.5, `fits ${view.w}x${view.h}: ${o.w}x${o.h} at ${o.scale}`);
    // The stage uses the pane: one of its two sides is filled.
    assert.ok(Math.max((o.w * o.scale) / view.w, (o.h * o.scale) / view.h) > 0.9, `fills ${view.w}x${view.h}`);
    // The circle is in the middle, and no box sits near it.
    assert.deepEqual([o.center.x + o.center.w / 2, o.center.y + o.center.h / 2], [o.w / 2, o.h / 2]);
    for (const b of boxes) assert.ok(b.x + b.w <= o.center.x - 100 || b.x >= o.center.x + o.center.w + 100, "boxes keep clear of the middle");
  }
});

test("Make Alive at 1920x1080: the areas spread sideways before downwards, and the text stays readable", () => {
  const o = m.layout(wdata(), [], A);
  assert.ok(o.cols >= 4, `${o.cols} box columns`);
  assert.ok(o.scale >= 0.85, `scale ${o.scale}: boxes are ${o.boxW * o.scale}px wide on screen`);
  const low = m.layout(wdata(), [], A, { view: { w: 2800, h: 600 } });
  const tall = m.layout(wdata(), [], A, { view: { w: 2800, h: 1400 } });
  assert.ok(low.cols > tall.cols, `a low pane spreads wider (${low.cols} columns) than a tall one (${tall.cols})`);
});

test("collapsing an area leaves its pill and frees its space; the others stay where they are", () => {
  const view = { w: 1100, h: 800 };
  const open = m.layout(wdata(), [], A, { view });
  const fold = new Set(["2", "4", "12"]);
  const shut = m.layout(wdata(), [], A, { view, collapsed: fold });
  for (const a of shut.areas) assert.equal(a.collapsed, fold.has(a.key));
  assert.equal(shut.areas.flatMap((a) => a.boxes).length, 214 - 38 - 32 - 14);
  assert.ok(shut.areas.filter((a) => a.collapsed).every((a) => a.boxes.length === 0 && a.total > 0 && a.name), "a collapsed pill still says what it holds");
  assert.equal(overlaps(shut.areas.flatMap((a) => a.boxes)), null);
  assert.ok(shut.scale > open.scale, `bigger text once three areas are folded (${open.scale} → ${shut.scale})`);
  assert.deepEqual(open.areas.map((a) => a.side), shut.areas.map((a) => a.side), "no area changes side");
  assert.deepEqual([shut.center.x + shut.center.w / 2, shut.center.y + shut.center.h / 2], [shut.w / 2, shut.h / 2]);
  assert.ok(shut.w * shut.scale <= view.w + 0.5 && shut.h * shut.scale <= view.h + 0.5);
  // Everything folded: just the pills and the circle.
  const all = m.layout(wdata(), [], A, { view, collapsed: new Set(COUNTS.map((_, i) => String(i))) });
  assert.equal(all.areas.flatMap((a) => a.boxes).length, 0);
  assert.equal(all.areas.length, 13);
});

test("statuses, owners and gates come through; an override wins, a live thread beats the plan, follow-ups attach", () => {
  const plan: any = JSON.parse(JSON.stringify(weekly));
  const it = (id: string) => plan.flatMap((p: any) => p.areas).flatMap((a: any) => a.items).find((i: any) => i.id === id);
  it("P001").override = "done";
  it("P002").override = "skipped";
  it("P002").note = "Nez skipped it";
  it("P003").status = "x";
  const ts = [
    th(50, A, null, "P010 Gore", { status: "running" }),
    th(51, A, null, "P011 Seams", { report: { status: "done", summary: "", at: 1 } }),
    th(52, A, null, "P012 Parts", { report: { status: "blocked", summary: "", at: 1 } }),
    th(53, A, null, "P011W2 Seams again", { status: "running" }),
    th(54, A, null, "P013H Later fix", { report: { status: "done", summary: "", at: 1 } }),
    th(57, A, null, "P016a First half", { report: { status: "done", summary: "", at: 1 } }),
    th(58, A, null, "P016b Second half", { status: "running" }),
    th(59, A, null, "P017a A part", { report: { status: "done", summary: "", at: 1 } }),
    th(60, A, null, "P017 Whole task", { report: { status: "done", summary: "", at: 1 } }),
    th(61, A, null, "P017b Tidy", { report: { status: "done", summary: "", at: 1 } }),
    th(62, A, null, "P018a Only part", { report: { status: "done", summary: "", at: 1 } }),
    th(55, A, "P014", "Anything"),
    th(56, A, null, "S555 not in the plan"),
  ];
  const o = m.layout({ ...wdata(), phases: plan }, ts, A);
  const box = Object.fromEntries(o.areas.flatMap((a) => a.boxes).map((b) => [b.id || b.key, b]));
  assert.deepEqual(["P001", "P002", "P003", "P004"].map((i) => box[i].status), ["done", "skipped", "done", "todo"]);
  assert.equal(box["P002"].note, "Nez skipped it");
  assert.equal(box["P010"].status, "running");
  assert.equal(box["P011"].status, "running", "a running follow-up shows the item as running");
  assert.deepEqual(box["P011"].threads.map((t) => t.number), [51, 53]);
  assert.equal(box["P012"].status, "partial", "a report that is not done is partial");
  assert.equal(box["P013"].status, "todo", "a follow-up alone decides no status, not even by its report");
  assert.equal(box["P016"].status, "running", "a running part shows the task as running");
  assert.deepEqual(box["P016"].threads.map((t) => t.number), [57, 58], "parts (P016a, P016b) count toward their task");
  assert.equal(box["P018"].status, "partial", "a delivered part alone is a partly done task: the task's own thread, the plan or an agent's status makes it done");
  assert.equal(box["P017"].status, "done", "the task's own thread decides when there is one");
  assert.deepEqual(box["P013"].threads.map((t) => t.number), [54]);
  assert.deepEqual(box["P014"].threads.map((t) => t.number), [55], "an item field counts as much as the title");
  assert.equal(box["P001"].owner, "Astra");
  assert.equal(box["P020"].gate, true);
  assert.equal(box["P004"].gate, false);
  assert.equal(o.areas.at(-1)!.name, "Unsorted");
  assert.deepEqual(o.areas.at(-1)!.boxes.flatMap((b) => b.threads.map((t) => t.number)), [56]);
});

test("a thread whose title starts with an item id lands on that item, even when its item field is empty", () => {
  const o = m.layout(wdata(), [th(7, A, null, "P015 Gore")], A);
  assert.equal(o.areas.find((a) => a.name === "Unsorted"), undefined);
  assert.deepEqual(o.areas.flatMap((a) => a.boxes).find((b) => b.id === "P015")!.threads.map((t) => t.number), [7]);
});
