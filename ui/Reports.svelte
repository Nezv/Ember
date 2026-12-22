<script lang="ts">
  // Android's Reports page: a card per report, its first words under it, and the Concise switch.
  import { api, type ReportRow } from "./ipc";
  import { app, elapsed, open, projectName, root, setConcise, showError } from "./store.svelte";

  let list = $state<ReportRow[] | null>(null);
  const dir = root();
  let concise = $derived(!!app.choices.concise);
  // Again when a thread reports.
  let reports = $derived(app.threads.reduce((n, t) => n + (t.report?.at ?? 0), 0));
  $effect(() => {
    void reports;
    api.reports(dir).then((l) => (list = l)).catch(showError);
  });
</script>

<div class="scroll">
  <div class="column">
    <div class="bar">
      <span class="section">{projectName(dir)} · {list?.length ?? "…"} report{list?.length === 1 ? "" : "s"}</span>
      <button class="pill" class:strong={concise} aria-pressed={concise} title="Short replies from the Orchestrator, and short previews here" onclick={() => setConcise(!concise)}>Concise: {concise ? "ON" : "OFF"}</button>
    </div>
    {#each list ?? [] as r (r.id)}
      <button class="card report" data-report={r.id} onclick={() => open({ kind: "report", id: r.id, title: r.title })}>
        <span class="top"><b>{r.title}</b><small>{r.number ? `#${r.number} · ${r.status}` : "file"} · {elapsed(r.at)}</small></span>
        {#if r.about}<span class="about" style:-webkit-line-clamp={concise ? 2 : 4}>{r.about}</span>{/if}
      </button>
    {:else}
      {#if list}<p>No reports yet.</p>{/if}
    {/each}
  </div>
</div>

<style>
  .bar,
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bar {
    padding: 4px 2px 10px;
  }
  .section {
    flex: 1;
  }
  .report {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: 13px;
    padding: 10px 12px;
    margin-bottom: 7px;
    font: 14px/1.4 var(--sans);
    cursor: pointer;
  }
  .report:hover {
    border-color: var(--rule);
  }
  b {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--muted);
    background: var(--panel);
    border-radius: 8px;
    padding: 2px 7px;
    white-space: nowrap;
  }
  .about {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    overflow: hidden;
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--muted);
  }
  p {
    color: var(--muted);
    padding: 14px 4px;
  }
</style>
