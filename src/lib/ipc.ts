// The window's side of the Rust core: commands, the thread list event, conversation streams.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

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
  { id: "opus", label: "Opus", note: "The most capable, for complex work" },
  { id: "sonnet", label: "Sonnet", note: "Fast and strong, for everyday work" },
  { id: "haiku", label: "Haiku", note: "The fastest, for quick tasks" },
];

export interface Account {
  id: string;
  label: string;
  configDir: string | null;
}

export interface Settings {
  appName: string;
  accounts: Account[];
  claudePath: string;
  skipPermissions: boolean;
  extraArgs: string[];
  projectDir: string | null;
  defaultModel: string | null;
  defaultEffort: string | null;
  /** The projects the switcher at the bottom of the left pane offers. */
  projects?: Project[];
}

export interface Project {
  name: string;
  path: string;
  [k: string]: unknown;
}

export interface InitData {
  settings: Settings;
  threads: ThreadInfo[];
  saved: ThreadInfo[];
  port: number;
  dataDir: string;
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

export const api = {
  init: () => invoke<InitData>("init"),
  resumeSaved: (start: number[]) => invoke<void>("resume_saved", { start }),
  detach: (id: number) => invoke<void>("chat_detach", { id }),
  /** Switches a thread (or, with none, only the defaults for new threads). */
  setConfig: (id: number | null, model: string | null, effort: string | null) =>
    invoke<void>("set_thread_config", { id, model, effort }),
  discardSaved: () => invoke<void>("discard_saved"),
  send: (id: number, text: string) => invoke<void>("chat_send", { id, text }),
  interrupt: (id: number) => invoke<void>("chat_interrupt", { id }),
  newThread: (account: string, cwd: string | null, title: string | null = null) =>
    invoke<number>("new_thread", { account, cwd, title }),
  stop: (id: number) => invoke<void>("stop_thread", { id }),
  close: (id: number) => invoke<void>("close_thread", { id }),
  resume: (id: number) => invoke<void>("resume_thread", { id }),
  archive: (id: number, archived: boolean) => invoke<void>("archive_thread", { id, archived }),
  rename: (id: number, title: string) => invoke<void>("rename_thread", { id, title }),
  move: (id: number) => invoke<string>("move_thread", { id }),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  setProject: (dir: string) => invoke<void>("set_project", { dir }),
  usageView: () => invoke<UsageView>("usage_view"),
  /** One tiny call on the account for its limits (uses a little of its usage). */
  usageRefresh: (account: string) => invoke<void>("usage_refresh", { account }),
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
  return invoke<void>("chat_attach", { id, channel: ch });
}

export function isRunning(t: ThreadInfo): boolean {
  return t.status !== "exited";
}

export function label(t: ThreadInfo): string {
  return `#${t.number} ${t.title}`;
}
