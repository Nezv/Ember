// The Dispatch Card and Decision card, as the bridge sends them inside an Orchestrator message
// (`proposal`, `choices`, `receipt_job`; Android `Orchestration.kt::buildDispatchCard` /
// `buildChoiceCard`), and the bodies the card's buttons post. Pure: tested by test/dispatch.test.ts.
import type { Catalog } from "./catalog";

// Type-only import above (Node strips it; the window's build has no .ts-extension imports).
const findProvider = (cat: Catalog, id: string) => cat.providers.find((p) => p.id === id);
const findModel = (cat: Catalog, p: string, m: string) => findProvider(cat, p)?.models.find((x) => x.id === m);

export interface Worker {
  title: string;
  brief: string;
  provider: string;
  model: string;
  effort: string;
  account: string;
  cwd: string;
  sandbox: string;
  context_window: string;
  files: string[];
  item: string;
  worktree: string;
}
export interface LiveJob {
  id: number;
  state: string;
  title?: string;
  provider?: string;
  model?: string;
  thread_id?: number | null;
  unified_thread_id?: string;
  has_report?: boolean;
  error?: string;
}
export interface Proposal {
  id: number;
  status: string;
  auto_review: boolean;
  project?: string;
  workers: Partial<Worker>[];
  job_ids: number[];
  jobs?: LiveJob[];
}
export interface ChoiceOption {
  label: string;
  description?: string;
  prompt?: string;
}
export interface Choices {
  id: number;
  status: string;
  question?: string;
  selected_index?: number;
  options: ChoiceOption[];
}

/** The bridge's `jobs.TERMINAL_STATES` (Android `terminalStates`): no Stop once a job is here. */
export const TERMINAL = new Set(["passed", "changes requested", "unverified", "needs follow-up", "interrupted", "failed", "cancelled"]);

/** A worker with every field the bridge's `_normalize_worker` reads, nothing dropped. */
export function worker(w: Partial<Worker>): Worker {
  return {
    title: String(w.title ?? "Worker"),
    brief: String(w.brief ?? ""),
    provider: String(w.provider || "claude"),
    model: String(w.model ?? ""),
    effort: String(w.effort || "high"),
    account: String(w.account || "auto"),
    cwd: String(w.cwd || "active"),
    sandbox: String(w.sandbox || (w.provider && w.provider !== "claude" ? "read-only" : "workspace-write")),
    context_window: String(w.context_window ?? ""),
    files: Array.isArray(w.files) ? w.files.map(String).map((f) => f.trim()).filter(Boolean) : [],
    item: String(w.item ?? ""),
    worktree: String(w.worktree ?? ""),
  };
}

/** Run: `/proposal/approve` with the card's workers as the override (`approve_proposal`'s
 * `workers_override`), so each worker launches with exactly the provider, model, effort, account,
 * cwd, sandbox and files the card shows. */
export function runPayload(p: Proposal): { id: number; workers: Worker[]; auto_review: boolean } {
  return { id: p.id, workers: p.workers.map(worker), auto_review: !!p.auto_review };
}

/** Save an edited worker, or remove one: `/proposal/update`. */
export function updatePayload(p: Proposal, index: number, next: Worker | null): { id: number; workers: Worker[]; auto_review: boolean } {
  const workers = p.workers.map(worker);
  if (next) workers[index] = worker(next);
  else workers.splice(index, 1);
  return { id: p.id, workers, auto_review: !!p.auto_review };
}

/** The review toggle: `/proposal/update` with `auto_review` only (Android sends no workers). */
export function reviewPayload(p: Proposal): { id: number; auto_review: boolean } {
  return { id: p.id, auto_review: !p.auto_review };
}

/** A worker switched to another provider takes that provider's defaults where its old values don't
 * fit (Android's New Thread dialog: claude sonnet/workspace-write, codex gpt-6.3-astra/read-only,
 * gemini gemini-4-neon/read-only). */
export function withProvider(cat: Catalog, w: Worker, providerId: string): Worker {
  const p = findProvider(cat, providerId);
  const next = { ...w, provider: providerId };
  if (!p) return next;
  if (!p.models.some((m) => m.id === next.model)) next.model = p.models[0]?.id ?? "";
  if (!p.sandboxes.includes(next.sandbox)) next.sandbox = p.sandboxes.includes("read-only") ? "read-only" : (p.sandboxes[0] ?? "read-only");
  if (!p.accounts.length) next.account = "auto";
  return withModel(cat, next, next.model);
}

/** A worker switched to another model keeps its effort if the model has it, else takes high (or the
 * model's nearest). */
export function withModel(cat: Catalog, w: Worker, modelId: string): Worker {
  const next = { ...w, model: modelId };
  const efforts = findModel(cat, next.provider, modelId)?.efforts ?? [];
  if (efforts.length && !efforts.includes(next.effort)) next.effort = efforts.includes("high") ? "high" : efforts[efforts.length - 1];
  return next;
}

/** One line under a worker's title (Android: provider · model · effort · context · account for
 * Claude, sandbox for the others). */
export function workerMeta(w: Partial<Worker>): string {
  const x = worker(w);
  const prov = x.provider.toUpperCase();
  return [prov, x.model, x.effort, x.context_window, prov === "CLAUDE" ? x.account : x.sandbox].filter(Boolean).join(" · ");
}

/** The live job for each worker, by index (the proposal's `job_ids` order). */
export function jobsByWorker(p: Proposal): (LiveJob | undefined)[] {
  const byId = new Map((p.jobs ?? []).map((j) => [j.id, j]));
  return p.workers.map((_, i) => byId.get(p.job_ids?.[i]));
}

/** The Ember thread a job runs in: `claude:188` → 188 (the thread's number in Ember's list). */
export function emberThread(job: LiveJob | undefined): number | null {
  const uid = job?.unified_thread_id || (job?.thread_id ? `claude:${job.thread_id}` : "");
  const m = /^claude:(\d+)$/.exec(uid);
  return m ? Number(m[1]) : null;
}

/** "job #31 · running", plus the thread it runs in when it has one. */
export function jobLabel(job: LiveJob): string {
  const t = emberThread(job);
  const other = !t && job.unified_thread_id ? ` · ${job.unified_thread_id}` : "";
  return `job #${job.id} · ${job.state}${t ? ` · thread #${t}` : other}`;
}

/** A Decision option tapped: `/choice/select` (the bridge sends the option's prompt as the next
 * user message itself). */
export function selectPayload(c: Choices, index: number): { id: number; index: number } {
  if (!(index >= 0 && index < c.options.length)) throw new Error("Invalid option");
  return { id: c.id, index };
}
