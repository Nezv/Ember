// The Dispatch Card as the core keeps it (core/src/flow.rs): workers the Orchestrator proposes and
// the person runs. Pure: tested by test/dispatch.test.ts with Node alone.
import type { Access } from "./catalog";

export interface Review {
  /** asked, pass, changes or unverified. */
  verdict: string;
  findings: string;
  at: number;
}

export interface Worker {
  title: string;
  brief: string;
  provider: string;
  model: string | null;
  effort: string | null;
  account: string | null;
  access: Access;
  files: string[];
  wave: number;
  thread: number | null;
  review: Review | null;
  /** done, blocked, failed or stopped. */
  ended: string | null;
  error: string | null;
}

export interface Card {
  id: number;
  thread: number;
  project: string;
  summary: string;
  /** pending, running, done or cancelled. */
  status: string;
  review: boolean;
  workers: Worker[];
  at: number;
  key?: string;
  /** Why the next wave waits for the person. */
  held?: string;
}

const BLOCK = "```dispatch";

/** FNV-1a of a block's text, as `flow.rs::block_key` works it out: how a block finds its card. */
export function blockKey(thread: number, body: string): string {
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(body)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return `${thread}:${h.toString(16).padStart(8, "0")}`;
}

export type Piece = { text: string } | { key: string };

/** A reply cut at its `dispatch` blocks: the words between, and each block's card by its key. */
export function pieces(thread: number, said: string): Piece[] {
  const out: Piece[] = [];
  let rest = said;
  for (;;) {
    const from = rest.indexOf(BLOCK);
    if (from < 0) break;
    const body = rest.slice(from + BLOCK.length);
    const to = body.indexOf("```");
    if (rest.slice(0, from).trim()) out.push({ text: rest.slice(0, from) });
    // Still being written: nothing of it is shown yet.
    if (to < 0) return out;
    out.push({ key: blockKey(thread, body.slice(0, to).trim()) });
    rest = body.slice(to + 3);
  }
  if (rest.trim() || !out.length) out.push({ text: rest });
  return out;
}

/** The card a tool call made, from its answer's first line ("ember-card 12"). */
export function cardOf(result: string | undefined): number | null {
  const m = /^ember-card (\d+)/.exec(result ?? "");
  return m ? Number(m[1]) : null;
}

/** The waves of a card, in order, each with its workers and their places. */
export function waves(c: Card): { wave: number; workers: { at: number; w: Worker }[] }[] {
  const by = new Map<number, { at: number; w: Worker }[]>();
  c.workers.forEach((w, at) => by.set(w.wave, [...(by.get(w.wave) ?? []), { at, w }]));
  return [...by.entries()].sort((a, b) => a[0] - b[0]).map(([wave, workers]) => ({ wave, workers }));
}

/** How a worker stands, in a word. */
export function standing(w: Worker, status: string): string {
  if (w.error) return "could not start";
  if (w.review?.verdict === "asked") return "in review";
  if (w.review) return { pass: "passed", changes: "changes asked", unverified: "unverified" }[w.review.verdict] ?? w.review.verdict;
  if (w.ended) return w.ended;
  if (w.thread !== null) return "working";
  return status === "pending" ? "" : status === "cancelled" ? "not started" : "waits";
}

export const NOTICE = "[Workstation] ";

/** A notice's first line, which says it all, and the rest behind it. */
export function notice(text: string): { head: string; body: string } | null {
  if (!text.startsWith(NOTICE)) return null;
  const said = text.slice(NOTICE.length);
  const end = said.indexOf("\n");
  return end < 0 ? { head: said, body: "" } : { head: said.slice(0, end), body: said.slice(end).trim() };
}
