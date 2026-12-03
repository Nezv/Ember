// The window's state: threads from the core, plus what the person chose (kept in localStorage).
import type { Chat } from "./chat.svelte";
import { api, type Project, type Settings, type ThreadInfo } from "./ipc";
import { resolve, type Resolved, type ThemeChoice } from "./theme";

function saved<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}

export function keep(key: string, value: unknown) {
  localStorage.setItem(key, JSON.stringify(value));
}

const themeChoice = saved<ThemeChoice>("theme", "light");

export const app = $state({
  ready: false,
  settings: null as Settings | null,
  threads: [] as ThreadInfo[],
  saved: [] as ThreadInfo[],
  /** The thread the chat shows. */
  selected: null as number | null,
  /** Which threads the list shows: every account's, or one account's. */
  filter: saved<string>("filter", "all"),
  /** The account "New thread" starts on. */
  newOn: saved<string>("newOn", ""),
  /** The threads open as tabs, in order. */
  tabs: saved<number[]>("tabs", []),
  /** The left pane's search, and the folders folded in its tree. */
  query: "",
  /** The thread whose name is being edited (in the page's header). */
  renaming: null as number | null,
  searching: false,
  folded: saved<Record<string, boolean>>("folded", {}),
  leftOpen: saved<boolean>("leftOpen", true),
  rightOpen: saved<boolean>("rightOpen", true),
  themeChoice,
  theme: resolve(themeChoice) as Resolved,
  error: "",
  now: Date.now(),
});

setInterval(() => (app.now = Date.now()), 1000);

/** The chat shown now, for the side pane (its to-do list). */
export const shown = $state({ chat: null as Chat | null });

/** "35k", "1.2M". */
export function tokens(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1)}M`;
  if (n >= 1000) return `${Math.round(n / 1000)}k`;
  return String(n);
}

export function modelLabel(id: string | null | undefined): string {
  if (!id) return "Default";
  const m = id.toLowerCase();
  for (const name of ["opus", "sonnet", "haiku", "fable"]) if (m.includes(name)) return name[0].toUpperCase() + name.slice(1);
  return id;
}

export function accountLabel(id: string): string {
  return app.settings?.accounts.find((a) => a.id === id)?.label ?? id;
}

/** The list's threads (the account filter and the search), newest first. */
export function listed(): ThreadInfo[] {
  const q = app.query.trim().toLowerCase();
  const list = app.threads.filter(
    (t) =>
      (app.filter === "all" || t.account === app.filter) &&
      (!q || t.title.toLowerCase().includes(q) || `#${t.number}` === q || String(t.number) === q),
  );
  return list.sort((a, b) => b.number - a.number);
}

// --- Projects ------------------------------------------------------------------------------

