// The project map: a project's plan (PROGRESS.md through `ws progress --json`) as a context
// diagram, like library/reference/ref_project_map.png: the project in the middle, its areas
// around it, orthogonal lines. Pure layout, no window state, no layout library (tested by
// test/map.test.ts with Node alone): the same plan and threads always give the same coordinates.
import type { ThreadInfo } from "./ipc";

/** What the core's `plan_map` gives (core/src/map.rs). */
export interface MapData {
  name: string;
  root: string;
  file: string;
  now: string;
  /** `ws progress --json`'s phases; anything else draws an empty map. */
  phases: unknown;
  error: string | null;
  /** A plain folder: no project.toml and no plan, so no map and nothing wrong. */
  plain?: boolean;
  stamp: number;
}

/** The key of the box holding the threads that have no item of the plan. */
export const UNSORTED = "unsorted";

export type Point = [number, number];

export interface Box {
  key: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface CenterBox extends Box {
  name: string;
  now: string;
}

export interface AreaBox extends Box {
  num: string;
  name: string;
  /** Index into the palette. */
  color: number;
  done: number;
  started: number;
  open: number;
  total: number;
  /** Threads that worked under its items. */
  threads: number;
}

export interface UnsortedBox extends Box {
  count: number;
}

export interface Edge {
  from: string;
  to: string;
  /** Orthogonal polyline; the arrow is at the last point. */
  points: Point[];
  label: string;
  lx: number;
  ly: number;
}

export interface Overview {
  x0: number;
  y0: number;
  w: number;
  h: number;
  center: CenterBox;
  areas: AreaBox[];
  /** Plain lines from the project to each area. */
  spokes: Edge[];
  /** Area to area, where items of one need items of the other. */
  edges: Edge[];
  unsorted: UnsortedBox | null;
}

export interface ItemBox extends Box {
  id: string;
  name: string;
  /** "x" done, "~" started, " " open. */
  status: string;
  /** Needed items in other areas. */
  outside: string[];
  threads: ThreadInfo[];
}

export interface AreaView {
  x0: number;
  y0: number;
  w: number;
  h: number;
  /** null for Unsorted. */
  area: AreaBox | null;
  items: ItemBox[];
  /** Item to item (the arrow at the needed one). */
  edges: Edge[];
}

/** Area colours: the clay family, mid tones that carry white text on light and dark. */
export const PALETTE = ["#c6613f", "#4f7896", "#7b8a45", "#8a5c86", "#b0813a", "#3f8a80", "#b25b6c", "#7a6250"];

// --- The plan, made sturdy ----------------------------------------------------------------------

interface PItem {
  key: string;
  id: string;
  name: string;
  status: string;
  needs: string[];
}

interface PArea {
  num: string;
  name: string;
  items: PItem[];
}

const str = (v: unknown): string => (typeof v === "string" ? v : typeof v === "number" ? String(v) : "");
const obj = (v: unknown): Record<string, unknown> | null => (v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null);
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

function areasOf(phases: unknown): PArea[] {
  const out: PArea[] = [];
  arr(phases).forEach((p, pi) => {
    const phase = obj(p);
    if (!phase) return;
    arr(phase.areas).forEach((a, ai) => {
      const area = obj(a);
      if (!area) return;
      const num = str(area.num) || `${str(phase.num) || pi + 1}.${ai + 1}`;
      const items: PItem[] = [];
      arr(area.items).forEach((i, k) => {
        const it = obj(i) ?? {};
        const id = str(it.id).trim();
        const s = str(it.status);
        items.push({
          key: id || str(it.num) || `${num}.${k + 1}`,
          id,
          name: str(it.name).trim() || id || "Untitled",
          status: s === "x" || s === "~" ? s : " ",
          needs: str(it.needs).split(/[\s,;]+/).filter(Boolean),
        });
      });
      out.push({ num, name: str(area.name).trim() || `Area ${num}`, items });
    });
  });
  // Only needs that name another item of the plan.
  const known = new Set(out.flatMap((a) => a.items.map((i) => i.id).filter(Boolean)));
  for (const a of out) for (const i of a.items) i.needs = [...new Set(i.needs.filter((n) => known.has(n) && n !== i.id))];
  return out;
}

function norm(p: string): string {
  return (p ?? "").replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

/** A thread working under a fix (`F002`, the project's FIXES.md): outside the plan. */
function isFix(t: ThreadInfo): boolean {
  return /^F\d{3}\b/.test(t.item ?? t.title);
}

/** The project's threads, by item (by number), and those under no item of the plan. Fix threads
 * are left out of the map altogether. */
function threadsBy(areas: PArea[], threads: ThreadInfo[], root: string) {
  const ids = new Set(areas.flatMap((a) => a.items.map((i) => i.id).filter(Boolean)));
  const mine = threads.filter((t) => norm(t.project) === norm(root) && !isFix(t)).sort((a, b) => a.number - b.number);
  const by = new Map<string, ThreadInfo[]>();
  const unsorted: ThreadInfo[] = [];
  for (const t of mine) {
    if (t.item && ids.has(t.item)) (by.get(t.item) ?? by.set(t.item, []).get(t.item)!).push(t);
    else unsorted.push(t);
  }
  return { by, unsorted };
}

/** `#5 S007 Short name`: the thread's number and its title, with its item in front. */
export function threadLine(t: ThreadInfo): string {
  const title = t.item && !t.title.startsWith(t.item) ? `${t.item} ${t.title}` : t.title;
  return `#${t.number} ${title}`;
}

/** A text cut to `n` characters, with an ellipsis (SVG text doesn't wrap or cut). */
export function clip(text: string, n: number): string {
  return text.length <= n ? text : text.slice(0, Math.max(1, n - 1)).trimEnd() + "…";
}

/** A name in at most `lines` lines of `n` characters, by words; the last line cut. */
export function wrap(text: string, n: number, lines = 2): string[] {
  const out: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (next.length <= n || !line) line = next;
    else if (out.length === lines - 1) {
      // No room for another line: the word goes on, to be cut.
      line = next;
      break;
    } else {
      out.push(line);
      line = word;
    }
  }
  out.push(clip(line, n));
  return out;
}

/** "needs S011", "needs S011, S012", "needs S011 +2". */
function needsLabel(ids: string[]): string {
  return "needs " + (ids.length <= 2 ? ids.join(", ") : `${ids[0]} +${ids.length - 1}`);
}

// --- Geometry ---------------------------------------------------------------------------------

const CW = 250;
const CH = 100;
const AW = 190;
const AH = 78;
const snap = (v: number) => Math.round(v / 10) * 10;

function crosses(p: Point, q: Point, b: Box): boolean {
  const m = 2;
  if (p[1] === q[1]) {
    const [x1, x2] = p[0] < q[0] ? [p[0], q[0]] : [q[0], p[0]];
    return p[1] > b.y + m && p[1] < b.y + b.h - m && x1 < b.x + b.w - m && x2 > b.x + m;
  }
  const [y1, y2] = p[1] < q[1] ? [p[1], q[1]] : [q[1], p[1]];
  return p[0] > b.x + m && p[0] < b.x + b.w - m && y1 < b.y + b.h - m && y2 > b.y + m;
}

function clean(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const p of points) {
    const last = out[out.length - 1];
    if (last && last[0] === p[0] && last[1] === p[1]) continue;
    out.push(p);
  }
  // Drop middle points on a straight run.
  return out.filter((p, i) => {
    const a = out[i - 1];
    const b = out[i + 1];
    return !a || !b || !((a[0] === p[0] && p[0] === b[0]) || (a[1] === p[1] && p[1] === b[1]));
  });
}

