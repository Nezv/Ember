// Ember's state: the threads, cards and timers from the core, plus what the person chose on this
// device (kept in localStorage). The shell's part (settings, panes, theme) is in shell.svelte.ts.
import * as cat from "./catalog";
import type { Catalog, Choices, Setup } from "./catalog";
import type { Card } from "./dispatch";
import { api, settings, type Opening, type Picture, type Places, type Project, type Quota, type Reports, type SeatRole, type ThreadInfo, type Wake } from "./ipc";
import { unread } from "./divisions";
import * as evals from "./evals";
import * as nav from "./nav";
import * as rules from "./projects";
import { shell, keep, saved, showError, showNote, toggle } from "@shell/shell.svelte";

/** What the desktop's right pane shows. */
export type Side = "usage" | "reports";

export { shell, keep, showError, showNote, toggle };

/** What init brought. */
export const ember = $state({ port: 0, dataDir: "", home: "" });

export const app = $state({
  ready: false,
  threads: [] as ThreadInfo[],
  cards: {} as Record<number, Card>,
  wakes: [] as Wake[],
  evals: [] as evals.Batch[],
  places: { list: [], moved: {} } as Places,
  /** The Evaluate pop-up is open. */
  evaluating: false,
  catalog: { providers: [] } as Catalog,
  /** What new chats start with, the same on every device. */
  choices: { provider: "claude", choices: {} } as Choices,
  quotas: [] as Quota[],
  /** The project's reports: its divisions, with what is unread in them. */
  reports: { divisions: [], files: [] } as Reports,
  /** Which threads the list shows: "all", one account's, or one provider's. */
  filter: saved<string>("filter", "all"),
  /** The project this device looks at: each looks where it wants to. */
  dir: saved<string>("project", ""),
  /** Where this device is: the page, and what is open on top. */
  nav: nav.start(),
  side: saved<Side>("side", "usage"),
  /** The message box is being typed in on a phone: the rest makes room. */
  writing: false,
  /** The thread whose name is being edited (in the page's header). */
  renaming: null as number | null,
  /** History: the list shows the ended threads too. */
  history: saved<boolean>("history", false),
  /** The divisions folded in the list, each as its project and tag. (Duet kept an object under
   *  this name, and a device that ran it still has it.) */
  folded: [saved<unknown>("folded", [])].flat().filter((k) => typeof k === "string"),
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
  // One just opened may still be on its way here.
  if (gone.size) nav.keepThreads(app.nav, (id) => !gone.has(id));
}

export function takeCards(cards: Card[]) {
  for (const c of cards) app.cards[c.id] = c;
}

// --- Words --------------------------------------------------------------------------------------

/** "35k", "1.2M". */
export function tokens(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1).replace(".0", "")}M`;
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

/** The same with its provider: "Claude · Main", "Codex". */
export function placeName(provider: string, account?: string | null): string {
  const name = cat.provider(app.catalog, provider)?.label ?? { claude: "Claude", codex: "Codex", gemini: "Gemini", deepseek: "DeepSeek" }[provider] ?? provider;
  return provider === "claude" && account ? `${name} · ${accountLabel(account)}` : name;
}

/** Not the first of the Claude accounts: its mark is paler. */
export const secondAccount = (id?: string | null) => (settings()?.accounts.findIndex((a) => a.id === id) ?? 0) > 0;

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
  const dir = app.dir || settings()?.projectDir || ember.home;
  return Object.entries(app.places.moved).find(([old]) => rules.norm(old) === rules.norm(dir))?.[1] ?? dir;
}

const foldKey = (tag: string) => `${rules.norm(root())}|${tag}`;
export const isFolded = (tag?: string) => tag !== undefined && app.folded.includes(foldKey(tag));
export function fold(tag: string) {
  const key = foldKey(tag);
  app.folded = app.folded.includes(key) ? app.folded.filter((k) => k !== key) : [...app.folded, key];
  keep("folded", app.folded);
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
  return rules.projectList(app.places.list, root() || null, app.threads);
}

export function projectName(dir: string): string {
  return projects().find((p) => rules.norm(p.path) === rules.norm(dir))?.name ?? baseName(dir);
}

/** Another project: its chats. */
export async function switchProject(dir: string) {
  app.dir = dir;
  keep("project", dir);
  app.filter = "all";
  keep("filter", "all");
  app.renaming = null;
  nav.toPage(app.nav, "chats");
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

export const goPage = (p: nav.Page) => nav.toPage(app.nav, p);
/** The Orchestrator's chat (on a phone on top of the list), or the Evaluator's page. */
export function goSeat(role: SeatRole) {
  nav.toPage(app.nav, role === "evaluator" ? "evaluator" : "chats");
  if (role === "orchestrator" && shell.narrow) open({ kind: "orchestrator" });
}
/** The desktop's right pane: a page's button opens it there, and closes it when it shows already. */
export function showSide(id: Side) {
  const shows = shell.rightOpen && app.side === id;
  app.side = id;
  keep("side", id);
  if (shows || !shell.rightOpen) toggle("rightOpen");
}
export const open = (o: nav.Over) => nav.push(app.nav, o);
export const goBack = () => nav.back(app.nav);

/** The project's Orchestrator or Evaluator, when it has one open. */
export function seatOf(role: SeatRole): ThreadInfo | undefined {
  return mine().filter((t) => t.role === role && !t.archived).sort((a, b) => b.id - a.id)[0];
}

/** The chat shown now: a thread on top, or the Orchestrator's. */
export function current(): ThreadInfo | undefined {
  const o = nav.top(app.nav);
  if (o?.kind === "thread") return app.threads.find((t) => t.id === o.id);
  if (o ? o.kind === "orchestrator" : app.nav.page === "chats" && !shell.narrow) return seatOf("orchestrator");
  return undefined;
}

export function openThread(id: number) {
  const t = app.threads.find((t) => t.id === id);
  if (t && rules.norm(t.project) !== rules.norm(root())) {
    void switchProject(t.project).then(() => openThread(id));
    return;
  }
  if (t?.role === "orchestrator" && seatOf("orchestrator")?.id === id) return goSeat("orchestrator");
  open({ kind: "thread", id });
}

/** Takes a thread out of the page (archived, removed). */
export function forgetThread(id: number) {
  nav.keepThreads(app.nav, (x) => x !== id);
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

/** What a seat starts with, or would after "Start afresh". */
export const seatSetup = (role: SeatRole): Setup => cat.seatSetup(app.catalog, app.choices, role);

let saving = 0;
let latest: cat.Choices | null = null;

/** The choices as the core has them. While this window's own are on their way, an answer to an
 * earlier one must not undo a later one: the last to come is taken when all have arrived. */
export function takeChoices(c: cat.Choices) {
  if (saving) latest = c;
  else app.choices = c;
}
let line: Promise<unknown> = Promise.resolve();
/** One after the other: two at once could be kept in the wrong order, and the earlier choice would win. */
function saveChoice(save: () => Promise<unknown>) {
  saving++;
  line = line.then(save).catch(showError).finally(() => {
    if (--saving || !latest) return;
    app.choices = latest;
    latest = null;
  });
}

/** A seat's own choice, on every device; an open one changes with it. */
export function chooseSeat(role: SeatRole, s: Setup) {
  const t = seatOf(role);
  (app.choices.seats ??= {})[role] = { provider: s.provider, model: s.model, effort: s.effort, account: s.account, access: s.access };
  if (t) void change(t, s);
  else saveChoice(() => api.choose(s.provider, { model: s.model, effort: s.effort, account: s.account, access: s.access }, role));
}

export function setContext(tokens: number) {
  app.choices.context = tokens;
  saveChoice(() => api.context(tokens));
}

/** A choice made before a chat is open: kept for the next one, everywhere. */
export function choose(s: Setup) {
  app.choices.provider = s.provider;
  app.choices.choices[s.provider] = { model: s.model, effort: s.effort, account: s.account, access: s.access };
  saveChoice(() => api.choose(s.provider, { model: s.model, effort: s.effort, account: s.account, access: s.access }));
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
  if (role === "orchestrator") goSeat(role);
  else if (role) open({ kind: "thread", id });
  else nav.replace(app.nav, { kind: "thread", id });
  return id;
}

/** The project's evaluations. */
export const evaluations = () => evals.shown(app.evals, (p) => rules.norm(p) === rules.norm(root()), (id) => app.threads.find((t) => t.id === id));

/** Puts a thread up for evaluation, and shows what waits. */
export function awaitEvaluation(id: number) {
  api.evalAdd(id).then(() => (app.evaluating = app.nav.page !== "evaluator" || !!nav.top(app.nav))).catch(showError);
}

/** How many threads are done and wait for a look in the project. */
export const waitingCount = () => evaluations().waiting.reduce((n, w) => n + w.ready, 0);

/** The project's reports as they are now. They are files, and agents write in them at any time. */
export function loadReports() {
  const dir = root();
  api.reports(dir).then((r) => {
    if (dir === root() && JSON.stringify(r) !== JSON.stringify(app.reports)) app.reports = r;
  }).catch(() => {});
}
export const unreadReports = () => app.reports.divisions.some((d) => unread(d));

let asked = 0;
/** The other providers' limits: asked for when something shows them, at most every few minutes. */
export function loadQuotas(refresh = false) {
  if (!refresh && Date.now() - asked < 120_000) return;
  asked = Date.now();
  api.quotas(refresh).then((v) => (app.quotas = v.items)).catch(() => {});
}
