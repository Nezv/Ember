// The project map's layout (ui/map.ts): deterministic, sturdy against a thin plan, threads under
// their items, only the current project's threads.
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

test("same plan, same picture: the layout is deterministic", () => {
  const a = m.overview(data(), threads, A);
  const b = m.overview(JSON.parse(JSON.stringify(data())), [...threads].reverse(), A);
  assert.deepEqual(a, b);
  assert.deepEqual(m.areaView(data(), threads, A, "1.3"), m.areaView(data(), [...threads].reverse(), A, "1.3"));
  // The areas go round the project clockwise from the top, in the plan's order.
  assert.deepEqual(a.areas.map((x) => x.num), ["1.1", "1.2", "1.3"]);
  assert.ok(a.areas[0].y + a.areas[0].h < a.center.y, "the first area is above the project");
  // No two boxes overlap.
  const boxes = [a.center, ...a.areas, ...(a.unsorted ? [a.unsorted] : [])];
  for (const p of boxes) for (const q of boxes) if (p !== q) assert.ok(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, `${p.key} overlaps ${q.key}`);
});

test("areas count their items, and needs between areas become labelled lines", () => {
  const o = m.overview(data(), threads, A);
  const [setup, street, buildings] = o.areas;
  assert.deepEqual([setup.done, setup.started, setup.open, setup.total], [2, 0, 0, 2]);
  assert.deepEqual([buildings.done, buildings.started, buildings.open], [1, 1, 3]);
  assert.equal(buildings.threads, 3, "#5 and #7 under S005, #6 under S006, none of Ember's");
  const pairs = o.edges.map((e) => [e.from, e.to, e.label]);
  assert.deepEqual(pairs, [["1.2", "1.1", "needs S002"], ["1.3", "1.1", "needs S001"]]);
  for (const e of o.edges) {
    for (let i = 1; i < e.points.length; i++) {
      const [p, q] = [e.points[i - 1], e.points[i]];
      assert.ok(p[0] === q[0] || p[1] === q[1], "lines are orthogonal");
    }
  }
  assert.equal(o.center.name, "Make Alive");
  assert.equal(o.center.now, "S003 the street");
});

test("threads land under their item; the rest are Unsorted; only this project's", () => {
  const v = m.areaView(data(), threads, A, "1.3");
  const by = Object.fromEntries(v.items.map((i) => [i.id, i.threads.map((t) => t.number)]));
  assert.deepEqual(by, { S005: [5, 7], S006: [6], S007: [], S008: [], S009: [] });
  assert.deepEqual(v.items.find((i) => i.id === "S009")!.outside, ["S001"], "a need in another area is named");
  assert.deepEqual(v.edges.map((e) => [e.from, e.to]), [["S009", "S005"]]);
  const u = m.overview(data(), threads, A).unsorted!;
  assert.equal(u.count, 2, "no item, or an item the plan doesn't have");
  assert.deepEqual(m.areaView(data(), threads, A, m.UNSORTED).items[0].threads.map((t) => t.number), [2, 8]);
  // Ember's thread on S005 never shows on Make Alive's map.
  assert.ok(!v.items.some((i) => i.threads.some((t) => t.number === 9)));
  // A thread's line: its number and its title, with the item's id in front.
  assert.equal(m.threadLine(th(5, A, "S007", "Building lots")), "#5 S007 Building lots");
  assert.equal(m.threadLine(th(5, A, "S007", "S007 Building lots")), "#5 S007 Building lots");
});

test("fix threads are left off the map: in no area, not in Unsorted", () => {
  const fixes = [th(40, A, "F001"), th(41, A, "F002", "F002 City textured"), th(42, A, null, "F003 Old one")];
  const all = [...threads, ...fixes];
  assert.deepEqual(m.overview(data(), all, A), m.overview(data(), threads, A));
  for (const num of ["1.1", "1.3", m.UNSORTED]) assert.deepEqual(m.areaView(data(), all, A, num), m.areaView(data(), threads, A, num));
  assert.equal(m.overview(data(), fixes, A).unsorted, null);
});

test("a plan with missing fields still draws", () => {
  const thin = [{ areas: [{ items: [{}, { id: "S002", needs: "S001, S999" }] }, {}] }, {}, null];
  const o = m.overview(data(thin), threads, A);
  assert.equal(o.areas.length, 2);
  assert.ok(o.w > 0 && o.h > 0 && Number.isFinite(o.w));
  const v = m.areaView(data(thin), threads, A, o.areas[0].num);
  assert.equal(v.items.length, 2);
  // No plan at all: only the project (and its unsorted threads).
  for (const p of [null, undefined, "x", {}]) {
    const e = m.overview({ ...data(), phases: p }, threads, A);
    assert.equal(e.areas.length, 0);
    assert.equal(e.unsorted?.count, 6 - 1);
  }
  assert.equal(m.areaView(data(), threads, A, "9.9"), null);
});

test("Make Alive's real plan lays out fast", () => {
  const file = new URL("../../Shell/.probe/shot/map/plan.json", import.meta.url);
  if (!existsSync(file)) return;
  const real = JSON.parse(readFileSync(file, "utf-8"));
  const t0 = performance.now();
  for (let i = 0; i < 100; i++) m.overview(real, threads, A);
  const ms = (performance.now() - t0) / 100;
  assert.ok(ms < 5, `${ms} ms`);
  console.log(`overview of ${m.overview(real, threads, A).areas.length} areas: ${ms.toFixed(3)} ms`);
});

test("names wrap to at most two lines, the last one cut", () => {
  assert.deepEqual(m.wrap("The street, from procedural buildings", 22), ["The street, from", "procedural buildings"]);
  assert.deepEqual(m.wrap("Setup", 22), ["Setup"]);
  assert.deepEqual(m.wrap("One two three four five six seven eight nine ten", 12), ["One two", "three four…"]);
  assert.deepEqual(m.wrap("Supercalifragilisticexpialidocious", 10), ["Supercali…"]);
});
