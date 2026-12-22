<script lang="ts">
  // The Orchestrator's Dispatch Card (Android `buildDispatchCard` / `editProposalWorker`): its
  // workers, each editable from the catalog while pending; Review on/off, Cancel, Run. Once run,
  // each worker shows its job, the Ember thread it runs in, and Stop.
  import type { Catalog } from "./catalog";
  import { EFFORT_LABEL } from "./catalog";
  import * as d from "./dispatch";

  let { proposal, catalog, disabled = false, act, open }: {
    proposal: d.Proposal;
    catalog: Catalog;
    disabled?: boolean;
    act: (path: string, body: Record<string, unknown>) => Promise<unknown>;
    open: (thread: number) => void;
  } = $props();

  const pending = $derived(proposal.status === "pending");
  const jobs = $derived(d.jobsByWorker(proposal));
  const n = $derived(proposal.workers.length);
  let editing = $state<number | null>(null);
  let draft = $state<d.Worker>(d.worker({}));
  let files = $state("");
  let briefs = $state<Record<number, boolean>>({});

  const prov = $derived(catalog.providers.find((p) => p.id === draft.provider));
  const efforts = $derived(prov?.models.find((m) => m.id === draft.model)?.efforts ?? Object.keys(EFFORT_LABEL));
  const workspaces = $derived(catalog.workspaces);

  function edit(i: number) {
    draft = d.worker(proposal.workers[i]);
    files = draft.files.join("\n");
    editing = i;
  }
  async function save() {
    if (editing === null) return;
    const w = { ...draft, files: files.split(/[\n,]/).map((f) => f.trim()).filter(Boolean) };
    await act("/proposal/update", d.updatePayload(proposal, editing, w));
    editing = null;
  }
  async function remove(i: number) {
    await act("/proposal/update", d.updatePayload(proposal, i, null));
    editing = null;
  }
  const base = (p: string) => p.replace(/\\/g, "/").replace(/\/$/, "").split("/").pop() ?? p;
</script>