function length(points: Point[]): number {
  let n = 0;
  for (let i = 1; i < points.length; i++) n += Math.abs(points[i][0] - points[i - 1][0]) + Math.abs(points[i][1] - points[i - 1][1]);
  return n;
}

/** The label's place: the middle of the longest segment. */
function labelAt(points: Point[]): Point {
  let best = 0;
  let at: Point = points[0] ?? [0, 0];
  for (let i = 1; i < points.length; i++) {
    const [p, q] = [points[i - 1], points[i]];
    const l = Math.abs(q[0] - p[0]) + Math.abs(q[1] - p[1]);
    if (l > best) {
      best = l;
      at = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
    }
  }
  return at;
}

const cx = (b: Box) => b.x + b.w / 2;
const cy = (b: Box) => b.y + b.h / 2;

/** Orthogonal routes from box a to box b, shortest first among those that cross no other box. */
function route(a: Box, b: Box, others: Box[], lanes: { top: number; bottom: number; left: number; right: number }, d: number): Point[] {
  const ax = cx(a) + d;
  const ay = cy(a) + d;
  const bx = cx(b) + d;
  const by = cy(b) + d;
  const cands: Point[][] = [];
  const apart = (lo1: number, hi1: number, lo2: number, hi2: number) => hi1 <= lo2 || hi2 <= lo1;
  const sx = bx > ax ? 1 : -1;
  const sy = by > ay ? 1 : -1;
  if (apart(a.x, a.x + a.w, b.x, b.x + b.w) && apart(a.y, a.y + a.h, b.y, b.y + b.h)) {
    // Out of a's top or bottom, into b's side (spokes come in from above or below, so this
    // keeps clear of them); else out of a's side, into b's top or bottom.
    cands.push([[ax, cy(a) + (sy * a.h) / 2], [ax, by], [cx(b) - (sx * b.w) / 2, by]]);
    cands.push([[cx(a) + (sx * a.w) / 2, ay], [bx, ay], [bx, cy(b) - (sy * b.h) / 2]]);
  }
  const ylo = Math.max(a.y, b.y);
  const yhi = Math.min(a.y + a.h, b.y + b.h);
  if (yhi - ylo > 16) {
    const y = snap((ylo + yhi) / 2) + d;
    cands.push([[cx(a) + (sx * a.w) / 2, y], [cx(b) - (sx * b.w) / 2, y]]);
  }
  const xlo = Math.max(a.x, b.x);
  const xhi = Math.min(a.x + a.w, b.x + b.w);
  if (xhi - xlo > 16) {
    const x = snap((xlo + xhi) / 2) + d;
    cands.push([[x, cy(a) + (sy * a.h) / 2], [x, cy(b) - (sy * b.h) / 2]]);
  }
  // Round the outside: over the top, under the bottom, past the left or right.
  const top = lanes.top - Math.abs(d);
  const bottom = lanes.bottom + Math.abs(d);
  const left = lanes.left - Math.abs(d);
  const right = lanes.right + Math.abs(d);
  cands.push([[ax, a.y], [ax, top], [bx, top], [bx, b.y]]);
  cands.push([[ax, a.y + a.h], [ax, bottom], [bx, bottom], [bx, b.y + b.h]]);
  cands.push([[a.x, ay], [left, ay], [left, by], [b.x, by]]);
  cands.push([[a.x + a.w, ay], [right, ay], [right, by], [b.x + b.w, by]]);
  const free = (pts: Point[]) => pts.every((p, i) => i === 0 || !others.some((o) => crosses(pts[i - 1], p, o)));
  const ok = cands.map(clean).filter(free);
  if (!ok.length) return clean(cands[cands.length - 4]);
  let best = ok[0];
  for (const c of ok) if (length(c) < length(best) - 0.5) best = c;
  return best;
}

