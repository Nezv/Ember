// Moving through the app (ui/nav.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as n from "../ui/nav.ts";

test("a page of the bottom bar opens with nothing on top; Back goes all the way home, then out", () => {
  const v = n.start();
  n.toPage(v, "evaluator");
  n.push(v, { kind: "thread", id: 4 });
  n.push(v, { kind: "report", id: "thread:4", title: "R" });
  assert.equal(n.top(v)?.kind, "report");
  assert.ok(n.back(v));
  assert.deepEqual(n.top(v), { kind: "thread", id: 4 });
  assert.ok(n.back(v));
  assert.deepEqual([v.page, v.over], ["evaluator", []]);
  assert.ok(n.back(v));
  assert.equal(v.page, "chats");
  assert.equal(n.back(v), false);
  n.push(v, { kind: "new" });
  n.toPage(v, "usage");
  assert.deepEqual([v.page, v.over], ["usage", []]);
});

test("nothing is open twice, and a thread that is gone is not gone back to", () => {
  const v = n.start();
  for (const id of [1, 2, 1]) n.push(v, { kind: "thread", id });
  assert.deepEqual(v.over, [{ kind: "thread", id: 2 }, { kind: "thread", id: 1 }]);
  n.keepThreads(v, (id) => id !== 1);
  assert.deepEqual(v.over, [{ kind: "thread", id: 2 }]);
  n.push(v, { kind: "new" });
  n.replace(v, { kind: "thread", id: 3 });
  assert.deepEqual(v.over.map((o) => (o as any).id), [2, 3]);
});

test("a window made wide: its Quotas and Reports go to the pane, the Orchestrator is the page itself", () => {
  const v = n.start();
  n.toPage(v, "reports");
  assert.equal(n.widen(v), "reports");
  assert.equal(v.page, "chats");
  n.push(v, { kind: "orchestrator" });
  n.push(v, { kind: "thread", id: 1 });
  assert.equal(n.widen(v), null);
  assert.deepEqual(v.over, [{ kind: "thread", id: 1 }]);
  n.toPage(v, "evaluator");
  assert.equal(n.widen(v), null);
  assert.equal(v.page, "evaluator", "a page of its own on both");
});
