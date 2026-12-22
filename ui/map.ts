// The project map, as a layout: the one map of every project (skills/project-map/STANDARD.md).
// The project as a circle in the middle, each area a cluster of item boxes with a spine, joined
// by curves to a pill label; areas split left and right of the centre; an area collapses to its
// pill. The stage is laid out at its own size and scaled to fit the pane, so nothing is ever off
// the page: it picks the number of box columns (the stage spreads sideways before it grows
// downwards) that makes the scale largest. Pure layout (tested by test/map.test.ts with Node
// alone): the same plan, threads and collapsed set always give the same coordinates.
// ui/MapView.svelte draws it as HTML boxes over an SVG of curves/spines; colours are theme tokens.
import type { ThreadInfo } from "./ipc";

/** What the core's `plan_map` gives (core/src/map.rs). */
export interface MapData {
  name: string;
  root: string;
  file: string;
  now: string;
  /** The plan's phases → areas → items (core/src/plan.rs); anything else draws an empty map. */
  phases: unknown;
  error: string | null;
  /** A plain folder: no project.toml, no map.json and no plan, so no map and nothing wrong. */
  plain?: boolean;
  stamp: number;
}

export type BoxStatus = "done" | "running" | "partial" | "todo" | "skipped";
export const STATUSES: BoxStatus[] = ["done", "running", "partial", "todo", "skipped"];

