<script lang="ts">
  // The project's reports: a card per division, by its name, with how many of its sections are unread, what
  // changed last and whose models wrote it. A page on a phone, the right pane on the desktop; a press opens
  // the division in the page. A project without divisions shows the report files it has.
  import { day, newest, unread, type Division } from "./divisions";
  import Glyph from "./Glyph.svelte";
  import Logo from "./Logo.svelte";
  import { isWorking } from "./projects";
  import { app, elapsed, mine, open, setConcise } from "./store.svelte";

  let concise = $derived(!!app.choices.concise);
  let { divisions, files } = $derived(app.reports);
  /** One of each account that wrote in it. */
  function writers(d: Division) {
    const by = new Map<string, { provider: string; account: string }>();
    for (const s of d.sections) {
      const t = s.by === null ? undefined : app.threads.find((t) => t.number === s.by);
      if (t) by.set(t.provider + t.account, { provider: t.provider, account: t.account });
    }
    return [...by.values()];
  }
  const busy = (d: Division) => mine().filter((t) => t.section?.startsWith(d.tag) && isWorking(t)).length;
</script>

<div class="scroll">
  <div class="column">
    <div class="bar">
      <span>{divisions.length ? `${divisions.length} reports` : files.length ? `${files.length} file${files.length === 1 ? "" : "s"}` : ""}</span>
      <button class="pill" class:solid={concise} aria-pressed={concise} title="Short replies from the Orchestrator" onclick={() => setConcise(!concise)}>Concise</button>
    </div>
    {#each divisions as d (d.tag)}
      {@const n = unread(d)}
      {@const last = newest(d)}
      {@const w = busy(d)}
      <button class="card report" class:unread={n} data-division={d.tag} onclick={() => open({ kind: "division", id: d.tag })}>
        <span class="top"><b>{d.name}</b>{#if n}<i title="{n} unread">{n}</i>{/if}</span>
        {#if last}<span class="about">{last.name}: {last.about}</span>{:else}<span class="about">Nothing written yet</span>{/if}
        <span class="foot">{#each writers(d) as p (p.provider + p.account)}<Logo provider={p.provider} account={p.account} size={14} />{/each}<small>{[d.tag, last && day(last.date, app.now), w && `${w} working on it`].filter(Boolean).join(" · ")}</small></span>
      </button>
    {/each}
    {#each files as r (r.id)}
      <button class="card report" data-report={r.id} onclick={() => open({ kind: "report", id: r.id, title: r.title })}>
        <span class="top"><span class="file"><Glyph name="reports" size={19} /></span><b>{r.title}</b><small>{elapsed(r.at)}</small></span>
        {#if r.about}<span class="about">{r.about}</span>{/if}
      </button>
    {/each}
    {#if !divisions.length && !files.length}<p>No reports yet. They are files in the project: <code>reports/D01_….md</code>, one per division.</p>{/if}
  </div>
</div>

<style>
  .bar,
  .top,
  .foot {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .bar {
    justify-content: space-between;
    padding: 0 2px 10px 4px;
    font-size: var(--f13);
    color: var(--muted);
  }
  .report {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: 18px;
    padding: 13px 14px;
    margin-bottom: 10px;
    font: var(--f14)/1.4 var(--sans);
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
    font-size: var(--f14-5);
    font-weight: 600;
  }
  .unread b {
    font-weight: 700;
  }
  i {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--ink);
    color: var(--paper);
    font: 700 var(--f11-5)/20px var(--sans);
    text-align: center;
  }
  small {
    font-size: var(--f12-5);
    color: var(--muted);
    white-space: nowrap;
  }
  .about {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    margin-top: 5px;
    font-size: var(--f13-5);
    line-height: 1.45;
    color: var(--muted);
  }
  .foot {
    gap: 6px;
    margin-top: 9px;
  }
  p {
    color: var(--muted);
    padding: 14px 4px;
  }
  code {
    font: var(--f12-5) var(--mono);
  }
</style>