function bounds(boxes: Box[], lines: Edge[], margin: number) {
  let x1 = Infinity;
  let y1 = Infinity;
  let x2 = -Infinity;
  let y2 = -Infinity;
  const take = (x: number, y: number) => {
    x1 = Math.min(x1, x);
    y1 = Math.min(y1, y);
    x2 = Math.max(x2, x);
    y2 = Math.max(y2, y);
  };
  for (const b of boxes) {
    take(b.x, b.y);
    take(b.x + b.w, b.y + b.h);
  }
  for (const e of lines) {
    for (const p of e.points) take(p[0], p[1]);
    if (e.label) {
      const half = e.label.length * 3.4 + 8;
      take(e.lx - half, e.ly - 10);
      take(e.lx + half, e.ly + 10);
    }
  }
  if (!Number.isFinite(x1)) [x1, y1, x2, y2] = [0, 0, 0, 0];
  return { x0: x1 - margin, y0: y1 - margin, w: x2 - x1 + 2 * margin, h: y2 - y1 + 2 * margin };
}

// --- The overview -----------------------------------------------------------------------------

/** The project in the middle, its areas around it clockwise from the top in the plan's order. */
export function overview(data: MapData, threads: ThreadInfo[], root: string): Overview {
  const plan = areasOf(data.phases);
  const { by, unsorted } = threadsBy(plan, threads, root);
  const n = plan.length;
  const k = Math.max(1, n / 8);
  const rx = snap(380 * k);
  const ry = snap(250 * k);
  const center: CenterBox = { key: "project", x: -CW / 2, y: -CH / 2, w: CW, h: CH, name: data.name, now: data.now };
  const areas: AreaBox[] = plan.map((a, i) => {
    const t = -Math.PI / 2 + (2 * Math.PI * i) / Math.max(1, n);
    const x = snap(rx * Math.cos(t));
    const y = snap(ry * Math.sin(t));
    const count = (s: string) => a.items.filter((it) => it.status === s).length;
    return {
      key: a.num,
      num: a.num,
      name: a.name,
      color: i % PALETTE.length,
      x: x - AW / 2,
      y: y - AH / 2,
      w: AW,
      h: AH,
      done: count("x"),
      started: count("~"),
      open: count(" "),
      total: a.items.length,
      threads: a.items.reduce((s, it) => s + (by.get(it.id)?.length ?? 0), 0),
    };
  });

  // Spokes: each area's line leaves the project's side facing it, the ports spread evenly.
  const sides: Record<"top" | "bottom" | "left" | "right", AreaBox[]> = { top: [], bottom: [], left: [], right: [] };
  for (const a of areas) {
    // Above or below the project when their columns meet; else off its left or right side.
    const beside = Math.abs(cx(a)) >= CW / 2 + AW / 2 - 10;
    sides[beside ? (cx(a) < 0 ? "left" : "right") : cy(a) < 0 ? "top" : "bottom"].push(a);
  }
  const spokes: Edge[] = [];
  for (const [side, list] of Object.entries(sides) as [keyof typeof sides, AreaBox[]][]) {
    const vertical = side === "top" || side === "bottom";
    list.sort((p, q) => (vertical ? cx(p) - cx(q) : cy(p) - cy(q)) || p.num.localeCompare(q.num));
    list.forEach((a, i) => {
      const span = vertical ? CW - 60 : CH - 30;
      const port = snap(-span / 2 + (span * (i + 1)) / (list.length + 1));
      let pts: Point[];
      if (vertical) {
        const sy = side === "top" ? -1 : 1;
        const start: Point = [port, (sy * CH) / 2];
        pts = port > a.x + 10 && port < a.x + a.w - 10 ? [start, [port, sy < 0 ? a.y + a.h : a.y]] : [start, [port, cy(a)], [port < cx(a) ? a.x : a.x + a.w, cy(a)]];
      } else {
        const sx = side === "left" ? -1 : 1;
        const start: Point = [(sx * CW) / 2, port];
        pts = port > a.y + 10 && port < a.y + a.h - 10 ? [start, [sx < 0 ? a.x + a.w : a.x, port]] : [start, [cx(a), port], [cx(a), port < cy(a) ? a.y : a.y + a.h]];
      }
      spokes.push({ from: "project", to: a.num, points: clean(pts), label: "", lx: 0, ly: 0 });
    });
  }
  spokes.sort((p, q) => p.to.localeCompare(q.to));

  // Area to area, where an item of one needs an item of the other.
  const all: Box[] = [center, ...areas];
  const lanes = {
    top: Math.min(...all.map((b) => b.y)) - 40,
    bottom: Math.max(...all.map((b) => b.y + b.h)) + 40,
    left: Math.min(...all.map((b) => b.x)) - 40,
    right: Math.max(...all.map((b) => b.x + b.w)) + 40,
  };
  const edges: Edge[] = [];
  plan.forEach((a, i) => {
    const mine = new Set(a.items.map((it) => it.id));
    plan.forEach((b, j) => {
      if (i === j) return;
      const theirs = new Set(b.items.map((it) => it.id).filter(Boolean));
      const ids = [...new Set(a.items.flatMap((it) => it.needs).filter((id) => theirs.has(id) && !mine.has(id)))];
      if (!ids.length) return;
      const d = ((edges.length % 5) - 2) * 6;
      const pts = route(areas[i], areas[j], all.filter((o) => o !== areas[i] && o !== areas[j]), lanes, d);
      const [lx, ly] = labelAt(pts);
      edges.push({ from: a.num, to: b.num, points: pts, label: needsLabel(ids), lx, ly });
    });
  });

  let ub: UnsortedBox | null = null;
  if (unsorted.length) {
    const bottom = Math.max(...all.map((b) => b.y + b.h), ...edges.flatMap((e) => e.points.map((p) => p[1])));
    ub = { key: UNSORTED, x: snap(-rx - AW / 2), y: snap(bottom + 50), w: AW, h: 54, count: unsorted.length };
  }
  const b = bounds([center, ...areas, ...(ub ? [ub] : [])], [...spokes, ...edges], 30);
  return { ...b, center, areas, spokes, edges, unsorted: ub };
}