function norm(p: string): string {
  return p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

export function baseName(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

/** The projects the switcher offers: the saved list, and the current folder if it isn't in it. */
export function projects(): Project[] {
  const list = [...(app.settings?.projects ?? [])];
  const dir = app.settings?.projectDir;
  if (dir && !list.some((p) => norm(p.path) === norm(dir))) list.unshift({ name: baseName(dir), path: dir });
  return list;
}

/** The project a folder is in (the longest match), or none. */
export function projectOf(cwd: string): Project | undefined {
  const c = norm(cwd);
  let best: Project | undefined;
  for (const p of projects()) {
    const n = norm(p.path);
    if ((c === n || c.startsWith(n + "\\")) && (!best || n.length > norm(best.path).length)) best = p;
  }
  return best;
}

/** The current project's threads, in the tree's groups: worktrees as folders, the rest at the root.
 * Threads in no known project are listed under "Other folders" in every project. */
export function tree(list: ThreadInfo[]): { root: ThreadInfo[]; folders: { name: string; items: ThreadInfo[] }[] } {
  const dir = app.settings?.projectDir;
  const root: ThreadInfo[] = [];
  const groups = new Map<string, ThreadInfo[]>();
  const add = (name: string, t: ThreadInfo) => (groups.get(name) ?? groups.set(name, []).get(name)!).push(t);
  for (const t of list) {
    const p = projectOf(t.cwd);
    if (!dir || (p && norm(p.path) === norm(dir))) {
      const segs = dir ? t.cwd.slice(dir.length).split(/[\\/]/).filter(Boolean) : [];
      if (segs[0]?.toLowerCase() === ".worktrees" && segs[1]) add(segs[1], t);
      else root.push(t);
    } else if (!p) add("Other folders", t);
  }
  return { root, folders: [...groups].map(([name, items]) => ({ name, items })) };
}

// --- Tabs ----------------------------------------------------------------------------------

const history = { back: [] as number[], forward: [] as number[] };
export const nav = $state({ back: 0, forward: 0 });

function remember(from: number | null) {
  if (from !== null) history.back.push(from);
  history.forward = [];
  nav.back = history.back.length;
  nav.forward = 0;
}

/** Shows a thread in its tab, opening one after the current tab when it has none. */
export function openThread(id: number) {
  if (!app.tabs.includes(id)) {
    const at = app.selected === null ? -1 : app.tabs.indexOf(app.selected);
    app.tabs.splice(at < 0 ? app.tabs.length : at + 1, 0, id);
    keep("tabs", app.tabs);
  }
  if (app.selected !== id) remember(app.selected);
  app.selected = id;
}

export function closeTab(id: number) {
  const i = app.tabs.indexOf(id);
  if (i < 0) return;
  app.tabs.splice(i, 1);
  keep("tabs", app.tabs);
  if (app.selected === id) app.selected = app.tabs[Math.min(i, app.tabs.length - 1)] ?? null;
}

export function go(dir: "back" | "forward") {
  const from = dir === "back" ? history.back : history.forward;
  const to = dir === "back" ? history.forward : history.back;
  while (from.length) {
    const id = from.pop()!;
    if (!app.threads.some((t) => t.id === id)) continue;
    if (app.selected !== null) to.push(app.selected);
    if (!app.tabs.includes(id)) {
      app.tabs.push(id);
      keep("tabs", app.tabs);
    }
    app.selected = id;
    break;
  }
  nav.back = history.back.length;
  nav.forward = history.forward.length;
}

/** Keeps tabs and the selection on threads that exist (a tab of the newest by default). */
export function fixSelection() {
  const ids = new Set(app.threads.map((t) => t.id));
  // Not while saved threads wait to be brought back: their tabs come back with them.
  if (app.ready && !app.saved.length && app.tabs.some((id) => !ids.has(id))) {
    app.tabs = app.tabs.filter((id) => ids.has(id));
    keep("tabs", app.tabs);
  }
  if (app.selected !== null && ids.has(app.selected)) {
    if (!app.tabs.includes(app.selected)) openThread(app.selected);
    return;
  }
  const open = app.tabs.find((id) => ids.has(id));
  const first = open ?? [...app.threads].filter((t) => !t.archived).sort((a, b) => b.number - a.number)[0]?.id;
  app.selected = null;
  if (first !== undefined) openThread(first);
}

export function showError(e: unknown) {
  app.error = String(e);
  setTimeout(() => {
    if (app.error === String(e)) app.error = "";
  }, 6000);
}

export function elapsed(ms: number): string {
  const s = Math.max(0, Math.floor((app.now - ms) / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 48) return `${h}h${String(m % 60).padStart(2, "0")}`;
  return `${Math.floor(h / 24)}d`;
}

export const STATUS_TEXT: Record<string, string> = {
  starting: "starting",
  running: "working",
  idle: "ready",
  attention: "needs you",
  done: "done",
  blocked: "blocked",
  failed: "failed",
  limited: "usage limit",
  exited: "ended",
};

/** The account "New thread" starts on: the chosen one, or the first. */
export function newOn(): string {
  const accounts = app.settings?.accounts ?? [];
  return accounts.some((a) => a.id === app.newOn) ? app.newOn : (accounts[0]?.id ?? "");
}

/** Starts a thread in the current project and opens it in a tab. */
export async function newThread(account = newOn()) {
  try {
    openThread(await api.newThread(account, app.settings?.projectDir ?? null));
  } catch (e) {
    showError(e);
  }
}

export function toggle(which: "leftOpen" | "rightOpen") {
  app[which] = !app[which];
  keep(which, app[which]);
}
