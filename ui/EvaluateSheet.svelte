<script lang="ts">
  // The Evaluate pop-up: what was run waits here in batches until the person sends it to a better model. A
  // batch is what one Evaluator sees together; batches are split, appended, sent one by one or all.
  import Icon from "@shell/Icon.svelte";
  import * as evals from "./evals";
  import { api } from "./ipc";
  import StatusLine from "./StatusLine.svelte";
  import { app, chooseSeat, clock, evaluations, goTab, openThread, root, seatSetup, showError } from "./store.svelte";

  let { close }: { close: () => void } = $props();
  let shown = $derived(evaluations());
  let busy = $state(false);
  let peek = $state<Record<number, string>>({});
  const thread = (id: number) => app.threads.find((t) => t.id === id);

  async function act(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    await f().catch(showError);
    busy = false;
  }
  const see = (b: evals.Batch) => (peek[b.id] ? delete peek[b.id] : void api.evalText(b.threads).then((t) => (peek[b.id] = t)).catch(showError));
  function visit(id: number) {
    close();
    openThread(id);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />
<div class="over" role="presentation" onclick={close}>
  <div class="sheet" role="dialog" aria-label="Evaluate" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header>
      <b>EVALUATE · {shown.waiting.length} WAITING</b>
      <button class="tool" title="Close" onclick={close}><Icon name="close" size={16} /></button>
    </header>
    <StatusLine setup={seatSetup("evaluator")} change={(s) => chooseSeat("evaluator", s)} state="Evaluator" />
    <div class="list">
      {#each shown.waiting as { batch: b, ready }, i (b.id)}
        <section class="batch" data-batch={b.id}>
          {#if shown.waiting.length > 1 || b.threads.length > 1}<div class="name">Batch {i + 1}</div>{/if}
          {#each b.threads as id (id)}
            {@const t = thread(id)}
            <div class="item" data-thread={id}>
              <button class="title" onclick={() => visit(id)}>{t?.title ?? `Thread ${id}`}<small>#{t?.number ?? id} · {evals.ended(t) ? "ended" : (t?.doing ?? "working")}</small></button>
              {#if b.threads.length > 1}<button class="pill split" disabled={busy} onclick={() => act(() => api.evalSplit(b.id, id))}>Split</button>{/if}
              <button class="tool drop" title="Don't evaluate it" disabled={busy} onclick={() => act(() => api.evalDrop(b.id, id))}><Icon name="close" size={13} /></button>
            </div>
          {/each}
          {#if peek[b.id]}<pre class="selectable">{peek[b.id]}</pre>{/if}
          <div class="row">
            {#if shown.waiting.length > 1}
              <select class="pill" aria-label="Append to" value="" disabled={busy} onchange={(e) => { const to = Number(e.currentTarget.value); e.currentTarget.value = ""; void act(() => api.evalAppend(b.id, to)); }}>
                <option value="" disabled>Append to…</option>
                {#each shown.waiting as o, k (o.batch.id)}{#if o.batch.id !== b.id}<option value={o.batch.id}>Batch {k + 1}</option>{/if}{/each}
              </select>
            {/if}
            <button class="link" disabled={!ready} onclick={() => see(b)}>{peek[b.id] ? "Hide text ↑" : "Show text ↓"}</button>
            <span class="grow"></span>
            <button class="pill solid go" disabled={busy || !ready} onclick={() => act(() => api.evaluate(b.id))}>{ready && ready < b.threads.length ? `Evaluate ${ready} of ${b.threads.length}` : "Evaluate"}</button>
          </div>
        </section>
      {:else}<p>Nothing waits. Run on a Dispatch Card puts its workers here.</p>{/each}
      {#if shown.past.length}
        <div class="name past">Sent</div>
        {#each shown.past.slice(0, 12) as b (b.id)}
          <button class="sent" data-batch={b.id} onclick={() => b.evaluator !== null && visit(b.evaluator)}>
            <span>{b.threads.map((id) => `#${thread(id)?.number ?? id}`).join(", ")}<small>{b.result?.split("\n").find((l) => l.trim()) ?? ""}</small></span>
            <small>{b.status === "sent" ? "evaluating…" : clock(b.at)}</small><i>›</i>
          </button>
        {/each}
      {/if}
    </div>
    <footer>
      <button class="pill" onclick={() => (close(), goTab("evaluator"))}>Open Evaluator</button>
      <span class="grow"></span>
      <button class="pill solid all" disabled={busy || !shown.ready} onclick={() => act(() => api.evaluateAll(root()))}>Evaluate all{shown.ready > 1 ? ` (${shown.ready})` : ""}</button>
    </footer>
  </div>
</div>

<style>
  .over {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.4);
    display: grid;
    place-items: center;
    font-family: var(--sans);
  }
  .sheet {
    width: min(560px, 94vw);
    max-height: 82vh;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 20px;
    box-shadow: var(--shadow);
  }
  header,
  footer,
  .row,
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  header {
    justify-content: space-between;
    padding: 12px 12px 4px 18px;
    font-size: 11px;
    letter-spacing: 0.08em;
  }
  footer {
    padding: 10px 14px 14px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .batch {
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 16px;
    padding: 10px 12px;
    flex: none;
  }
  .name {
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    padding-bottom: 4px;
  }
  .past {
    padding-top: 8px;
  }
  .item {
    padding: 3px 0;
  }
  .title,
  .sent {
    border: none;
    background: none;
    text-align: left;
    cursor: pointer;
    font: 700 13.5px/1.35 var(--sans);
  }
  .title {
    flex: 1;
    min-width: 0;
    padding: 0;
  }
  small {
    display: block;
    font-weight: 500;
    font-size: 11.5px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row {
    padding-top: 8px;
  }
  .grow {
    flex: 1;
  }
  .pill {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    border-radius: 16px;
    padding: 7px 13px;
    font: 700 12px/1.2 var(--sans);
    cursor: pointer;
  }
  .solid {
    background: var(--ink);
    color: var(--paper);
    border-color: var(--ink);
  }
  .pill:disabled,
  .link:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .link {
    border: none;
    background: none;
    color: var(--muted);
    font: 700 11px var(--sans);
    cursor: pointer;
  }
  .sent {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 4px;
    border-top: 1px solid var(--line);
  }
  .sent span {
    flex: 1;
    min-width: 0;
  }
  i {
    font-style: normal;
    color: var(--muted);
  }
  pre {
    margin: 6px 0 0;
    max-height: 34vh;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: 11.5px/1.5 var(--mono);
    background: var(--panel);
    border-radius: 10px;
    padding: 10px;
  }
  p {
    color: var(--muted);
    font-size: 13px;
    text-align: center;
    padding: 16px;
  }
  @media (max-width: 760px) {
    .over {
      place-items: end center;
    }
    .sheet {
      width: 100%;
      max-height: 88vh;
      border-radius: 22px 22px 0 0;
      border-bottom: none;
    }
    .pill {
      padding: 10px 15px;
    }
  }
</style>
