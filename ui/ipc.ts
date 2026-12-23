// The window's side of Ember's core (GitHub\Workstation\Desktop\Modules\Ember\core): its commands go through Shell's
// `module_call("ember", …)`, a thread's conversation through `module_stream("ember", "chat", …)`;
// what changes comes as events. The same on the desktop and on a paired phone.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Access, Catalog, Choices } from "./catalog";
import type { Card } from "./dispatch";
import type { Division } from "./divisions";
import type { Batch } from "./evals";
import type { MapData } from "./map";
import { moduleCall, saveSettings, shell, type Settings } from "@shell/shell.svelte";

export type Status = "starting" | "running" | "idle" | "attention" | "done" | "blocked" | "failed" | "limited" | "exited";
export type Role = "worker" | "manual" | "orchestrator" | "evaluator";
export type SeatRole = "orchestrator" | "evaluator";

export interface Report {
  status: string;
  summary: string;
  details?: string;
  at: number;
}

export interface ThreadInfo {
  id: number;
  number: number;
  role: Role;
  /** Whose model it runs on. */
  provider: string;
  access: Access;
  /** Claude only; "" for the others. */
  account: string;
  /** The project it belongs to: the known project its folder is in, else its own folder. */
  project: string;
  /** The item of the project's plan it works under, when it was started for one. */
  item: string | null;
  oldTitle?: string;
  origin: string | null;
  /** The chat that proposed it, and the card it was started from. */
  parent: number | null;
  card?: number;
  title: string;
  cwd: string;
  sessionId: string;
  status: Status;
  busy: boolean;
  /** The section of the project's reports it works on: `D01 S01`. */
  section?: string;
  /** Cut short in the lists. */
  report: Report | null;
  startedAt: number;
  statusAt: number;
  launch: number;
  model: string | null;
  effort: string | null;
  usage: Usage | null;
  archived: boolean;
  retired?: boolean;
  /** What it is doing now, in a few words. */
  doing?: string;
  /** Its task list: done, of how many. */
  tasks?: [number, number];
  /** Subagents and background commands running. */
  background: number;
  /** The last usage limit it hit (kept, stale, after the reset until it works again). */
  limit: Limit | null;
  /** When it last did or said anything (ms). */
  activityAt: number;
  /** When it was last given a message (ms). */
  promptAt: number;
}

export interface Limit {
  seenAt: number;
  /** When it resets (ms), when Claude Code said; else 5 hours after seenAt. */
  resetsAt: number | null;
}

export interface Usage {
  /** Tokens in the context at the last message. */
  context: number;
  window: number | null;
  /** USD so far in this session. */
  cost: number;
}

/** A chat that will go on by itself at a time. */
export interface Wake {
  id: number;
  thread: number;
  at: number;
  prompt: string;
  why: string;
  after: number[];
  auto: boolean;
}

export type Account = { id: string; label: string; configDir: string | null; [k: string]: unknown };

/** Ember's fields of the shared settings file (Shell owns the file, the app's name and `modules`). */
export interface EmberSettings extends Settings {
  accounts: Account[];
  claudePath: string;
  codexPath?: string | null;
  agyPath?: string | null;
  skipPermissions: boolean;
  extraArgs: string[];
  projectDir: string | null;
  defaultModel: string | null;
  defaultEffort: string | null;
  resumeAfterLimit?: boolean;
  moveWhenLimited?: boolean;
  /** The projects the switcher offers. */
  projects?: Project[];
}

/** The settings as Ember reads them: the very object Shell holds, so an edit shows everywhere. */
export function settings(): EmberSettings | null {
  return shell.settings as EmberSettings | null;
}

export interface Project {
  name: string;
  path: string;
  [k: string]: unknown;
}

/** Ember's start data (its part of Shell's `init`). */
export interface InitData {
  threads: ThreadInfo[];
  saved: ThreadInfo[];
  cards: Card[];
  wakes: Wake[];
  evals: Batch[];
  places: Places;
  catalog: Catalog;
  choices: Choices;
  port: number;
  dataDir: string;
  /** Where threads start when no project is chosen. */
  home: string;
}

