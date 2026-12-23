// Where a device is in the app: four pages (the phone's bottom bar), and what is opened on top of them,
// which Back takes away again. On the desktop "chats" is the Orchestrator, with the list beside it; on a
// phone it is the list, and the Orchestrator opens on top. Pure: test/nav.test.ts.

export type Page = "chats" | "evaluator" | "reports" | "usage";
export type Over = { kind: "thread"; id: number } | { kind: "orchestrator" } | { kind: "new" } | { kind: "report"; id: string; title: string } | { kind: "division"; id: string; at?: string } | { kind: "map" };

export interface Nav {
  page: Page;
  over: Over[];
}

export const start = (): Nav => ({ page: "chats", over: [] });

/** A page, with nothing on top. */
export function toPage(n: Nav, page: Page) {
  n.page = page;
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

/** Back: what is on top goes, then the page goes to the chats. False: nothing is left to close. */
export function back(n: Nav): boolean {
  if (n.over.length) n.over = n.over.slice(0, -1);
  else if (n.page !== "chats") n.page = "chats";
  else return false;
  return true;
}

/** Threads that are gone are not gone back to. */
export function keepThreads(n: Nav, exists: (id: number) => boolean) {
  if (n.over.some((o) => o.kind === "thread" && !exists(o.id))) n.over = n.over.filter((o) => o.kind !== "thread" || exists(o.id));
}

/** A window made wide: Quotas and Reports are in its right pane (returned: which one to show there), and
 * the Orchestrator is the page itself. */
export function widen(n: Nav): "usage" | "reports" | null {
  if (n.over.some((o) => o.kind === "orchestrator")) n.over = n.over.filter((o) => o.kind !== "orchestrator");
  if (n.page !== "usage" && n.page !== "reports") return null;
  const side = n.page;
  n.page = "chats";
  return side;
}
