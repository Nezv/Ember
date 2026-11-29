// The window's state: threads from the core, plus what the person chose (kept in localStorage).
import type { Settings, ThreadInfo } from "./ipc";
import { resolve, type Resolved, type ThemeChoice } from "./theme";

/** A pane's account id, or both side by side. */
export type Mode = string;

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

const themeChoice = saved<ThemeChoice>("theme", "system");

export const app = $state({
  ready: false,
  settings: null as Settings | null,
  threads: [] as ThreadInfo[],
  saved: [] as ThreadInfo[],
  mode: saved<Mode>("mode", "split"),
  split: saved<number>("split", 0.5),
  collapsed: saved<Record<string, boolean>>("collapsed", {}),
  /** The thread shown in each account's pane. */
  selected: {} as Record<string, number>,
  themeChoice,
  theme: resolve(themeChoice) as Resolved,
  error: "",
  now: Date.now(),
});

setInterval(() => (app.now = Date.now()), 1000);

export function threadsOf(account: string): ThreadInfo[] {
  const list = app.threads.filter((t) => t.account === account);
  return list.sort((a, b) => (a.role === "master" ? -1 : b.role === "master" ? 1 : a.number - b.number));
}

/** Keeps every pane's selection on a thread that exists (its Master by default). */
export function fixSelection() {
  for (const acc of app.settings?.accounts ?? []) {
    const list = threadsOf(acc.id);
    if (!list.some((t) => t.id === app.selected[acc.id])) {
      const master = list.find((t) => t.role === "master") ?? list[0];
      if (master) app.selected[acc.id] = master.id;
      else delete app.selected[acc.id];
    }
  }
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
  return `${h}h${String(m % 60).padStart(2, "0")}`;
}

export const STATUS_TEXT: Record<string, string> = {
  starting: "starting",
  running: "running",
  idle: "idle",
  attention: "needs you",
  done: "done",
  blocked: "blocked",
  failed: "failed",
  limited: "usage limit",
  exited: "ended",
};
