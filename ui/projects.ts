// Projects are separate worlds. Pure rules, no window state (tested by test/projects.test.ts with
// Node alone): which threads a project lists, the flat list, its tabs and history, the switcher's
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

/** A thread whose session is over (archived ones too): only History lists it. */
export function isEnded(t: ThreadInfo): boolean {
  return t.status === "exited" || !!t.archived;
}

/** The list as shown, with no folders: the live threads, then with History on the ended ones;
 * `hidden` counts the ended ones History would show. */
export function flat(list: ThreadInfo[], history: boolean): { live: ThreadInfo[]; ended: ThreadInfo[]; hidden: number } {
  const ended = list.filter(isEnded);
  return { live: list.filter((t) => !isEnded(t)), ended: history ? ended : [], hidden: history ? 0 : ended.length };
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

/** Puts the shown view away under `from` and gives the one kept for `to`, landed on a new chat:
 * its tabs and history are kept, but nothing is selected or mapped until the person picks. */
export function switchRoot(views: Record<string, View>, from: string, shown: View, to: string): View {
  views[from] = { ...shown, tabs: [...shown.tabs], back: [...shown.back], forward: [...shown.forward] };
  const kept = views[to] ?? emptyView();
  return { ...kept, tabs: [...kept.tabs], back: [...kept.back], forward: [...kept.forward], selected: null, map: false, fresh: false };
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

/** Shows the chat page again (a thread, or a new chat when none is selected); the map's pair. */
export function showChatIn(view: View) {
  view.map = false;
}

/** Lands on a new chat: nothing selected, no map; the tabs stay kept underneath. */
export function newChatIn(view: View) {
  view.selected = null;
  view.map = false;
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

/** Keeps a view on its project's threads: tabs of threads outside the list are dropped. */
export function fixView(view: View, threads: ThreadInfo[]) {
  const ids = new Set(threads.map((t) => t.id));
  if (view.tabs.some((id) => !ids.has(id))) view.tabs = view.tabs.filter((id) => ids.has(id));
  if (view.selected !== null && ids.has(view.selected)) {
    if (!view.tabs.includes(view.selected)) view.tabs.push(view.selected);
    view.fresh = false;
    return;
  }
  const lost = view.selected !== null;
  // Nothing selected on purpose (a new chat landing) stays nothing selected; only a lost
  // selection, or a view never shown yet, falls back to a tab or the newest thread.
  view.selected = lost || view.fresh ? (view.tabs.find((id) => ids.has(id)) ?? null) : null;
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

/** The picker's fixes: started, then open, then merged; found by id or name. */
export function pickerFixes(fixes: PlanItem[], query: string): PlanItem[] {
  const q = query.trim().toLowerCase();
  const rank = (f: PlanItem) => (f.status === "~" ? 0 : f.status === " " ? 1 : 2);
  return fixes.filter((f) => !q || `${f.id} ${f.name}`.toLowerCase().includes(q)).sort((a, b) => rank(a) - rank(b));
}

/** An item or fix id typed at the start of a name (`F003 Latest fixes`, `f003 …`), and the rest. */
export function typedId(name: string): { id: string; rest: string } | null {
  const m = /^\s*([SF]\d{3})(?![\w])[^\p{L}\p{N}]*(.*)$/iu.exec(name);
  return m ? { id: m[1].toUpperCase(), rest: m[2].trim() } : null;
}

/** What a new thread works under: an item of the plan (or none, with no plan), or a fix. */
export type Kind = "item" | "fix";

/** What a typed id picks: its kind, the id and the name left. A listed id, or any `F###` where the
 * folder keeps fixes (a new one). Unless `whole`, only once something follows the id. */
export function takeTyped(name: string, whole: boolean, known: { items: string[]; fixes: string[]; canFix: boolean }): { kind: Kind; id: string; name: string } | null {
  const t = typedId(name);
  if (!t || (!whole && !/^\s*[SF]\d{3}[^\p{L}\p{N}]/iu.test(name))) return null;
  if (known.items.includes(t.id)) return { kind: "item", id: t.id, name: t.rest };
  if (known.fixes.includes(t.id) || (known.canFix && t.id.startsWith("F"))) return { kind: "fix", id: t.id, name: t.rest };
  return null;
}

/** Why the thread can't start yet ("" when it can): the kind, then the id, then the name. */
export function startError(at: { kind: Kind | null; id: string | null; name: string; hasPlan: boolean; canFix: boolean }): string {
  if (at.canFix && !at.kind) return `Pick the kind first: ${at.hasPlan ? "a plan item" : "no item"} or a fix`;
  if (at.kind === "fix" && !at.id) return "Pick a fix, or New fix";
  if (at.hasPlan && !at.id) return "Pick the item the thread works under";
  const left = typedId(at.name);
  if (left) return `There is no ${left.id} here: pick from the list`;
  return shortNameError(at.name);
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
