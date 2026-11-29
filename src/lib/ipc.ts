// The window's side of the Rust core: commands, the thread list event, terminal streams.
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

export type Role = "master" | "worker" | "manual";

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
}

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
}

export interface InitData {
  settings: Settings;
  threads: ThreadInfo[];
  saved: ThreadInfo[];
  port: number;
  dataDir: string;
}

export const api = {
  init: () => invoke<InitData>("init"),
  startMasters: (cwd: string | null, restart: boolean) => invoke<void>("start_masters", { cwd, restart }),
  resumeSaved: () => invoke<void>("resume_saved"),
  discardSaved: () => invoke<void>("discard_saved"),
  write: (id: number, data: string) => invoke<void>("pty_write", { id, data }),
  resize: (id: number, cols: number, rows: number) => invoke<void>("pty_resize", { id, cols, rows }),
  newThread: (account: string, cwd: string | null, title: string | null = null) =>
    invoke<number>("new_thread", { account, cwd, title }),
  stop: (id: number) => invoke<void>("stop_thread", { id }),
  close: (id: number) => invoke<void>("close_thread", { id }),
  resume: (id: number) => invoke<void>("resume_thread", { id }),
  rename: (id: number, title: string) => invoke<void>("rename_thread", { id, title }),
  move: (id: number) => invoke<string>("move_thread", { id }),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  setProject: (dir: string) => invoke<void>("set_project", { dir }),
};

export function onThreads(cb: (list: ThreadInfo[]) => void): Promise<UnlistenFn> {
  return listen<ThreadInfo[]>("threads", (e) => cb(e.payload));
}

/** Streams a thread's terminal output (its buffered output first). */
export function attach(id: number, onData: (bytes: Uint8Array) => void): Promise<void> {
  const ch = new Channel<ArrayBuffer | number[]>();
  ch.onmessage = (m) => onData(m instanceof ArrayBuffer ? new Uint8Array(m) : Uint8Array.from(m));
  return invoke<void>("pty_attach", { id, channel: ch });
}

export function isRunning(t: ThreadInfo): boolean {
  return t.status !== "exited";
}

export function label(t: ThreadInfo): string {
  return t.role === "master" ? "Master" : `#${t.number} ${t.title}`;
}
