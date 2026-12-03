// Projects are separate worlds. Pure rules, no window state (tested by test/projects.test.ts with
// Node alone): which threads a project lists, its tree, its tabs and history, the switcher's
// counts, and the new-thread picker. A thread's project and item come from the core.
import type { PlanItem, Project, ThreadInfo } from "./ipc";

export function norm(p: string): string {
  return p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

export function baseName(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

/** The project's threads: a thread has exactly one project. */
export function inProject(threads: ThreadInfo[], dir: string): ThreadInfo[] {
  const key = norm(dir);
  return threads.filter((t) => norm(t.project) === key);
}

/** The projects the switcher offers: the saved list, the current folder when it isn't in it, and
 * every thread's project. */
export function projectList(saved: Project[], current: string | null, threads: ThreadInfo[]): Project[] {
  const list = [...saved];
  const has = (dir: string) => list.some((p) => norm(p.path) === norm(dir));
  if (current && !has(current)) list.unshift({ name: baseName(current), path: current });
  for (const t of threads) if (!has(t.project)) list.push({ name: baseName(t.project), path: t.project });
  return list;
}

/** A thread working under a fix (`F002`, the project's FIXES.md), not an item of the plan. */
export function isFix(t: ThreadInfo): boolean {
  return /^F\d{3}\b/.test(t.item ?? t.title);
}

/** The folders listed above the root rows (worktrees) and below them (Fixes, Unsorted). */
export function groups(tr: ReturnType<typeof tree>) {
  const after = tr.folders.filter((f) => f.last);
  return { before: tr.folders.filter((f) => !f.last), after };
}

/** A project's threads in the list's groups: worktrees as folders, fix threads under Fixes, those
 * with no item under Unsorted (when others have one), the rest at the root. */
export function tree(list: ThreadInfo[], dir: string): { root: ThreadInfo[]; folders: { name: string; items: ThreadInfo[]; last?: boolean }[] } {
  const root: ThreadInfo[] = [];
  const unsorted: ThreadInfo[] = [];
  const fixes: ThreadInfo[] = [];
  const byWorktree = new Map<string, ThreadInfo[]>();
  const sorted = list.some((t) => t.item);
  for (const t of list) {
    const inside = norm(t.cwd).startsWith(norm(dir) + "\\");
    const segs = inside ? t.cwd.replace(/\//g, "\\").slice(norm(dir).length).split("\\").filter(Boolean) : [];
    if (isFix(t)) fixes.push(t);
    else if (sorted && !t.item) unsorted.push(t);
    else if (segs[0]?.toLowerCase() === ".worktrees" && segs[1]) (byWorktree.get(segs[1]) ?? byWorktree.set(segs[1], []).get(segs[1])!).push(t);
    else root.push(t);
  }
  const folders: { name: string; items: ThreadInfo[]; last?: boolean }[] = [...byWorktree].map(([name, items]) => ({ name, items }));
  if (fixes.length) folders.push({ name: "Fixes", items: fixes, last: true });
  if (unsorted.length) folders.push({ name: "Unsorted", items: unsorted, last: true });
  return { root, folders };
}

export interface Counts {
  working: number;
  /** Waiting for Nez: a question, a blocked report, a usage limit. */
  waiting: number;
}

function count(threads: ThreadInfo[]): Counts {
  const live = threads.filter((t) => !t.archived);
  return {
    working: live.filter((t) => t.status === "running" || t.status === "starting").length,
    waiting: live.filter((t) => t.status === "attention" || t.status === "blocked" || t.status === "limited").length,
  };
}

export function counts(threads: ThreadInfo[], dir: string): Counts {
  return count(inProject(threads, dir));
}

/** Every project but the current one, together. */
export function elsewhere(threads: ThreadInfo[], current: string): Counts {
  const key = norm(current);
  return count(threads.filter((t) => norm(t.project) !== key));
}

// --- Tabs and history, one set per project ---------------------------------------------------

export interface View {
  /** The threads open as tabs, in order. */
  tabs: number[];
  selected: number | null;
  back: number[];
  forward: number[];
  /** Never shown with threads: it opens the newest one. */
  fresh: boolean;
  /** The project's map is shown instead of the selected thread. */
  map?: boolean;
}

export function emptyView(): View {
  return { tabs: [], selected: null, back: [], forward: [], fresh: true };
}

/** Puts the shown view away under `from` and gives the one kept for `to`. */
export function switchRoot(views: Record<string, View>, from: string, shown: View, to: string): View {
  views[from] = { ...shown, tabs: [...shown.tabs], back: [...shown.back], forward: [...shown.forward] };
  const kept = views[to] ?? emptyView();
  return { ...kept, tabs: [...kept.tabs], back: [...kept.back], forward: [...kept.forward] };
}

/** Shows a thread in its tab, opening one after the current tab when it has none. */
export function openIn(view: View, id: number) {
  if (!view.tabs.includes(id)) {
    const at = view.selected === null ? -1 : view.tabs.indexOf(view.selected);
    view.tabs.splice(at < 0 ? view.tabs.length : at + 1, 0, id);
  }
  if (view.selected !== id && view.selected !== null) {
    view.back.push(view.selected);
    view.forward = [];
  }
  view.selected = id;
  view.fresh = false;
  view.map = false;
}

/** Shows the project's map; the tabs stay as they are. */
export function showMapIn(view: View) {
  view.map = true;
  view.fresh = false;
}

export function closeIn(view: View, id: number) {
  const i = view.tabs.indexOf(id);
  if (i < 0) return;
  view.tabs.splice(i, 1);
  if (view.selected === id) view.selected = view.tabs[Math.min(i, view.tabs.length - 1)] ?? null;
}

export function goIn(view: View, dir: "back" | "forward", exists: (id: number) => boolean) {
  const from = dir === "back" ? view.back : view.forward;
  const to = dir === "back" ? view.forward : view.back;
  while (from.length) {
    const id = from.pop()!;
    if (!exists(id)) continue;
    if (view.selected !== null) to.push(view.selected);
    if (!view.tabs.includes(id)) view.tabs.push(id);
    view.selected = id;
    view.map = false;
    break;
  }
}

/** Keeps a view on its project's threads. `waiting`: the list isn't all there yet (saved threads
 * not brought back), so nothing is dropped. */
export function fixView(view: View, threads: ThreadInfo[], waiting: boolean) {
  const ids = new Set(threads.map((t) => t.id));
  if (!waiting && view.tabs.some((id) => !ids.has(id))) view.tabs = view.tabs.filter((id) => ids.has(id));
  if (view.selected !== null && ids.has(view.selected)) {
    if (!view.tabs.includes(view.selected)) view.tabs.push(view.selected);
    view.fresh = false;
    return;
  }
  const lost = view.selected !== null;
  view.selected = view.tabs.find((id) => ids.has(id)) ?? null;
  if (view.selected === null && (view.fresh || lost)) {
    const newest = threads.filter((t) => !t.archived).sort((a, b) => b.number - a.number)[0];
    if (newest) {
      view.tabs.push(newest.id);
      view.selected = newest.id;
    }
  }
  if (ids.size) view.fresh = false;
}

/** The one list of tabs kept before projects were apart, shared out. */
export function viewsFromTabs(tabs: number[], threads: ThreadInfo[]): Record<string, View> {
  const views: Record<string, View> = {};
  const order = [...threads].filter((t) => tabs.includes(t.id)).sort((a, b) => tabs.indexOf(a.id) - tabs.indexOf(b.id));
  for (const t of order) {
    const v = (views[norm(t.project)] ??= emptyView());
    v.tabs.push(t.id);
  }
  return views;
}

// --- The new-thread picker -------------------------------------------------------------------

const NAME_WORDS = 4;
const NAME_CHARS = 40;

/** The Now items first, then started, open and done ones; `query` matches id, name or area. */
export function pickerItems(items: PlanItem[], query: string): PlanItem[] {
  const q = query.trim().toLowerCase();
  const rank = (i: PlanItem) => (i.now && i.status !== "x" ? 0 : i.status === "~" ? 1 : i.status === " " ? 2 : 3);
  return items.filter((i) => !q || `${i.id} ${i.name} ${i.area}`.toLowerCase().includes(q)).sort((a, b) => rank(a) - rank(b));
}

/** A short name to start with, from an item's name. */
export function suggestName(name: string): string {
  const words = name.split(/[,;:(]/)[0].trim().split(/\s+/).slice(0, NAME_WORDS);
  while (words.length > 1 && (words.join(" ").length > NAME_CHARS || /^(and|or|the|a|an|of|to|with|in|into|for|on|at|from)$/i.test(words[words.length - 1]))) words.pop();
  return words.join(" ").slice(0, NAME_CHARS);
}

/** Why a short name won't do ("" when it will). */
export function shortNameError(name: string): string {
  const n = name.trim();
  if (!n) return "A short name is needed";
  return n.split(/\s+/).length > NAME_WORDS || n.length > NAME_CHARS ? `At most ${NAME_WORDS} words and ${NAME_CHARS} characters` : "";
}