export interface MapBox {
  key: string;
  /** The item's id ("" for an unsorted thread's box). */
  id: string;
  /** The short name the box shows, and the full title for the tooltip. */
  name: string;
  title: string;
  status: BoxStatus;
  /** Who works on it (`Astra`), a milestone gate, the plan's tag, the note of an override. */
  owner: string;
  gate: boolean;
  tag: string;
  note: string;
  needs: string[];
  threads: ThreadInfo[];
  /** Index of its area, for its grey. */
  area: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface MapArea {
  key: string;
  /** The plan's area number ("" for Unsorted). */
  num: string;
  name: string;
  index: number;
  done: number;
  running: number;
  partial: number;
  todo: number;
  skipped: number;
  total: number;
  threads: number;
  collapsed: boolean;
  side: "left" | "right";
  /** The pill label's place. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Empty while collapsed. */
  boxes: MapBox[];
}

export interface MapLayout {
  /** The stage's own size (it is scaled by `scale` into the pane). */
  w: number;
  h: number;
  /** What the stage is multiplied by to fit the view; the box columns and widths picked. */
  scale: number;
  cols: number;
  boxW: number;
  /** Lines of text a box holds (2, or 1 in the compact rows). */
  lines: number;
  center: { x: number; y: number; w: number; h: number; name: string; now: string; done: number; total: number };
  areas: MapArea[];
  /** Curved lines, centre to pill and pill to spine, as SVG paths. */
  curves: { d: string; area: number; w: number }[];
  /** Spine and tick segments. */
  segments: { x1: number; y1: number; x2: number; y2: number; area: number; w: number }[];
}

export interface LayoutOptions {
  /** The pane the stage must fit (default 1920 x 1080). */
  view?: { w: number; h: number };
  /** Keys of the areas shown as their pill only (`MapArea.key`). */
  collapsed?: ReadonlySet<string>;
}

// --- The plan, made sturdy ----------------------------------------------------------------------

interface PItem {
  key: string;
  id: string;
  name: string;
  title: string;
  /** "x", "~" or " " from the plan's checkbox; an override from map.json wins over everything. */
  plan: string;
  override: BoxStatus | null;
  owner: string;
  tag: string;
  note: string;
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
        const o = str(it.override);
        const title = str(it.name).trim() || id || "Untitled";
        items.push({
          key: id || str(it.num) || `${num}.${k + 1}`,
          id,
          name: str(it.short).trim() || title,
          title,
          plan: s === "x" || s === "~" ? s : " ",
          override: (STATUSES as string[]).includes(o) ? (o as BoxStatus) : null,
          owner: str(it.owner).trim(),
          tag: str(it.tag).trim(),
          note: str(it.note).trim(),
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

/** The item a thread works on: its `item`, else the id its title starts with (`P015 Gore`), and
 * how the title relates to it: `own` (the id alone), `part` (one lowercase letter, `P202a`: one
 * piece of the task, counts toward it) or `follow` (`P155W2`, `P046H`: belongs to the item, decides
 * only that it is running). */
function itemOf(t: ThreadInfo, ids: Set<string>): { id: string; kind: "own" | "part" | "follow" } | null {
  if (t.item && ids.has(t.item)) return { id: t.item, kind: "own" };
  const m = /^([A-Z]\d{3})(?!\d)(\w*)/.exec((t.title ?? "").trim());
  if (!m || !ids.has(m[1])) return null;
  return { id: m[1], kind: m[2] === "" ? "own" : /^[a-z]$/.test(m[2]) ? "part" : "follow" };
}

/** The project's threads, by item (by number), and those under no item of the plan. Fix threads
 * are left off the map altogether. */
function threadsBy(areas: PArea[], threads: ThreadInfo[], root: string) {
  const ids = new Set(areas.flatMap((a) => a.items.map((i) => i.id).filter(Boolean)));
  const mine = threads.filter((t) => norm(t.project) === norm(root) && !isFix(t)).sort((a, b) => a.number - b.number);
  const by = new Map<string, ThreadInfo[]>();
  const exact = new Set<ThreadInfo>();
  const parts = new Set<ThreadInfo>();
  const unsorted: ThreadInfo[] = [];
  for (const t of mine) {
    const hit = itemOf(t, ids);
    if (!hit) unsorted.push(t);
    else {
      (by.get(hit.id) ?? by.set(hit.id, []).get(hit.id)!).push(t);
      if (hit.kind === "own") exact.add(t);
      if (hit.kind === "part") parts.add(t);
    }
  }
  return { by, exact, parts, unsorted };
}

/** `#5 S007 Short name`: the thread's number and its title, with the item's id in front. */
export function threadLine(t: ThreadInfo): string {
  const title = t.item && !t.title.startsWith(t.item) ? `${t.item} ${t.title}` : t.title;
  return `#${t.number} ${title}`;
}

/** An item's status: the override (map.json's, then what agents set in the status file: the core
 * merges both into `override`); else a live thread, its parts and follow-ups included (running); else
 * the plan's `x`; else what its own newest thread's report says (done → done, anything else
 * finished → partial); else a delivered part (partial: the task is done when its own thread, the
 * plan or an agent says so); else the plan's `~` (partial); else todo. */
function statusOf(it: { plan: string; override: BoxStatus | null }, threads: ThreadInfo[], own: Set<ThreadInfo>, parts: Set<ThreadInfo>): BoxStatus {
  if (it.override) return it.override;
  if (threads.some((t) => t.status === "running" || t.status === "starting")) return "running";
  if (it.plan === "x") return "done";
  const last = threads.filter((t) => own.has(t)).reduce<ThreadInfo | null>((m, t) => (!m || t.number > m.number ? t : m), null);
  if (last?.report) return last.report.status === "done" ? "done" : "partial";
  if (last?.status === "done") return "partial";
  if (threads.some((t) => parts.has(t) && (t.report || t.status === "done"))) return "partial";
  return it.plan === "~" ? "partial" : "todo";
}

// --- The stage -------------------------------------------------------------------------------------

const TOP = 16;
const BOTTOM = 16;
const BW = 168;
const GAP = 5;
const PW = 140;
const PH = 50;
const GAP_AREA = 16;
/** Row pitch and the lines of text a box holds: two lines, or one when the pane is too low for 214 rows. */
const MODES = [
  { pitch: 34, lines: 2, weight: 1 },
  { pitch: 22, lines: 1, weight: 0.85 },
];
const CORE = 116;
const MID = 546;
const MAX_COLS = 8;
const MAX_SCALE = 1.25;
const WIDTHS = [168, 144, 120];

const curve = (x1: number, y1: number, x2: number, y2: number) => {
  const m = (x1 + x2) / 2;
  return `M${x1},${y1} C${m},${y1} ${m},${y2} ${x2},${y2}`;
};

/**
 * The whole map laid out: boxes in area clusters on the left and right, pills by the centre, the
 * project's circle exactly in the middle. The number of box columns and the box width are chosen
 * so the stage, scaled, fills the view best (never off the page, no scrolling); a collapsed area
 * is its pill alone and gives its rows back.
 */
export function layout(data: MapData, threads: ThreadInfo[], root: string, opts: LayoutOptions = {}): MapLayout {
  const view = opts.view ?? { w: 1920, h: 1080 };
  const collapsed = opts.collapsed ?? new Set<string>();
  const plan = areasOf(data.phases);
  const { by, exact, parts, unsorted } = threadsBy(plan, threads, root);

  interface A0 {
    key: string;
    num: string;
    name: string;
    items: { key: string; id: string; name: string; title: string; status: BoxStatus; owner: string; tag: string; note: string; needs: string[]; threads: ThreadInfo[] }[];
  }
  const areas0: A0[] = plan.map((a) => ({
    key: a.num,
    num: a.num,
    name: a.name,
    items: a.items.map((it) => {
      const ts = by.get(it.id) ?? [];
      return { key: it.key, id: it.id, name: it.name, title: it.title, status: statusOf(it, ts, exact, parts), owner: it.owner, tag: it.tag, note: it.note, needs: it.needs, threads: ts };
    }),
  }));
  const planAreas = areas0.length;
  if (unsorted.length)
    areas0.push({
      key: "unsorted",
      num: "",
      name: "Unsorted",
      items: unsorted.map((t) => ({
        key: `unsorted-${t.id}`,
        id: "",
        name: t.title,
        title: t.title,
        status: statusOf({ plan: " ", override: null }, [t], new Set([t]), new Set()),
        owner: "",
        tag: "",
        note: "",
        needs: [],
        threads: [t],
      })),
    });

  const isCollapsed = (a: A0) => collapsed.has(a.key);
  // Right side: the first areas, top to bottom, up to half the plan's items; left side: the rest,
  // and Unsorted last (as project_map.html did). Collapsing never moves an area to the other side.
  const total = areas0.slice(0, planAreas).reduce((n, a) => n + Math.max(4, a.items.length), 0);
  let cum = 0;
  let split = 0;
  for (const a of areas0.slice(0, planAreas)) {
    const w = Math.max(4, a.items.length);
    if (cum + w / 2 >= total / 2) break;
    cum += w;
    split++;
  }
  split = Math.max(planAreas > 1 ? 1 : 0, Math.min(split, planAreas));
  const rightList = areas0.slice(0, split);
  const leftList = areas0.slice(split);

  const rowsOf = (a: A0, cols: number) => Math.max(1, Math.ceil(a.items.length / cols));
  const blockH = (a: A0, cols: number, pitch: number) => (isCollapsed(a) ? PH : Math.max(PH, rowsOf(a, cols) * pitch));
  const sideH = (list: A0[], cols: number, pitch: number) => list.reduce((n, a) => n + blockH(a, cols, pitch), 0) + Math.max(0, list.length - 1) * GAP_AREA;
  const sizeOf = (cols: number, bw: number, pitch: number) => ({
    w: 2 * (cols * bw + (cols - 1) * GAP) + MID,
    h: Math.max(340, TOP + Math.max(sideH(leftList, cols, pitch), sideH(rightList, cols, pitch)) + BOTTOM),
  });

  // The columns and widths that give the largest scale; among near-equals, fewer and wider.
  const widest = Math.max(1, ...areas0.filter((a) => !isCollapsed(a)).map((a) => a.items.length));
  let best = { cols: 1, bw: BW, mode: MODES[0], k: 0, score: 0 };
  for (let cols = 1; cols <= Math.min(MAX_COLS, widest); cols++) {
    for (const bw of WIDTHS) {
      for (const mode of MODES) {
        const s = sizeOf(cols, bw, mode.pitch);
        const k = Math.min(MAX_SCALE, view.w / s.w, view.h / s.h);
        const score = k * mode.weight;
        if (score > best.score * 1.02) best = { cols, bw, mode, k, score };
      }
    }
  }
  const { cols: COLS, bw } = best;
  const PITCH = best.mode.pitch;
  const { w: W, h: H } = sizeOf(COLS, bw, PITCH);
  const TW = COLS * bw + (COLS - 1) * GAP;
  const span = H - TOP - BOTTOM;
  const bh = PITCH - 4;
  const cy = H / 2;

  const sides = [
    { list: leftList, x0: 12, spine: 12 + TW + 11, pill: 12 + TW + 11 + 18, left: true },
    { list: rightList, x0: W - 12 - TW, spine: W - 12 - TW - 11, pill: W - 12 - TW - 11 - 18 - PW, left: false },
  ];
  const curves: MapLayout["curves"] = [];
  const segments: MapLayout["segments"] = [];
  const areas: MapArea[] = [];

  for (const s of sides) {
    let y = TOP + (span - sideH(s.list, COLS, PITCH)) / 2;
    for (const a0 of s.list) {
      const index = areas0.indexOf(a0);
      const folded = isCollapsed(a0);
      const h = blockH(a0, COLS, PITCH);
      const mid = y + h / 2;
      const rows = rowsOf(a0, COLS);
      const top = y + (h - rows * PITCH) / 2;
      const boxes: MapBox[] = folded
        ? []
        : a0.items.map((it, k) => ({
            key: it.key,
            id: it.id,
            name: it.name,
            title: it.title,
            status: it.status,
            owner: it.owner,
            gate: /^gate/i.test(it.tag),
            tag: it.tag,
            note: it.note,
            needs: it.needs,
            threads: it.threads,
            area: index,
            x: s.x0 + (k % COLS) * (bw + GAP),
            y: top + Math.floor(k / COLS) * PITCH,
            w: bw,
            h: bh,
          }));
      if (!folded) {
        // The spine, with a tick per row to the cluster's edge.
        if (rows > 1) segments.push({ x1: s.spine, y1: top + bh / 2, x2: s.spine, y2: top + (rows - 1) * PITCH + bh / 2, area: index, w: 2 });
        for (let r = 0; r < rows; r++) {
          const yy = top + r * PITCH + bh / 2;
          segments.push({ x1: s.spine, y1: yy, x2: s.left ? s.x0 + TW : s.x0, y2: yy, area: index, w: 1.5 });
        }
      }
      const count = (st: BoxStatus) => a0.items.filter((i) => i.status === st).length;
      const area: MapArea = {
        key: a0.key || "unsorted",
        num: a0.num,
        name: a0.name,
        index,
        done: count("done"),
        running: count("running"),
        partial: count("partial"),
        todo: count("todo"),
        skipped: count("skipped"),
        total: a0.items.length,
        threads: a0.items.reduce((n, i) => n + i.threads.length, 0),
        collapsed: folded,
        side: s.left ? "left" : "right",
        x: s.pill,
        y: mid - PH / 2,
        w: PW,
        h: PH,
        boxes,
      };
      areas.push(area);
      const pillEdge = s.left ? area.x + PW : area.x;
      if (!folded) curves.push({ d: curve(pillEdge, mid, s.spine, mid), area: index, w: 2.5 });
      curves.push({ d: curve(s.left ? W / 2 - CORE / 2 : W / 2 + CORE / 2, cy, pillEdge, mid), area: index, w: 3 });
      y += h + GAP_AREA;
    }
  }
  areas.sort((a, b) => a.index - b.index);

  const planBoxes = areas0.slice(0, planAreas).flatMap((a) => a.items);
  return {
    w: W,
    h: H,
    scale: best.k,
    cols: COLS,
    boxW: bw,
    lines: best.mode.lines,
    center: { x: W / 2 - CORE / 2, y: cy - CORE / 2, w: CORE, h: CORE, name: data.name, now: data.now, done: planBoxes.filter((i) => i.status === "done").length, total: planBoxes.length },
    areas,
    curves,
    segments,
  };
}
