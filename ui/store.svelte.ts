// Ember's state: the threads, cards and timers from the core, plus what the person chose on this
// device (kept in localStorage). The shell's part (settings, panes, theme) is in shell.svelte.ts.
import * as cat from "./catalog";
import type { Catalog, Choices, Setup } from "./catalog";
import type { Card } from "./dispatch";
import { api, settings, type Opening, type Picture, type Project, type Quota, type SeatRole, type ThreadInfo, type Wake } from "./ipc";
import * as rules from "./projects";
import { shell, keep, saved, showError, showNote, toggle } from "@shell/shell.svelte";

export { shell, keep, showError, showNote, toggle };

/** What init brought. */
export const ember = $state({ port: 0, dataDir: "", home: "" });

export const app = $state({
  ready: false,
  threads: [] as ThreadInfo[],
  cards: {} as Record<number, Card>,
  wakes: [] as Wake[],
  catalog: { providers: [] } as Catalog,
  /** What new chats start with, the same on every device. */
  choices: { provider: "claude", choices: {} } as Choices,
  quotas: [] as Quota[],
  /** Which threads the list shows: "all", one account's, or one provider's. */
  filter: saved<string>("filter", "all"),
  /** The project this device looks at: each looks where it wants to. */
  dir: saved<string>("project", ""),
  /** The current project's place and history; the other projects' wait in `views`. */
  view: rules.emptyView(),
  /** The project `view` belongs to (its folder, normalised); null before the first look. */
  root: null as string | null,
  views: saved<Record<string, rules.View>>("views", {}),
  /** The thread whose name is being edited (in the page's header). */
  renaming: null as number | null,
  /** History: the list shows the ended threads too. */
  history: saved<boolean>("history", false),
  /** The thread whose "What was sent" is open. */
  sent: null as number | null,
  now: Date.now(),
});

setInterval(() => (app.now = Date.now()), 1000);

// --- What the core tells ----------------------------------------------------------------------

export function takeThreads(n: { changed: ThreadInfo[]; gone: number[] }) {
  const by = new Map(n.changed.map((t) => [t.id, t]));
  const gone = new Set(n.gone);
  const list = app.threads.filter((t) => !gone.has(t.id)).map((t) => {
    const news = by.get(t.id);
    by.delete(t.id);
    return news ?? t;
  });
  app.threads = [...list, ...by.values()];
  fixSelection();
}

export function takeCards(cards: Card[]) {
  for (const c of cards) app.cards[c.id] = c;
}

// --- Words --------------------------------------------------------------------------------------