// --- An area, opened --------------------------------------------------------------------------

const IW = 300;
const IHEAD = 50;
const ROW = 22;
const GAP_X = 80;
const GAP_Y = 24;
const PER_COLUMN = 3;

/** An area's items, in columns by how deep their needs inside the area go (at most three to a
 * column), each with its threads under it; `UNSORTED` gives the threads with no item. */
export function areaView(data: MapData, threads: ThreadInfo[], root: string, num: string): AreaView | null {
  const plan = areasOf(data.phases);
  const { by, unsorted } = threadsBy(plan, threads, root);
  if (num === UNSORTED) {
    const h = IHEAD + Math.max(1, unsorted.length) * ROW + 8;
    const box: ItemBox = { key: UNSORTED, id: "", name: "Unsorted", status: " ", outside: [], threads: unsorted, x: 0, y: 0, w: IW + 60, h };
    return { ...bounds([box], [], 24), area: null, items: [box], edges: [] };
  }
  const i = plan.findIndex((a) => a.num === num);
  if (i < 0) return null;
  const area = overview(data, threads, root).areas[i];
  const items = plan[i].items;
  const here = new Map(items.filter((it) => it.id).map((it) => [it.id, it]));
  const depth = new Map<string, number>();
  const depthOf = (it: PItem, seen: Set<string>): number => {
    if (depth.has(it.key)) return depth.get(it.key)!;
    if (seen.has(it.key)) return 0;
    seen.add(it.key);
    const inside = it.needs.map((n) => here.get(n)).filter((x): x is PItem => !!x);
    const d = inside.length ? 1 + Math.max(...inside.map((x) => depthOf(x, seen))) : 0;
    depth.set(it.key, d);
    return d;
  };
  for (const it of items) depthOf(it, new Set());
  const columns: PItem[][] = [];
  const levels = [...new Set(items.map((it) => depth.get(it.key)!))].sort((a, b) => a - b);
  for (const level of levels) {
    const list = items.filter((it) => depth.get(it.key) === level);
    for (let k = 0; k < list.length; k += PER_COLUMN) columns.push(list.slice(k, k + PER_COLUMN));
  }
  const boxes: ItemBox[] = [];
  columns.forEach((col, c) => {
    let y = 0;
    for (const it of col) {
      const list = by.get(it.id) ?? [];
      const h = IHEAD + list.length * ROW + (list.length ? 8 : 0);
      boxes.push({ key: it.key, id: it.id, name: it.name, status: it.status, outside: it.needs.filter((n) => !here.has(n)), threads: list, x: c * (IW + GAP_X), y, w: IW, h });
      y += h + GAP_Y;
    }
  });
  const box = new Map(boxes.map((b) => [b.id, b]));
  const edges: Edge[] = [];
  for (const b of boxes) {
    for (const n of items.find((it) => it.key === b.key)!.needs) {
      const to = box.get(n);
      if (!to) continue;
      const d = ((edges.length % 3) - 1) * 6;
      const y1 = b.y + IHEAD / 2;
      const y2 = to.y + IHEAD / 2 + d;
      let pts: Point[];
      if (to.x + to.w < b.x) {
        const mx = b.x - GAP_X / 2 + d;
        pts = [[b.x, y1], [mx, y1], [mx, y2], [to.x + to.w, y2]];
      } else {
        // In the same column (a cycle, or a thin plan): round the left.
        const lx = Math.min(b.x, to.x) - 20 + d;
        pts = [[b.x, y1], [lx, y1], [lx, y2], [to.x, y2]];
      }
      edges.push({ from: b.id, to: n, points: clean(pts), label: "", lx: 0, ly: 0 });
    }
  }
  return { ...bounds(boxes, edges, 24), area, items: boxes, edges };
}