/** Token counts and their price at the API's rates (USD). */
export interface Totals {
  input: number;
  output: number;
  cacheWrite: number;
  cacheRead: number;
  cost: number;
}

export interface LimitWindow {
  /** 0..1; 0 once its reset has passed. */
  utilization: number;
  resetsAt: number;
}

export interface Limits {
  fiveHour: LimitWindow | null;
  sevenDay: LimitWindow | null;
  /** When the CLI reported them (ms). */
  seenAt: number;
}

export interface UsageDay {
  date: string;
  tokens: number;
  cost: number;
}

export interface AccountUsage {
  id: string;
  label: string;
  limits: Limits | null;
  sessionFrom: number;
  session: Totals;
  month: Totals;
}

export interface UsageView {
  accounts: AccountUsage[];
  /** Every provider's tokens in the last 16 weeks, oldest first; days with nothing left out. */
  days: UsageDay[];
  /** Accounts whose limits are being asked for. */
  refreshing: string[];
  /** The first reading of the transcripts is still going. */
  scanning: boolean;
}

/** The other providers' limits (Codex, Gemini) and balances (DeepSeek). */
export interface Quota {
  id: string;
  label: string;
  fiveHour?: LimitWindow;
  sevenDay?: LimitWindow;
  balance?: string;
  seenAt: number;
}

/** A report file of a project that has no divisions. */
export interface ReportRow {
  id: string;
  title: string;
  about: string;
  at: number;
  file: string;
}

export interface Reports {
  divisions: Division[];
  files: ReportRow[];
}

export interface Folder {
  name: string;
  path: string;
  project: boolean;
}

/** What goes to the model besides the person's words (`Core::what_is_sent`). */
export interface Sent {
  provider: string;
  added: string;
  folder: string;
  tools: string[] | null;
  skills: (string | { name: string })[] | null;
  servers: { name: string; status: string }[] | null;
  agents: string[] | null;
  style: string | null;
  version: string | null;
  context: { categories?: { name: string; tokens: number }[]; totalTokens?: number; maxTokens?: number; memoryFiles?: { path: string; tokens: number }[] } | null;
}

export interface Picture {
  mediaType: string;
  data: string;
}

/** The projects as they are now: one whose folder went into another project's is that one. */
export interface Places {
  list: Project[];
  /** By the old folder. */
  moved: Record<string, string>;
}

/** A chat to open, with its first message. */
export interface Opening {
  role?: SeatRole;
  provider: string;
  model: string | null;
  effort: string | null;
  account: string | null;
  access: Access;
  cwd: string;
  text: string;
  images: Picture[];
}

/** This window's own name: several can watch one chat, each with its own place in it. */
const viewer = Math.random().toString(36).slice(2) + Date.now().toString(36);

const call = <T = void>(cmd: string, args: Record<string, unknown> = {}) => moduleCall<T>("ember", cmd, args);

