<script lang="ts">
  // What waits to be evaluated, and what the Evaluator said: on its page, and in the pop-up Run opens. A
  // batch is what one Evaluator sees together: one Evaluate for the threads beside it. A thread's ⋮ shows
  // the very text that is sent, splits it off, puts it with another, or takes it off.
  import Icon from "@shell/Icon.svelte";
  import * as evals from "./evals";
  import { api } from "./ipc";
  import Logo from "./Logo.svelte";
  import { nameOf } from "./projects";
  import { app, clock, evaluations, openThread, root, showError } from "./store.svelte";

  let { leave = () => {} }: { /** Before another page shows. */ leave?: () => void } = $props();
  let shown = $derived(evaluations());
  let count = $derived(shown.waiting.reduce((n, w) => n + w.batch.threads.length, 0));
  let busy = $state(false);
  let peek = $state<Record<number, string>>({});
  let menu = $state<{ x: number; y: number; b: evals.Batch; id: number } | null>(null);
  const thread = (id: number) => app.threads.find((t) => t.id === id);
  const name = (id: number) => { const t = thread(id); return t ? nameOf(t) : `Thread ${id}`; };
  /** The first words of a report or a verdict, without its marks. */
  const words = (s?: string | null) => (s ?? "").replace(/^[#>\s*-]+/gm, "").replace(/[*`|]/g, "").trim();

  async function act(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    // Asked for before the menu goes: what it is about goes with it.
    const done = f();
    menu = null;
    await done.catch(showError);
    busy = false;
  }
  function see(b: evals.Batch) {
    menu = null;
    if (peek[b.id]) delete peek[b.id];
    else void api.evalText(b.threads).then((t) => (peek[b.id] = t)).catch(showError);
  }
  function visit(id: number) {
    leave();
    openThread(id);
  }
  function more(e: MouseEvent, b: evals.Batch, id: number) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = menu?.id === id ? null : { x: Math.max(6, r.right - 240), y: Math.min(r.bottom + 4, innerHeight - 230), b, id };
  }
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(e) => e.key === "Escape" && (menu = null)} />

<div class="evaluations">
  {#if count}
    <div class="bar"><b>{count} waiting</b><button class="pill solid all" disabled={busy || !shown.ready} onclick={() => act(() => api.evaluateAll(root()))}>Evaluate all</button></div>
    <div class="card list">
      {#each shown.waiting as { batch: b, ready } (b.id)}
        <section class="batch" data-batch={b.id}>
          <div class="items">
            {#each b.threads as id (id)}
              {@const t = thread(id)}
              {@const over = evals.ended(t)}
              <div class="item" data-thread={id} data-ended={over}>
                <Logo provider={t?.provider ?? ""} account={t?.account} size={17} />
                <button class="open" title="Open the thread" onclick={() => visit(id)}><b>{name(id)}</b><small>{over ? words(t?.report?.summary).split("\n")[0] || "Finished" : t?.doing || "Working"}</small></button>
                <button class="tool more" title="More" onclick={(e) => more(e, b, id)}><Icon name="dots" size={16} /></button>
              </div>
            {/each}
          </div>
          <button class="pill go" disabled={busy || !ready} onclick={() => act(() => api.evaluate(b.id))}>{b.threads.length === 1 ? "Evaluate" : ready && ready < b.threads.length ? `Evaluate ${ready} of ${b.threads.length}` : `Evaluate ${b.threads.length}`}</button>
          {#if peek[b.id]}<pre class="selectable">{peek[b.id]}</pre>{/if}
        </section>
      {/each}
    </div>
  {:else}
    <p class="none">Nothing waits. A worker you run, or Evaluate in a thread's menu, puts it here.</p>
  {/if}
  {#each shown.past.slice(0, 12) as b, i (b.id)}
    {#if i < 2}<div class="section">{i ? "Earlier" : b.status === "sent" ? "Now" : "Last verdict"}</div>{/if}
    <button class="card sent" class:first={!i} data-batch={b.id} data-status={b.status} onclick={() => b.evaluator !== null && visit(b.evaluator)}>
      <span class="top"><b>{b.threads.map(name).join(", ")}</b><small>{b.status === "sent" ? "" : clock(b.at)}</small></span>
      <span class="said">{b.status === "sent" ? "Evaluating…" : words(b.result) || "No answer"}</span>
    </button>
  {/each}
</div>

{#if menu}
  {@const m = menu}
  <div class="menu" style="left:{m.x}px; top:{m.y}px" role="menu" tabindex="-1">
    <button disabled={!evals.ended(thread(m.id))} onclick={() => see(m.b)}>{peek[m.b.id] ? "Hide what is sent" : "Show what is sent"}</button>
    {#if m.b.threads.length > 1}<button onclick={() => act(() => api.evalSplit(m.b.id, m.id))}>Evaluate on its own</button>{/if}
    {#each shown.waiting.filter((w) => w.batch.id !== m.b.id) as w (w.batch.id)}
      <button data-with={w.batch.id} onclick={() => act(() => api.evalAppend(m.b.id, w.batch.id))}><span class="cut">Together with {name(w.batch.threads[0])}</span></button>
    {/each}
    <hr />
    <button onclick={() => act(() => api.evalDrop(m.b.id, m.id))}>Don't evaluate it</button>
  </div>
{/if}

<style>
  .evaluations {
    font: var(--f14)/1.4 var(--sans);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 2px 2px 12px;
    font-size: var(--f15);
  }
  .all {
    padding: 9px 15px;
    border-radius: 18px;
    font-size: var(--f13);
  }
  .card {
    border-radius: 18px;
  }
  .list {
    padding: 4px 12px 4px 14px;
  }
  .batch {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    column-gap: 6px;
  }
  .batch + .batch {
    border-top: 1px solid var(--line);
  }
  .items {
    min-width: 0;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 0;
  }
  .open {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
  }
  b,
  small {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: var(--f12-5);
    color: var(--muted);
  }
  .more {
    color: var(--muted);
  }
  .go {
    border-color: var(--rule);
    border-radius: 17px;
    padding: 8px 14px;
    font-size: var(--f13);
  }
  .go:hover:not(:disabled) {
    background: var(--panel);
  }
  pre {
    grid-column: 1 / -1;
    margin: 0 0 10px;
    max-height: 34vh;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: var(--f11-5)/1.5 var(--mono);
    background: var(--panel);
    border-radius: 10px;
    padding: 10px;
  }
  .section {
    padding: 22px 4px 9px;
  }
  .sent {
    display: block;
    width: 100%;
    text-align: left;
    padding: 12px 14px;
    margin-bottom: 8px;
    font: inherit;
    cursor: pointer;
  }
  .sent:hover {
    border-color: var(--rule);
  }
  .top {
    display: flex;
    gap: 10px;
    justify-content: space-between;
    align-items: baseline;
  }
  .said {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 1;
    line-clamp: 1;
    overflow: hidden;
    margin-top: 4px;
    font-size: var(--f13);
    color: var(--muted);
  }
  .first .said {
    -webkit-line-clamp: 4;
    line-clamp: 4;
  }
  .none {
    color: var(--muted);
    margin: 0;
    padding: 10px 4px;
  }
  .menu {
    width: 240px;
    font-family: var(--sans);
    z-index: 61;
  }
  .cut {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
