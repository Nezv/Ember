<script lang="ts">
  // The project's reports, newest first: what its threads reported and the Markdown reports in its
  // folders. One opens in place, with its pictures.
  import Icon from "@shell/Icon.svelte";
  import { api, type ReportRow } from "./ipc";
  import Markdown from "./Markdown.svelte";
  import { app, clock, elapsed, openThread, root, showError } from "./store.svelte";

  let list = $state<ReportRow[] | null>(null);
  let open = $state<{ row: ReportRow; title: string; text: string; folder: string } | null>(null);
  let query = $state("");
  const dir = root();
  let shown = $derived((list ?? []).filter((r) => !query.trim() || `${r.title} ${r.about} ${r.file ?? ""}`.toLowerCase().includes(query.trim().toLowerCase())));

  // Again when a thread reports.
  let reports = $derived(app.threads.reduce((n, t) => n + (t.report?.at ?? 0), 0));
  $effect(() => {
    void reports;
    api.reports(dir).then((l) => (list = l)).catch(showError);
  });

  async function show(row: ReportRow) {
    try {
      open = { row, ...(await api.report(dir, row.id)) };
    } catch (e) {
      showError(e);
    }
  }
</script>

<section class="reports">
  <div class="column">
    {#if open}
      <div class="bar">
        <button class="btn" onclick={() => (open = null)}><Icon name="back" size={14} /> Reports</button>
        <span class="grow"></span>
        {#if open.row.thread}<button class="btn" onclick={() => openThread(open!.row.thread!)}>Open #{open.row.number}</button>{/if}
      </div>
      <h1>{open.title}</h1>
      <div class="meta">{open.row.file ?? open.row.status} · {clock(open.row.at)}</div>
      <Markdown text={open.text} folder={open.folder} />
    {:else}
      <input class="field" placeholder="Find a report…" bind:value={query} />
      {#each shown as r (r.id)}
        <button class="row" data-report={r.id} onclick={() => show(r)}>
          <span class="top"><b>{r.title}</b><small>{elapsed(r.at)}</small></span>
          <span class="about">{r.about}</span>
          <small>{r.number ? `#${r.number} · ${r.status}` : r.file}</small>
        </button>
      {:else}
        <p>{list === null ? "…" : query ? "No report like that." : "No reports in this project yet."}</p>
      {/each}
    {/if}
  </div>
</section>

<style>
  .reports {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: var(--paper);
  }
  .column {
    max-width: 760px;
    margin: 0 auto;
    padding: 16px 28px calc(28px + env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .bar {
    display: flex;
  }
  .bar .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .grow {
    flex: 1;
  }
  h1 {
    font-family: var(--display);
    font-size: 24px;
    margin: 10px 0 0;
  }
  .meta,
  small,
  p {
    color: var(--muted);
    font-size: 12px;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    text-align: left;
    border: 1px solid var(--line);
    background: var(--paper);
    border-radius: 12px;
    padding: 10px 14px;
    cursor: pointer;
  }
  .row:hover {
    background: var(--panel);
  }
  .top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
  }
  .about {
    color: var(--ink-2);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  @media (max-width: 760px) {
    .column {
      padding: 12px 14px 24px;
      font-size: 15px;
    }
  }
</style>
