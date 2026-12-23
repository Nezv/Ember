// Projects are separate worlds. Pure rules, no window state (tested by test/projects.test.ts with
// Node alone): which threads a project lists, the list's sections, the switcher's
// counts. A thread's project comes from the core.
import type { Division } from "./divisions";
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

/** The plan's ids a title starts with (`P370 `, `S012-S014 `), which say nothing to a person. */
export function idsOf(title: string): string {
  const m = /^(?:[A-Z]\d{3}[a-z]?(?![A-Za-z0-9])[\s:·,–-]*)+/.exec(title)?.[0] ?? "";
  return m.length < title.length ? m : "";
}

/** What a chat is called: its title's words. */
export const nameOf = (t: { title: string }): string => t.title.slice(idsOf(t.title).length);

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
  /** The division it stands for (`D01`); "" for the threads of none. */
  tag?: string;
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

/** The division a thread works on (`D02`): its own section's, else the one whose report it wrote most of. */
export function divisionOf(t: ThreadInfo, divisions: Division[]): string {
  const own = t.section?.slice(0, 3);
  if (own && divisions.some((d) => d.tag === own)) return own;
  let best = "";
  let most = 0;
  for (const d of divisions) {
    const n = d.sections.filter((s) => s.by === t.number).length;
    if (n > most) [best, most] = [d.tag, n];
  }
  return best;
}

/** The list by the project's divisions, in their order; in each, what needs the person, what works, the open
 * and the ended. The threads of no division come last, but first while one of them is open: it is not to be
 * looked for under everything that ended. A project without divisions has the list by state. */
export function byDivision(list: ThreadInfo[], divisions: Division[], history: boolean, now: number): { sections: Section[]; hidden: number } {
  const flat = sections(list, history, now);
  if (!divisions.length) return flat;
  const all = flat.sections.flatMap((s) => s.threads);
  const none = { name: "No division", tag: "", threads: all.filter((t) => !divisionOf(t, divisions)) };
  const out: Section[] = divisions.map((d) => ({ name: d.name, tag: d.tag, threads: all.filter((t) => divisionOf(t, divisions) === d.tag) }));
  if (none.threads.some((t) => !isEnded(t))) out.unshift(none);
  else out.push(none);
  return { sections: out.filter((s) => s.threads.length), hidden: flat.hidden };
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
