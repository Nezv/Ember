// Ember's state: threads from the core, plus what the person chose (kept in localStorage).
// The shell's part (settings, panes, theme, the error toast) is in shell/shell.svelte.ts.
import type { Chat } from "./chat.svelte";
import { api, MODELS, settings, type Project, type ThreadInfo } from "./ipc";
import * as rules from "./projects";
import { shell, keep, saved, showError, toggle } from "@shell/shell.svelte";

export { shell, keep, showError, toggle };

/** What init brought. */
export const ember = $state({
  port: 0,
  dataDir: "",
  home: "",
});

export const app = $state({
  ready: false,
  seat: null as "Orchestration" | "Evaluator" | null,
  connected: false,
  threads: [] as ThreadInfo[],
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
  /** The thread whose name is being edited (in the page's header). */
  renaming: null as number | null,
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
  const preset = MODELS.find(({ id }) => id === m);
  if (preset) return preset.label;
  const version = /^claude-(opus|sonnet|haiku|fable)-(\d+)-(\d+)$/.exec(m);
  if (version) return `${version[1][0].toUpperCase()}${version[1].slice(1)} ${version[2]}.${version[3]}`;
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

/** The list's threads (the current project's, with the account filter), newest first. */
export function listed(): ThreadInfo[] {
  const list = mine().filter((t) => app.filter === "all" || t.account === app.filter);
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

// --- The page ---------------------------------------------------------------------------------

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
    // The other project's view is put away and this one's comes back landed on a new chat:
    // its own list, nothing selected, no filter left over from the previous project.
    app.view = rules.switchRoot(app.views, app.root, $state.snapshot(app.view), key);
    app.renaming = null;
    app.filter = "all";
    keep("filter", "all");
  }
  app.root = key;
  rules.fixView(app.view, mine());
  keepViews();
}

/** Shows one of the current project's threads. */
export function openThread(id: number) {
  app.seat = null;
  const t = app.threads.find((t) => t.id === id);
  if (t && rules.norm(t.project) !== rules.norm(root())) return;
  rules.openIn(app.view, id);
  keepViews();
}

/** Shows the current project's map in the middle. */
export function showMap() {
  app.seat = null;
  rules.showMapIn(app.view);
  keepViews();
}

/** Shows the chat page again (Threads in the tool row: the selected thread, or a new chat). */
export function showChat() {
  app.seat = null;
  rules.showChatIn(app.view);
  keepViews();
}

/** Takes a thread out of the page (archiving it): falls back to a new chat, never to a neighbour. */
export function forgetThread(id: number) {
  const was = app.view.selected === id;
  rules.closeIn(app.view, id);
  if (was) {
    app.view.selected = null;
    app.view.map = false;
  }
  keepViews();
}

export function go(dir: "back" | "forward") {
  app.seat = null;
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

/** Lands on the new-chat page: the composer there asks the account, model and effort, the kind
 * and item, and the short name, and sends the first message. */
export function newThread() {
  app.seat = null;
  rules.newChatIn(app.view);
  keepViews();
}

/** Starts a thread and opens it; returns its id (the new-chat page then sends its first message). */
export async function startThread(account: string, dir: string, item: string | null = null, name: string | null = null) {
  const id = await api.newThread(account, dir, item, name);
  openThread(id);
  return id;
}
