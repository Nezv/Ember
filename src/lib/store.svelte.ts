// The window's state: threads from the core, plus what the person chose (kept in localStorage).
import type { Chat } from "./chat.svelte";
import type { Settings, ThreadInfo } from "./ipc";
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

/** The list's threads, newest first. */
export function listed(): ThreadInfo[] {
  const list = app.threads.filter((t) => app.filter === "all" || t.account === app.filter);
  return list.sort((a, b) => b.number - a.number);
}

/** Keeps the selection on a thread that exists (the newest by default). */
export function fixSelection() {
  if (app.threads.some((t) => t.id === app.selected)) return;
  const first = [...app.threads].sort((a, b) => b.number - a.number)[0];
  app.selected = first ? first.id : null;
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
