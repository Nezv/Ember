// Where a device is in the app, as Android has it: four pages in the bottom bar, three tabs on the chat
// page, and what is opened on top of them, which Back takes away again. Pure: test/nav.test.ts.

export type Page = "chat" | "projects" | "reports" | "usage";
export type Tab = "orchestrator" | "evaluator" | "threads";
export type Over = { kind: "thread"; id: number } | { kind: "new" } | { kind: "report"; id: string; title: string } | { kind: "map" } | { kind: "config" };

export interface Nav {
  page: Page;
  tab: Tab;
  over: Over[];
}

export const start = (): Nav => ({ page: "chat", tab: "orchestrator", over: [] });

/** A button of the bottom bar: its page, with nothing on top. */
export function toPage(n: Nav, page: Page) {
  n.page = page;
  n.over = [];
}

export function toTab(n: Nav, tab: Tab) {
  n.page = "chat";
  n.tab = tab;
  n.over = [];
}

export const top = (n: Nav): Over | undefined => n.over[n.over.length - 1];

const same = (a: Over, b: Over) => a.kind === b.kind && (a as { id?: unknown }).id === (b as { id?: unknown }).id;

/** Opens something on top; what is open somewhere below comes up again instead of twice. */
export function push(n: Nav, o: Over) {
  n.over = [...n.over.filter((x) => !same(x, o)), o].slice(-12);
}

/** The new thread takes the place of the page it was started from. */
export function replace(n: Nav, o: Over) {
  n.over = [...n.over.slice(0, -1).filter((x) => !same(x, o)), o];
}

/** Back: what is on top goes, then the chat page, then its first tab. False: nothing is left to close. */
export function back(n: Nav): boolean {
  if (n.over.length) n.over = n.over.slice(0, -1);
  else if (n.page !== "chat") n.page = "chat";
  else if (n.tab !== "orchestrator") n.tab = "orchestrator";
  else return false;
  return true;
}

/** Threads that are gone are not gone back to. */
export function keepThreads(n: Nav, exists: (id: number) => boolean) {
  if (n.over.some((o) => o.kind === "thread" && !exists(o.id))) n.over = n.over.filter((o) => o.kind !== "thread" || exists(o.id));
}