<div class="card" class:live={pending} data-proposal={proposal.id}>
  <div class="head">
    <b>DISPATCH · {n} WORKER{n === 1 ? "" : "S"}</b>
    <span class="status">{proposal.status.toUpperCase()}</span>
  </div>
  {#each proposal.workers as raw, i}
    {@const w = d.worker(raw)}
    {@const job = jobs[i]}
    {@const thread = d.emberThread(job)}
    <div class="worker">
      {#if editing === i}
        <div class="edit">
          <label>Title <input bind:value={draft.title} /></label>
          <div class="grid">
            <label>Provider
              <select aria-label="Provider" value={draft.provider} onchange={(e) => (draft = d.withProvider(catalog, draft, e.currentTarget.value))}>
                {#each catalog.providers as p}<option value={p.id}>{p.label}</option>{/each}
              </select>
            </label>
            <label>Model
              <select aria-label="Worker model" value={draft.model} disabled={!prov?.models.length} onchange={(e) => (draft = d.withModel(catalog, draft, e.currentTarget.value))}>
                {#if !prov?.models.length}<option value="">—</option>{/if}
                {#each prov?.models ?? [] as m}<option value={m.id}>{m.label}</option>{/each}
                {#if draft.model && !prov?.models.some((m) => m.id === draft.model)}<option value={draft.model}>{draft.model}</option>{/if}
              </select>
            </label>
            <label>Effort
              <select aria-label="Worker effort" bind:value={draft.effort}>
                {#each efforts as e}<option value={e}>{EFFORT_LABEL[e] ?? e}</option>{/each}
                {#if !efforts.includes(draft.effort)}<option value={draft.effort}>{draft.effort}</option>{/if}
              </select>
            </label>
            <label>Account
              <select aria-label="Account" bind:value={draft.account} disabled={!prov?.accounts.length}>
                {#each prov?.accounts.length ? prov.accounts : ["auto"] as a}<option value={a}>{a}</option>{/each}
              </select>
            </label>
            <label>Sandbox
              <select aria-label="Sandbox" bind:value={draft.sandbox}>
                {#each prov?.sandboxes ?? ["read-only", "workspace-write"] as s}<option value={s}>{s}</option>{/each}
                {#if !(prov?.sandboxes ?? []).includes(draft.sandbox)}<option value={draft.sandbox}>{draft.sandbox}</option>{/if}
              </select>
            </label>
            <label>Context
              <select aria-label="Context window" value={draft.context_window || "default"} onchange={(e) => (draft.context_window = e.currentTarget.value === "default" ? "" : e.currentTarget.value)}>
                {#each prov?.contexts ?? ["default"] as c}<option value={c}>{c}</option>{/each}
                {#if draft.context_window && !(prov?.contexts ?? []).includes(draft.context_window)}<option value={draft.context_window}>{draft.context_window}</option>{/if}
              </select>
            </label>
          </div>
          <label>Folder
            <select aria-label="Folder" bind:value={draft.cwd}>
              <option value="active">Active project</option>
              {#each workspaces as ws}<option value={ws.path}>{ws.name}</option>{/each}
              {#if draft.cwd !== "active" && !workspaces.some((ws) => ws.path === draft.cwd)}<option value={draft.cwd}>{base(draft.cwd)}</option>{/if}
            </select>
          </label>
          <label>Files (one per line) <textarea rows="2" bind:value={files}></textarea></label>
          <label>Brief <textarea rows="5" bind:value={draft.brief}></textarea></label>
          <div class="row">
            {#if n > 1}<button {disabled} onclick={() => remove(i)}>Remove</button>{/if}
            <span class="space"></span>
            <button {disabled} onclick={() => (editing = null)}>Close</button>
            <button class="go" {disabled} onclick={save}>Save</button>
          </div>
        </div>
      {:else}
        <div class="row">
          <b class="title">{w.title}</b>
          {#if pending}<button class="pill" {disabled} onclick={() => edit(i)}>Edit</button>
          {:else if job}<span class="chip" class:passed={job.state === "passed"}>{d.jobLabel(job)}</span>{/if}
        </div>
        <div class="meta">{d.workerMeta(w)}</div>
        <div class="meta">{w.cwd === "active" ? "active project" : base(w.cwd)}{w.files.length ? ` · ${w.files.length} file${w.files.length === 1 ? "" : "s"}: ${w.files.join(", ")}` : ""}</div>
        <button class="link" onclick={() => (briefs[i] = !briefs[i])}>{briefs[i] ? "Hide brief ↑" : "Show brief ↓"}</button>
        {#if briefs[i]}<div class="brief">{w.brief}</div>{/if}
        {#if job?.error && (job.state === "failed" || job.state === "interrupted")}<div class="error" role="alert">{job.error}</div>{/if}
        {#if job}
          <div class="row">
            {#if thread !== null}<button class="pill" onclick={() => open(thread)}>Thread #{thread} ↗</button>{/if}
            <span class="space"></span>
            {#if !d.TERMINAL.has(job.state)}<button class="pill strong" {disabled} onclick={() => act("/job/cancel", { id: job.id })}>Stop</button>{/if}
          </div>
        {/if}
      {/if}
    </div>
  {/each}
  {#if pending}
    <div class="row foot">
      <button class="pill" class:on={proposal.auto_review} {disabled} onclick={() => act("/proposal/update", d.reviewPayload(proposal))}>Review: {proposal.auto_review ? "ON" : "OFF"}</button>
      <span class="space"></span>
      <button {disabled} onclick={() => act("/proposal/cancel", { id: proposal.id })}>Cancel</button>
      <button class="go" {disabled} onclick={() => act("/proposal/approve", d.runPayload(proposal))}>Run {n}</button>
    </div>
  {:else if !proposal.jobs?.length && proposal.job_ids?.length}
    <div class="row">{#each proposal.job_ids as j}<span class="chip">job #{j}</span>{/each}</div>
  {/if}
</div>

<style>
  .card{border:1px solid var(--line);border-radius:16px;padding:12px 14px;margin:8px 0 4px;background:var(--panel);font:13px/1.45 system-ui}
  .card.live{border-color:var(--ink)}
  .head,.row{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
  .head b{font-size:11px;letter-spacing:.08em}
  .status,.meta{color:var(--muted);font-size:11.5px}
  .status{margin-left:auto;font-weight:600}
  .worker{background:var(--sunken);border-radius:12px;padding:9px 11px;margin-top:8px}
  .title{font-size:13.5px}
  .space{flex:1}
  .brief{white-space:pre-wrap;margin:4px 0;color:var(--ink)}
  .error{color:var(--ink);border-left:2px solid var(--ink);padding-left:8px;margin:4px 0;white-space:pre-wrap}
  .foot{margin-top:10px}
  button,select,input,textarea{font:500 12.5px system-ui;color:var(--ink)}
  button{padding:5px 10px;border-radius:14px;border:1px solid var(--line);background:var(--paper);cursor:pointer}
  button:disabled{opacity:.45;cursor:default}
  .pill{font-size:11.5px;padding:3px 10px}
  .pill.strong,.pill.on{border-color:var(--ink)}
  .link{border:0;background:none;padding:2px 0;color:var(--muted);font-size:11.5px}
  .chip{font-size:11px;font-weight:600;color:var(--muted);background:var(--paper);border-radius:8px;padding:2px 8px;margin-left:auto}
  .chip.passed{color:var(--ink)}
  .go{background:var(--ink);color:var(--paper);border-color:var(--ink)}
  .edit{display:flex;flex-direction:column;gap:7px}
  .grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:7px}
  label{display:flex;flex-direction:column;gap:3px;color:var(--muted);font-size:11.5px}
  select,input,textarea{background:var(--paper);border:1px solid var(--line);border-radius:8px;padding:5px 7px;width:100%;box-sizing:border-box}
  textarea{resize:vertical;font-weight:400}
</style>
