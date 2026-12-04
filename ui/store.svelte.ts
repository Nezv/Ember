// Ember's state: threads from the core, plus what the person chose (kept in localStorage).
// The shell's part (settings, panes, theme, the error toast) is in shell/shell.svelte.ts.
import type { Chat } from "./chat.svelte";
import { api, settings, type PlanItem, type Project, type ThreadInfo } from "./ipc";
import * as rules from "./projects";
import { shell, keep, saved, showError, toggle } from "@shell/shell.svelte";

export { shell, keep, showError, toggle };

/** What init brought and the resume dialog's ticks. */
export const ember = $state({
  port: 0,
  dataDir: "",
  home: "",
  pickSaved: {} as Record<number, boolean>,
  /** The thread whose final report the left pane shows (from the map). */
  report: null as number | null,
  /** The new-thread dialog, while it is open: the plan's items, the project's fixes and the id a
   * new fix would take (null: the folder is in no project). */
  picking: null as { account: string; dir: string; items: PlanItem[]; fixes: PlanItem[]; nextFix: string | null } | null,
});

export const app = $state({
  ready: false,
  threads: [] as ThreadInfo[],
  saved: [] as ThreadInfo[],
  /** Which threads the list shows: every account's, or one account's. */
  filter: saved<string>("filter", "all"),
  /** The account the New thread dialog starts on: the last one picked there. */
  newOn: saved<string>("newOn", ""),
  /** The current project's tabs, selected thread and history; the other projects' wait in
   * `views`, as each was left. */
  view: rules.emptyView(),
  /** The project `view` belongs to (its folder, normalised); null before the first look. */
  root: null as string | null,
  views: saved<Record<string, rules.View>>("views", {}),
  /** The left pane's search. */
  query: "",
  /** The thread whose name is being edited (in the page's header). */
  renaming: null as number | null,
  searching: false,
  /** History: the list shows the ended threads too. */
  history: saved<boolean>("history", false),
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
  return settings()?.accounts.find((a) => a.id === id)?.label ?? id;
}

/** The current project's folder: where new threads start, and whose threads show. */
export function root(): string {
  return settings()?.projectDir || ember.home;
}

/** The current project's threads. */
export function mine(): ThreadInfo[] {
  return rules.inProject(app.threads, root());
}

/** The list's threads (the current project's, the account filter and the search), newest first. */
export function listed(): ThreadInfo[] {
  const q = app.query.trim().toLowerCase();
  const list = mine().filter(
    (t) =>
      (app.filter === "all" || t.account === app.filter) &&
      (!q || t.title.toLowerCase().includes(q) || `#${t.number}` === q || String(t.number) === q),
  );
  return list.sort((a, b) => b.number - a.number);
}

export const baseName = rules.baseName;

/** The projects the switcher offers. */
export function projects(): Project[] {
  return rules.projectList(settings()?.projects ?? [], settings()?.projectDir ?? null, app.threads);
}

export function projectName(dir: string): string {
  return projects().find((p) => rules.norm(p.path) === rules.norm(dir))?.name ?? baseName(dir);
}

// --- Tabs ----------------------------------------------------------------------------------

function keepViews() {
  if (app.root !== null) keep("views", { ...app.views, [app.root]: app.view });
}

/** Keeps the view on the current project (putting the last one's away) and on threads it has. */
export function fixSelection() {
  if (!app.ready) return;
  const key = rules.norm(root());
  if (app.root === null) {
    // The one list of tabs kept before projects were apart.
    const old = saved<number[]>("tabs", []);
    if (!Object.keys(app.views).length && old.length && app.threads.length) app.views = rules.viewsFromTabs(old, app.threads);
    app.view = { ...rules.emptyView(), ...app.views[key] };
  } else if (app.root !== key) {
    app.view = rules.switchRoot(app.views, app.root, $state.snapshot(app.view), key);
    app.renaming = null;
    app.query = "";
    ember.report = null;
  }
  app.root = key;
  // Not while saved threads wait to be brought back: their tabs come back with them.
  rules.fixView(app.view, mine(), app.saved.length > 0);
  keepViews();
}

/** Shows one of the current project's threads in its tab. */
export function openThread(id: number) {
  const t = app.threads.find((t) => t.id === id);
  if (t && rules.norm(t.project) !== rules.norm(root())) return;
  rules.openIn(app.view, id);
  keepViews();
}

/** Shows the current project's map in the middle. */
export function showMap() {
  rules.showMapIn(app.view);
  keepViews();
}

export function closeTab(id: number) {
  rules.closeIn(app.view, id);
  keepViews();
}

export function go(dir: "back" | "forward") {
  rules.goIn(app.view, dir, (id) => app.threads.some((t) => t.id === id));
  keepViews();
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
  const accounts = settings()?.accounts ?? [];
  return accounts.some((a) => a.id === app.newOn) ? app.newOn : (accounts[0]?.id ?? "");
}

/** A new thread in the current project: the dialog asks the account, the item or fix it works
 * under (none in a folder with no plan) and a short name, before anything starts. */
export async function newThread(account = newOn()) {
  try {
    const dir = root();
    const [items, fixes] = await Promise.all([api.planItems(dir), api.fixes(dir)]);
    ember.picking = { account, dir, items, fixes: fixes.fixes, nextFix: fixes.next };
  } catch (e) {
    showError(e);
  }
}

/** Starts it and opens it in a tab. */
export async function startThread(account: string, dir: string, item: string | null = null, name: string | null = null) {
  openThread(await api.newThread(account, dir, item, name));
}