/** "35k", "1.2M". */
export function tokens(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1)}M`;
  if (n >= 1000) return `${Math.round(n / 1000)}k`;
  return String(n);
}

export const modelLabel = (id: string | null | undefined) => cat.modelLabel(app.catalog, id);

export function accountLabel(id: string): string {
  return settings()?.accounts.find((a) => a.id === id)?.label ?? id;
}

/** Where a thread runs, in a word: its account, or its provider when it has none. */
export function placeLabel(t: ThreadInfo): string {
  return t.account ? accountLabel(t.account) : (cat.provider(app.catalog, t.provider)?.label ?? t.provider);
}

export function elapsed(ms: number, now = app.now): string {
  const s = Math.max(0, Math.floor((now - ms) / 1000));
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  if (h < 48) return m % 60 && h < 10 ? `${h} h ${m % 60}` : `${h} h`;
  return `${Math.floor(h / 24)} d`;
}

/** "14:40", with the day when it is another one. */
export function clock(ms: number): string {
  const d = new Date(ms);
  const time = d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  return d.toDateString() === new Date(app.now).toDateString() ? time : `${d.toLocaleDateString("en-GB", { weekday: "short" })} ${time}`;
}

export const STATUS_TEXT: Record<string, string> = {
  starting: "starting",
  running: "working",
  idle: "ready",
  attention: "asks you",
  done: "done",
  blocked: "blocked",
  failed: "failed",
  limited: "usage limit",
  exited: "ended",
};

// --- Projects -----------------------------------------------------------------------------------

/** The folder this device looks at: where new chats start, and whose threads show. */
export function root(): string {
  return app.dir || settings()?.projectDir || ember.home;
}

/** The current project's threads. */
export function mine(): ThreadInfo[] {
  return rules.inProject(app.threads, root());
}

/** The list's threads: the current project's, with the filter. */
export function listed(): ThreadInfo[] {
  return mine().filter((t) => app.filter === "all" || t.account === app.filter || t.provider === app.filter);
}

export const baseName = rules.baseName;

/** The projects the switcher offers. */
export function projects(): Project[] {
  return rules.projectList(settings()?.projects ?? [], root() || null, app.threads);
}

export function projectName(dir: string): string {
  return projects().find((p) => rules.norm(p.path) === rules.norm(dir))?.name ?? baseName(dir);
}

export async function switchProject(dir: string) {
  app.dir = dir;
  keep("project", dir);
  fixSelection();
  // What starts from outside starts in the project last looked at.
  await api.setProject(dir).catch(showError);
}

export async function addProject(dir: string) {
  const s = settings();
  if (!s) return;
  if (!(s.projects ?? []).some((p) => rules.norm(p.path) === rules.norm(dir))) {
    s.projects = [...(s.projects ?? []), { name: baseName(dir), path: dir }];
    await api.setProjects($state.snapshot(s.projects)).catch(showError);
  }
  await switchProject(dir);
}

// --- The page -----------------------------------------------------------------------------------

function keepViews() {
  if (app.root !== null) keep("views", { ...app.views, [app.root]: app.view });
}

/** Keeps the view on the current project (putting the last one's away) and on threads it has. */
export function fixSelection() {
  if (!app.ready) return;
  const key = rules.norm(root());
  if (app.root === null) {
    app.view = { ...rules.emptyView(), ...app.views[key] };
  } else if (app.root !== key) {
    // The other project's view is put away and this one's comes back landed on a new chat (D18).
    app.view = rules.switchRoot(app.views, app.root, $state.snapshot(app.view), key);
    app.renaming = null;
    app.filter = "all";
    keep("filter", "all");
  }
  app.root = key;
  rules.fixView(app.view, mine());
  keepViews();
}

/** On a phone the list lies over the page: picking something puts it away. */
function leaveList() {
  if (shell.narrow) shell.leftOpen = false;
}

/** The thread shown now: the one selected, or the open Orchestrator or Evaluator. */
export function current(): ThreadInfo | undefined {
  if (app.view.page) return undefined;
  const seat = app.view.seat;
  if (seat) return seatOf(seat);
  return app.threads.find((t) => t.id === app.view.selected);
}

/** The project's Orchestrator or Evaluator, when it has one open. */
export function seatOf(role: SeatRole): ThreadInfo | undefined {
  return mine().filter((t) => t.role === role && !t.archived).sort((a, b) => b.id - a.id)[0];
}

export function openThread(id: number) {
  const t = app.threads.find((t) => t.id === id);
  if (!t) return;
  if (rules.norm(t.project) !== rules.norm(root())) {
    void switchProject(t.project).then(() => openThread(id));
    return;
  }
  if (rules.isSeat(t) && !t.archived && seatOf(t.role as SeatRole)?.id === id) return openSeat(t.role as SeatRole);
  rules.openIn(app.view, id);
  keepViews();
  leaveList();
}

export function openSeat(role: SeatRole) {
  rules.showSeatIn(app.view, role);
  keepViews();
  leaveList();
}

export function showPage(page: "map" | "reports") {
  rules.showPageIn(app.view, page);
  keepViews();
  leaveList();
}

/** Lands on the new-chat page. */
export function newThread() {
  rules.newChatIn(app.view);
  keepViews();
  leaveList();
}

/** Takes a thread out of the page (archiving it): falls back to a new chat, never to a neighbour. */
export function forgetThread(id: number) {
  const was = app.view.selected === id;
  rules.closeIn(app.view, id);
  if (was) {
    app.view.selected = null;
    app.view.page = null;
  }
  keepViews();
}

export function go(dir: "back" | "forward") {
  rules.goIn(app.view, dir, (id) => app.threads.some((t) => t.id === id));
  keepViews();
}

// --- Chats --------------------------------------------------------------------------------------

/** What an open chat runs on, as the controls show it. */
export function setupOf(t: ThreadInfo): Setup {
  return { provider: t.provider, model: t.model, effort: t.effort, account: t.account || null, access: t.access };
}

/** What a new chat starts with: the last choices, on any device. */
export function newSetup(): Setup {
  return cat.setupFor(app.catalog, app.choices, app.choices.provider);
}

/** A choice made before a chat is open: kept for the next one, everywhere. */
export function choose(s: Setup) {
  app.choices.provider = s.provider;
  app.choices.choices[s.provider] = { model: s.model, effort: s.effort, account: s.account, access: s.access };
  api.choose(s.provider, { model: s.model, effort: s.effort, account: s.account, access: s.access }).catch(showError);
}

/** Changes what an open chat runs on, from its next step (another account moves it there). */
export async function change(t: ThreadInfo, s: Setup) {
  const was = setupOf(t);
  try {
    if (s.account && s.account !== was.account && s.provider === was.provider) await api.move(t.id, s.account);
    const model = s.model && s.model !== was.model ? s.model : undefined;
    const effort = s.effort && s.effort !== was.effort ? s.effort : undefined;
    const access = s.access !== was.access ? s.access : undefined;
    if (model || effort || access) await api.setConfig(t.id, { model, effort, access });
  } catch (e) {
    showError(e);
  }
}

/** Opens a chat with its first message, and shows it. */
export async function startChat(s: Setup, text: string, images: Picture[], role?: SeatRole): Promise<number> {
  const o: Opening = { role, provider: s.provider, model: s.model, effort: s.effort, account: s.account, access: s.access, cwd: root(), text, images };
  const id = await api.open(o);
  if (role) openSeat(role);
  else {
    // The list's news of it may still be on its way.
    rules.openIn(app.view, id);
    keepViews();
  }
  return id;
}

let asked = 0;
/** The other providers' limits: asked for when something shows them, at most every few minutes. */
export function loadQuotas(refresh = false) {
  if (!refresh && Date.now() - asked < 120_000) return;
  asked = Date.now();
  api.quotas(refresh).then((v) => (app.quotas = v.items)).catch(() => {});
}
