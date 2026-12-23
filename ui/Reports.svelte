<script lang="ts">
  // The project's reports, a card each: whose model wrote it, its name and first words. A page on a phone, the
  // right pane on the desktop. Concise: short previews here, short replies from the Orchestrator.
  import { api, type ReportRow } from "./ipc";
  import Glyph from "./Glyph.svelte";
  import Logo from "./Logo.svelte";
  import { app, elapsed, open, root, setConcise, showError } from "./store.svelte";

  let list = $state<ReportRow[] | null>(null);
  const dir = root();
  let concise = $derived(!!app.choices.concise);
  // Again when a thread reports.
  let reports = $derived(app.threads.reduce((n, t) => n + (t.report?.at ?? 0), 0));
  $effect(() => {
    void reports;
    api.reports(dir).then((l) => (list = l)).catch(showError);
  });
  const by = (r: ReportRow) => app.threads.find((t) => t.id === r.thread);
</script>

<div class="scroll">
  <div class="column">
    {#if list?.length}<div class="bar">
      <span>{list.length} report{list.length === 1 ? "" : "s"}</span>
      <button class="pill" class:solid={concise} aria-pressed={concise} title="Short previews here, and short replies from the Orchestrator" onclick={() => setConcise(!concise)}>Concise</button>
    </div>{/if}
    {#each list ?? [] as r (r.id)}
      {@const t = by(r)}
      <button class="card report" data-report={r.id} onclick={() => open({ kind: "report", id: r.id, title: r.title })}>
        <span class="top">{#if t}<Logo provider={t.provider} account={t.account} size={17} />{:else}<span class="file" title="A file of the project"><Glyph name="reports" size={19} /></span>{/if}<b>{r.title}</b><small>{["blocked", "failed"].includes(r.status) ? `${r.status} · ` : ""}{elapsed(r.at)}</small></span>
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
    gap: 9px;
  }
  .bar {
    justify-content: space-between;
    padding: 0 2px 10px 4px;
    font-size: 13px;
    color: var(--muted);
  }
  .report {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: 18px;
    padding: 13px 14px;
    margin-bottom: 10px;
    font: 14px/1.4 var(--sans);
    cursor: pointer;
  }
  .report:hover {
    border-color: var(--rule);
  }
  .file {
    display: grid;
    color: var(--muted);
    margin: 0 -1px;
  }
  b {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: 12.5px;
    color: var(--muted);
    white-space: nowrap;
  }
  .about {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    overflow: hidden;
    margin-top: 6px;
    font-size: 13.5px;
    line-height: 1.45;
    color: var(--muted);
  }
  p {
    color: var(--muted);
    padding: 14px 4px;
  }
</style>
