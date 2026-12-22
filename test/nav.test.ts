// Moving through the app the way Android does (ui/nav.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as n from "../ui/nav.ts";

test("a page of the bottom bar opens with nothing on top; Back goes all the way home, then out", () => {
  const v = n.start();
  n.toTab(v, "threads");
  n.push(v, { kind: "thread", id: 4 });
  n.push(v, { kind: "report", id: "thread:4", title: "R" });
  assert.equal(n.top(v)?.kind, "report");
  assert.ok(n.back(v));
  assert.deepEqual(n.top(v), { kind: "thread", id: 4 });
  assert.ok(n.back(v));
  assert.deepEqual([v.page, v.tab, v.over], ["chat", "threads", []]);
  assert.ok(n.back(v));
  assert.equal(v.tab, "orchestrator");
  assert.equal(n.back(v), false);
  n.push(v, { kind: "config" });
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
