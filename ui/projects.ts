// Projects are separate worlds. Pure rules, no window state (tested by test/projects.test.ts with
// Node alone): which threads a project lists, the list's sections, its history, the switcher's
// counts. A thread's project comes from the core.
import type { Project, ThreadInfo } from "./ipc";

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

/** The Orchestrator and the Evaluator: they have their own place at the top. */
export function isSeat(t: ThreadInfo): boolean {
  return t.role === "orchestrator" || t.role === "evaluator";
}

export function isWorking(t: ThreadInfo): boolean {
  return t.busy || t.status === "running" || t.status === "starting" || t.background > 0;
}

/** It waits for the person: a question, a blocked report, a usage limit. */
export function needsYou(t: ThreadInfo): boolean {
  return !t.archived && (t.status === "attention" || t.status === "blocked" || t.status === "limited" || t.status === "failed");
}

/** When something last happened in it. */
export function lastAt(t: ThreadInfo): number {
  return Math.max(t.activityAt || 0, t.promptAt || 0, t.report?.at || 0, t.statusAt || 0, t.startedAt || 0);
}

export interface Section {
  name: string;
  threads: ThreadInfo[];
}

/** The list: what needs the person and what works always on top, then the rest from the newest to
 * the oldest; the ended ones only with History on (`hidden` counts what it would show). */
export function sections(list: ThreadInfo[], history: boolean, now: number): { sections: Section[]; hidden: number } {
  const rest = list.filter((t) => !isSeat(t));
  const newest = (a: ThreadInfo, b: ThreadInfo) => lastAt(b) - lastAt(a) || b.number - a.number;
  const open = rest.filter((t) => !isEnded(t));
  const you = open.filter(needsYou);
  const working = open.filter((t) => !needsYou(t) && isWorking(t));
  const quiet = open.filter((t) => !needsYou(t) && !isWorking(t));
  // Ended by themselves or put away: a day's name says enough about when.
  const ended = rest.filter(isEnded).sort(newest);
  const out: Section[] = [
    { name: "Needs you", threads: you.sort(newest) },
    { name: "Working", threads: working.sort((a, b) => a.promptAt - b.promptAt) },
    { name: "Open", threads: quiet.sort(newest) },
  ];
  if (history) for (const t of ended) {
    const name = dayName(lastAt(t), now);
    const last = out[out.length - 1];
    if (last.name === name) last.threads.push(t);
    else out.push({ name, threads: [t] });
  }
  return { sections: out.filter((s) => s.threads.length), hidden: history ? 0 : ended.length };
}

/** "Ended today", "Ended yesterday", then the date. */
export function dayName(at: number, now: number): string {
  const day = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  const days = Math.round((day(now) - day(at)) / 86_400_000);
  if (days <= 0) return "Ended today";
  if (days === 1) return "Ended yesterday";
  return `Ended ${new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: days > 300 ? "numeric" : undefined })}`;
}

export interface Counts {
  working: number;
  /** Waiting for Nez: a question, a blocked report, a usage limit. */
  waiting: number;
}

function count(threads: ThreadInfo[]): Counts {
  const live = threads.filter((t) => !t.archived);
  return {
    working: live.filter((t) => !needsYou(t) && isWorking(t)).length,
    waiting: live.filter(needsYou).length,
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
  /** The project's map or its reports are shown instead of a chat. */
  page?: "map" | "reports" | null;
  /** The Orchestrator or the Evaluator is shown. */
  seat?: "orchestrator" | "evaluator" | null;
}

export function emptyView(): View {
  return { tabs: [], selected: null, back: [], forward: [], fresh: true };
}

/** Puts the shown view away under `from` and gives the one kept for `to`, landed on a new chat:
 * its tabs and history are kept, but nothing is selected or mapped until the person picks. */
export function switchRoot(views: Record<string, View>, from: string, shown: View, to: string): View {
  views[from] = { ...shown, tabs: [...shown.tabs], back: [...shown.back], forward: [...shown.forward] };
  const kept = views[to] ?? emptyView();
  return { ...kept, tabs: [...kept.tabs], back: [...kept.back], forward: [...kept.forward], selected: null, page: null, seat: null, fresh: false };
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
  view.page = null;
  view.seat = null;
}

/** Shows the project's map or reports; what was open stays underneath. */
export function showPageIn(view: View, page: "map" | "reports") {
  view.page = page;
  view.fresh = false;
}

/** Shows the chat again (a thread, or a new chat when none is selected). */
export function showChatIn(view: View) {
  view.page = null;
}

/** Shows the project's Orchestrator or Evaluator. */
export function showSeatIn(view: View, seat: "orchestrator" | "evaluator") {
  if (view.selected !== null) view.back.push(view.selected);
  view.selected = null;
  view.page = null;
  view.seat = seat;
  view.fresh = false;
}

/** Lands on a new chat: nothing selected; what was open stays in the history. */
export function newChatIn(view: View) {
  if (view.selected !== null) view.back.push(view.selected);
  view.selected = null;
  view.page = null;
  view.seat = null;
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
    view.page = null;
    view.seat = null;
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
