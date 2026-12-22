// The window's side of Ember's core (GitHub\Ember\core): its commands go through Shell's
// `module_call("ember", …)`, a thread's conversation through `module_stream("ember", "chat", …)`;
// the thread list and the usage come as events.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { MapData } from "./map";
import { moduleCall, saveSettings, shell, type Settings } from "@shell/shell.svelte";

export type Status =
  | "starting"
  | "running"
  | "idle"
  | "attention"
  | "done"
  | "blocked"
  | "failed"
  | "limited"
  | "exited";

export type Role = "worker" | "manual";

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
  account: string;
  /** The project it belongs to: the known project its folder is in (or the one it was assigned
   * to by hand when it ran in Tandem's), else its own folder. */
  project: string;
  /** The item of the project's plan it works under; null = Unsorted, or no plan. */
  item: string | null;
  /** The title it had before it was sorted into an item. */
  oldTitle?: string;
  origin: string | null;
  parent: number | null;
  title: string;
  cwd: string;
  task: string | null;
  sessionId: string;
  status: Status;
  busy: boolean;
  report: Report | null;
  startedAt: number;
  statusAt: number;
  launch: number;
  model: string | null;
  effort: string | null;
  usage: Usage | null;
  /** Put away: its session ended, listed under Archived. */
  archived: boolean;
  /** A finished worker whose process Ember ended; a message resumes it (sent only when true). */
  retired?: boolean;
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

export const EFFORTS = ["low", "medium", "high", "xhigh", "max"] as const;
export const MODELS = [
  { id: "opus", label: "Opus 5.6", note: "The most capable, for complex work" },
  { id: "sonnet", label: "Sonnet 5.6", note: "Fast and strong, for everyday work" },
  { id: "haiku", label: "Haiku", note: "The fastest, for quick tasks" },
];

export type Account = { id: string; label: string; configDir: string | null; [k: string]: unknown };


/** Ember's fields of the shared settings file (Shell owns the file, the app's name and `modules`). */
export interface EmberSettings extends Settings {
  accounts: Account[];
  claudePath: string;
  skipPermissions: boolean;
  extraArgs: string[];
  projectDir: string | null;
  defaultModel: string | null;
  defaultEffort: string | null;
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
  port: number;
  dataDir: string;
  /** Where threads start when no project is chosen. */
  home: string;
}

/** One item of a project's plan (`ws progress --json`). */
export interface PlanItem {
  id: string;
  name: string;
  /** "x" done, "~" started, " " open. */
  status: string;
  /** On the plan's Now line. */
  now: boolean;
  area: string;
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
  /** The last 16 weeks, oldest first; days with nothing left out. */
  days: UsageDay[];
}

export interface UsageView {
  accounts: AccountUsage[];
  /** Accounts whose limits are being asked for. */
  refreshing: string[];
  /** The first reading of the transcripts is still going. */
  scanning: boolean;
}

const call = <T = void>(cmd: string, args: Record<string, unknown> = {}) => moduleCall<T>("ember", cmd, args);

export const api = {
  station: <T>(path: string, body: Record<string,unknown>) => call<T>("workstation",{path,body}),
  resumeSaved: (start: number[]) => call("resume_saved", { start }),
  detach: (id: number) => call("chat_detach", { id }),
  /** Switches a thread (or, with none, only the defaults for new threads). */
  setConfig: (id: number | null, model: string | null, effort: string | null) =>
    call("set_thread_config", { id, model, effort }),
  discardSaved: () => call("discard_saved"),
  send: (id: number, text: string, images: { mediaType: string; data: string }[] = []) => call("chat_send", { id, text, images }),
  interrupt: (id: number) => call("chat_interrupt", { id }),
  newThread: (account: string, cwd: string | null, item: string | null = null, title: string | null = null) =>
    call<number>("new_thread", { account, cwd, item, title }),
  planItems: (dir: string) => call<PlanItem[]>("plan_items", { dir }),
  /** The fixes of the folder's project (FIXES.md) and the id a new one would take (null: no project). */
  fixes: (dir: string) => call<{ fixes: PlanItem[]; next: string | null }>("fixes", { dir }),
  /** The project map's data: the plan as `ws progress --json` reads it (core/src/map.rs). */
  planMap: (dir: string) => call<MapData>("plan_map", { dir }),
  stop: (id: number) => call("stop_thread", { id }),
  close: (id: number) => call("close_thread", { id }),
  resume: (id: number) => call("resume_thread", { id }),
  archive: (id: number, archived: boolean) => call("archive_thread", { id, archived }),
  rename: (id: number, title: string) => call("rename_thread", { id, title }),
  move: (id: number) => call<string>("move_thread", { id }),
  saveSettings: (s: EmberSettings) => saveSettings(s),
  setProject: (dir: string) => call("set_project", { dir }),
  usageView: () => call<UsageView>("usage_view"),
  /** One tiny call on the account for its limits (uses a little of its usage). */
  usageRefresh: (account: string) => call("usage_refresh", { account }),
};

export function onUsage(cb: (v: UsageView) => void): Promise<UnlistenFn> {
  return listen<UsageView>("usage", (e) => cb(e.payload));
}

export function onThreads(cb: (list: ThreadInfo[]) => void): Promise<UnlistenFn> {
  return listen<ThreadInfo[]>("threads", (e) => cb(e.payload));
}

/** Streams a thread's conversation events (what it has so far first), in batches. */
export function attach(id: number, onEvents: (batch: any[]) => void): Promise<void> {
  const ch = new Channel<any[]>();
  ch.onmessage = onEvents;
  return invoke<void>("module_stream", { module: "ember", cmd: "chat", args: { id }, channel: ch });
}

export function isRunning(t: ThreadInfo): boolean {
  return t.status !== "exited";
}

export function label(t: ThreadInfo): string {
  return `#${t.number} ${t.title}`;
}
