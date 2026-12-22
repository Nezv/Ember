// The Dispatch Card's buttons (ui/dispatch.ts): what Run, Save, Remove and the options post.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as d from "../ui/dispatch.ts";
import { FALLBACK } from "../ui/catalog.ts";

// A proposal as the bridge's `get_proposals_for_role` sends it (workers already normalised).
const proposal = (): d.Proposal => ({
  id: 7,
  status: "pending",
  auto_review: true,
  project: "C:\\G\\Ember",
  job_ids: [],
  workers: [
    { title: "UI", brief: "Do the UI", provider: "claude", model: "opus", effort: "xhigh", account: "sub", cwd: "C:\\G\\Ember", sandbox: "workspace-write", context_window: "", files: ["ui/Station.svelte", "ui/catalog.ts"], item: "", worktree: "" },
    { title: "Logs", brief: "Read the logs", provider: "codex", model: "gpt-6.1-terra", effort: "ultra", account: "auto", cwd: "C:\\G\\Shell", sandbox: "read-only", context_window: "500k", files: [], item: "", worktree: "" },
    { title: "Map", brief: "Check the map", provider: "gemini", model: "gemini-4-carbon", effort: "medium", cwd: "active", sandbox: "workspace-write", files: ["ui/map.ts"] },
  ],
});

test("Run posts every worker with its provider, model, effort, account, cwd, sandbox and files", () => {
  const body = d.runPayload(proposal());
  assert.equal(body.id, 7);
  assert.equal(body.auto_review, true);
  assert.deepEqual(
    body.workers.map((w) => [w.provider, w.model, w.effort, w.account, w.cwd, w.sandbox, w.files]),
    [
      ["claude", "opus", "xhigh", "sub", "C:\\G\\Ember", "workspace-write", ["ui/Station.svelte", "ui/catalog.ts"]],
      ["codex", "gpt-6.1-terra", "ultra", "auto", "C:\\G\\Shell", "read-only", []],
      ["gemini", "gemini-4-carbon", "medium", "auto", "active", "workspace-write", ["ui/map.ts"]],
    ],
  );
  assert.equal(body.workers[1].context_window, "500k");
  assert.equal(body.workers[0].brief, "Do the UI");
  assert.equal(body.workers[0].title, "UI");
});

test("Run with review off says so", () => {
  assert.equal(d.runPayload({ ...proposal(), auto_review: false }).auto_review, false);
});

test("a worker missing fields gets the bridge's defaults, never undefined", () => {
  const w = d.worker({ brief: "x" });
  assert.deepEqual(w, { title: "Worker", brief: "x", provider: "claude", model: "", effort: "high", account: "auto", cwd: "active", sandbox: "workspace-write", context_window: "", files: [], item: "", worktree: "" });
  assert.equal(d.worker({ provider: "codex" }).sandbox, "read-only");
});

test("Save replaces one worker; Remove drops it; the review toggle sends only the flag", () => {
  const p = proposal();
  const edited = { ...d.worker(p.workers[0]), model: "haiku", effort: "low" };
  const saved = d.updatePayload(p, 0, edited);
  assert.deepEqual([saved.workers[0].model, saved.workers[0].effort, saved.workers.length], ["haiku", "low", 3]);
  assert.deepEqual(d.updatePayload(p, 1, null).workers.map((w) => w.title), ["UI", "Map"]);
  assert.deepEqual(d.reviewPayload(p), { id: 7, auto_review: false });
});

test("switching a worker's provider takes that provider's defaults where the old ones don't fit", () => {
  const w = d.worker(proposal().workers[0]);
  const codex = d.withProvider(FALLBACK, w, "codex");
  assert.deepEqual([codex.model, codex.sandbox, codex.account, codex.effort], ["gpt-6.3-astra", "workspace-write", "auto", "xhigh"]);
  const gem = d.withProvider(FALLBACK, { ...w, sandbox: "nope" }, "gemini");
  assert.deepEqual([gem.model, gem.sandbox, gem.effort], ["gemini-4-neon", "read-only", "xhigh"]);
  const carbon = d.withModel(FALLBACK, gem, "gemini-4-carbon");
  assert.equal(carbon.effort, "high", "carbon has no xhigh");
});

test("live jobs: each worker's job by index, its Ember thread and its label", () => {
  const p = { ...proposal(), status: "running", job_ids: [31, 32, 33], jobs: [
    { id: 32, state: "failed", unified_thread_id: "codex:abc", error: "codex not found" },
    { id: 31, state: "running", unified_thread_id: "claude:188" },
    { id: 33, state: "queued", thread_id: 190 },
  ] };
  const jobs = d.jobsByWorker(p);
  assert.deepEqual(jobs.map((j) => j?.id), [31, 32, 33]);
  assert.equal(d.emberThread(jobs[0]), 188);
  assert.equal(d.emberThread(jobs[1]), null);
  assert.equal(d.emberThread(jobs[2]), 190);
  assert.equal(d.jobLabel(jobs[0]!), "job #31 · running · thread #188");
  assert.equal(d.jobLabel(jobs[1]!), "job #32 · failed · codex:abc");
  assert.ok(d.TERMINAL.has("failed") && !d.TERMINAL.has("running"));
});

test("a Decision option posts its index; out of range is refused", () => {
  const c = { id: 4, status: "pending", options: [{ label: "A", prompt: "Go A" }, { label: "B" }] };
  assert.deepEqual(d.selectPayload(c, 1), { id: 4, index: 1 });
  assert.throws(() => d.selectPayload(c, 2));
});

test("the meta line shows the account for Claude and the sandbox for the others", () => {
  const [a, b] = proposal().workers;
  assert.equal(d.workerMeta(a), "CLAUDE · opus · xhigh · sub");
  assert.equal(d.workerMeta(b), "CODEX · gpt-6.1-terra · ultra · 500k · read-only");
});
