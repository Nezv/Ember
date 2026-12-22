// The evaluations that wait, as the core keeps them (core/src/evals.rs). Pure: test/evals.test.ts.
import type { ThreadInfo } from "./ipc";

export interface Batch {
  id: number;
  project: string;
  threads: number[];
  /** waiting, sent or done. */
  status: string;
  evaluator: number | null;
  result: string | null;
  at: number;
}

/** A thread's work is over for now: there is something to judge (`evals::ended`). */
export function ended(t: ThreadInfo | undefined): boolean {
  return !!t && !t.busy && !t.background && t.promptAt > 0 && !["starting", "running", "attention", "limited"].includes(t.status);
}

export interface Shown {
  waiting: { batch: Batch; ready: number }[];
  past: Batch[];
  /** Waiting batches with something ended in them. */
  ready: number;
}

/** A project's batches: the waiting ones in their order, the sent ones newest first. */
export function shown(batches: Batch[], mine: (project: string) => boolean, thread: (id: number) => ThreadInfo | undefined): Shown {
  const own = batches.filter((b) => mine(b.project));
  const waiting = own.filter((b) => b.status === "waiting").map((batch) => ({ batch, ready: batch.threads.filter((t) => ended(thread(t))).length }));
  return { waiting, past: own.filter((b) => b.status !== "waiting").sort((a, b) => b.at - a.at), ready: waiting.filter((w) => w.ready).length };
}
