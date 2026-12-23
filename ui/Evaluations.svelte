<script lang="ts">
  // What waits to be evaluated, and what the Evaluator said: on its page, and in its pop-up. A batch
  // is what one Evaluator sees together. What is done can be accepted as it is or evaluated; what still works
  // only waits (D44).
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
  const thread = (id: number) => app.threads.find((t) => t.id === id);
  const name = (id: number) => { const t = thread(id); return t ? nameOf(t) : `Thread ${id}`; };
  /** The first words of a report or a verdict, without its marks. */
  const words = (s?: string | null) => (s ?? "").replace(/^[#>\s*-]+/gm, "").replace(/[*`|]/g, "").trim();

  async function act(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    await f().catch(showError);
    busy = false;
  }
  function see(b: evals.Batch) {
    if (peek[b.id]) delete peek[b.id];
    else void api.evalText(b.threads).then((t) => (peek[b.id] = t)).catch(showError);
  }
  function visit(id: number) {
    leave();
    openThread(id);
  }
</script>

<div class="evaluations">
  {#if count}
    <div class="bar"><b>{count} waiting</b><button class="pill solid all" disabled={busy || !shown.ready} onclick={() => act(() => api.evaluateAll(root()))}>Evaluate all</button></div>
    <div class="card list">
      {#each shown.waiting as { batch: b, ready }, i (b.id)}
        <section class="batch" data-batch={b.id}>
          <div class="items">
            {#each b.threads as id (id)}
              {@const t = thread(id)}
              {@const over = evals.ended(t)}
              <div class="item" data-thread={id} data-ended={over}>
                <Logo provider={t?.provider ?? ""} account={t?.account} size={17} />
                <button class="open" title="Open the thread" onclick={() => visit(id)}><b>{name(id)}</b><small>{over ? words(t?.report?.summary).split("\n")[0] || "Finished" : t?.doing || "Working"}</small></button>
                {#if over && b.threads.length > 1}
                  <button class="pill split" title="Evaluate it on its own" disabled={busy} onclick={() => act(() => api.evalSplit(b.id, id))}>Split</button>
                  <button class="pill accept" title="Good as it is: it is not evaluated" disabled={busy} onclick={() => act(() => api.evalDrop(b.id, id))}>Accept</button>
                {/if}
              </div>
            {/each}
          </div>
          {#if ready}
            <div class="actions">
              {#if i}<button class="pill join" title="One Evaluator for both" disabled={busy} onclick={() => act(() => api.evalAppend(b.id, shown.waiting[i - 1].batch.id))}>Join above</button>{/if}
              {#if b.threads.length === 1}<button class="pill accept" title="Good as it is: it is not evaluated" disabled={busy} onclick={() => act(() => api.evalDrop(b.id, b.threads[0]))}>Accept</button>{/if}
              <button class="pill see" onclick={() => see(b)}>{peek[b.id] ? "Hide text" : "Show text"}</button>
              <button class="pill go" disabled={busy} onclick={() => act(() => api.evaluate(b.id))}>{b.threads.length === 1 ? "Evaluate" : ready < b.threads.length ? `Evaluate ${ready} of ${b.threads.length}` : `Evaluate ${b.threads.length}`}</button>
            </div>
          {/if}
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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    column-gap: 6px;
  }
  .batch + .batch {
    border-top: 1px solid var(--line);
  }
  .items {
    flex: 1 1 260px;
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
  .actions {
    display: flex;
    gap: 6px;
    padding: 6px 0;
  }
  .batch .pill {
    flex: none;
    border-color: var(--rule);
    border-radius: 17px;
    padding: 8px 14px;
    font-size: var(--f13);
  }
  .batch .pill:hover:not(:disabled) {
    background: var(--panel);
  }
  pre {
    flex: 1 0 100%;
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
</style>
