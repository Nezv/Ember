// What the Evaluate pop-up shows (ui/evals.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as e from "../ui/evals.ts";

const t = (id: number, status: string, x = {}) => ({ id, status, busy: false, background: 0, promptAt: 1, ...x }) as any;
const b = (id: number, threads: number[], status = "waiting", project = "A"): e.Batch => ({ id, threads, status, project, evaluator: null, result: null, at: id });

test("a batch is ready by the threads that have ended; the project's own, sent ones newest first", () => {
  const threads = [t(1, "done"), t(2, "running", { busy: true }), t(3, "exited"), t(4, "idle", { background: 1 }), t(5, "limited")];
  const s = e.shown([b(1, [1, 2]), b(2, [2, 4, 5]), b(3, [3], "done"), b(4, [3], "sent"), b(5, [1], "waiting", "B")], (p) => p === "A", (id) => threads.find((x) => x.id === id));
  assert.deepEqual(s.waiting.map((w) => [w.batch.id, w.ready]), [[1, 1], [2, 0]]);
  assert.deepEqual(s.past.map((x) => x.id), [4, 3]);
  assert.equal(s.ready, 1);
  assert.equal(e.ended(undefined), false);
});