export const api = {
  resumeSaved: (start: number[]) => call("resume_saved", { start }),
  open: (o: Opening) => call<number>("open_chat", { ...o }),
  send: (id: number, text: string, images: Picture[] = []) => call("chat_send", { id, text, images }),
  interrupt: (id: number) => call("chat_interrupt", { id }),
  earlier: (id: number, before: number, count: number) => call<{ from: number; events: any[] }>("chat_earlier", { id, before, count }),
  answer: (id: number, ask: string, said: { allow: boolean; answers?: Record<string, string>; message?: string }) => call("chat_answer", { id, ask, said }),
  sent: (id: number) => call<Sent>("chat_sent", { id }),
  /** Empties the context: the same chat, whose model knows nothing of what was said. */
  reset: (id: number) => call("chat_reset", { id }),
  /** Switches a thread's model, effort or access, now; the choice is kept for new chats. */
  setConfig: (id: number, c: { model?: string; effort?: string; access?: Access }) => call("set_thread_config", { id, ...c }),
  /** What new chats start with (`account: null` = the one with most room). */
  choose: (provider: string, c: { model?: string | null; effort?: string | null; access?: Access; account?: string | null }, role?: SeatRole) => call("choose", { provider, ...c, role }),
  context: (tokens: number) => call("context", { tokens }),
  move: (id: number, account?: string) => call<string>("move_thread", { id, account }),
  stop: (id: number) => call("stop_thread", { id }),
  close: (id: number) => call("close_thread", { id }),
  resume: (id: number) => call("resume_thread", { id }),
  archive: (id: number, archived: boolean) => call("archive_thread", { id, archived }),
  rename: (id: number, title: string) => call("rename_thread", { id, title }),
  runCard: (id: number) => call("card_run", { id }),
  editCard: (id: number, workers: unknown[]) => call("card_edit", { id, workers }),
  cancelCard: (id: number) => call("card_cancel", { id }),
  /** Puts a thread up for evaluation, in a batch of its own. */
  evalAdd: (id: number) => call("eval_add", { id }),
  evalSplit: (id: number, thread: number) => call("eval_split", { id, thread }),
  evalAppend: (id: number, to: number) => call("eval_append", { id, to }),
  evalDrop: (id: number, thread?: number) => call("eval_drop", { id, thread }),
  /** The very text these threads' Evaluator would get. */
  evalText: (threads: number[]) => call<string>("eval_text", { threads }),
  evaluate: (id: number) => call<number>("evaluate", { id }),
  evaluateAll: (dir: string) => call<number>("evaluate_all", { dir }),
  setWake: (id: number, at: number, prompt = "") => call("wake_set", { id, at, prompt }),
  cancelWake: (id: number) => call("wake_cancel", { id }),
  quotas: (refresh = false) => call<{ items: Quota[]; refreshing: boolean }>("quotas", { refresh }),
  reports: (dir: string) => call<Reports>("reports", { dir }),
  /** One division, with its sections' text. */
  division: (dir: string, tag: string) => call<Division>("division", { dir, tag }),
  /** Marks sections as read, on every device; none named = all of the division. */
  divisionRead: (dir: string, tag: string, sections: string[]) => call("division_read", { dir, tag, sections }),
  report: (dir: string, report: string) => call<{ title: string; text: string; folder: string }>("report", { dir, report }),
  /** A picture named in a report or a reply, as a `data:` address. */
  filePicture: (folder: string, name: string) => call<string>("file_picture", { folder, name }),
  folders: (path: string) => call<{ path: string; up: string | null; folders: Folder[] }>("folders", { path }),
  setProjects: (projects: Project[]) => call("projects_set", { projects }),
  /** The project map's data: the plan, kept until its file changes (core/src/map.rs). */
  planMap: (dir: string) => call<MapData>("plan_map", { dir }),
  saveSettings: (s: EmberSettings) => saveSettings(s),
  setProject: (dir: string) => call("set_project", { dir }),
  usageView: () => call<UsageView>("usage_view"),
  /** One tiny call on the account for its limits (uses a little of its usage). */
  usageRefresh: (account: string) => call("usage_refresh", { account }),
};

/** Listens to one of the core's events. */
export function on<T>(event: string, cb: (v: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => cb(e.payload));
}

export const onUsage = (cb: (v: UsageView) => void) => on<UsageView>("usage", cb);

let attached = 0;

/**
 * Streams a thread's conversation (the end of what it has so far first), in batches; `off` ends it.
 * Each one has a name of its own: ending the last one never ends the next, whichever comes first.
 */
export function attach(id: number, onEvents: (batch: any[]) => void): { ready: Promise<void>; off: () => void } {
  const args = { id, viewer: `${viewer}.${++attached}` };
  const ch = new Channel<any[]>();
  ch.onmessage = onEvents;
  const ready = invoke<void>("module_stream", { module: "ember", cmd: "chat", args, channel: ch });
  return { ready, off: () => void ready.then(() => call("chat_detach", args)).catch(() => {}) };
}
