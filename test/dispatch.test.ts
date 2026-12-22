// The Dispatch Card and the notices, as the core sends them (ui/dispatch.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as d from "../ui/dispatch.ts";

const w = (x: Partial<d.Worker>): d.Worker => ({ title: "W", brief: "b", provider: "claude", model: null, effort: null, account: null, access: "full", files: [], wave: 1, thread: null, review: null, ended: null, error: null, ...x });

test("a block finds its card by the sum the core works out too", () => {
  assert.equal(d.blockKey(7, "abc"), "7:1a47e90b", "flow.rs has the same in its test");
  const said = "Here.\n```dispatch\n{\"a\":1}\n```\nPress Run.";
  assert.deepEqual(d.pieces(3, said), [{ text: "Here.\n" }, { key: d.blockKey(3, '{"a":1}') }, { text: "\nPress Run." }]);
  assert.deepEqual(d.pieces(3, "Here.\n```dispatch\n{\"a\""), [{ text: "Here.\n" }], "still being written: not shown yet");
  assert.deepEqual(d.pieces(3, "plain"), [{ text: "plain" }]);
  assert.equal(d.cardOf("ember-card 12\nThe person has it"), 12);
  assert.equal(d.cardOf("no card"), null);
});

test("waves in order, each worker with its place on the card", () => {
  const c = { workers: [w({ wave: 2 }), w({ wave: 1 }), w({ wave: 2 })] } as d.Card;
  assert.deepEqual(d.waves(c).map((g) => [g.wave, g.workers.map((x) => x.at)]), [[1, [1]], [2, [0, 2]]]);
});

test("how a worker stands", () => {
  const says = (x: Partial<d.Worker>, status = "running") => d.standing(w(x), status);
  assert.equal(says({}, "pending"), "");
  assert.equal(says({}), "waits");
  assert.equal(says({ thread: 1 }), "working");
  assert.equal(says({ thread: 1, ended: "blocked" }), "blocked");
  assert.equal(says({ thread: 1, ended: "done", review: { verdict: "asked", findings: "", at: 1 } }), "in review");
  assert.equal(says({ thread: 1, ended: "done", review: { verdict: "changes", findings: "", at: 1 } }), "changes asked");
  assert.equal(says({ error: "no account" }), "could not start");
});

test("a notice says it in its first line", () => {
  assert.deepEqual(d.notice("[Workstation] Thread #4 is done.\n\nAll of it."), { head: "Thread #4 is done.", body: "All of it." });
  assert.equal(d.notice("Thread #4"), null);
});
