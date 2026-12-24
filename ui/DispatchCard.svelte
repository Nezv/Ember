<script lang="ts">
  // The Orchestrator's card: the workers it proposes, wave by wave, each one's provider, model,
  // effort, account and access editable until Run. Then it follows them: the thread each became,
  // what it does now, how it ended and what the Evaluator said.
  import Controls from "./Controls.svelte";
  import * as cat from "./catalog";
  import type { Setup } from "./catalog";
  import { standing, waves, type Card, type Worker } from "./dispatch";
  import { api } from "./ipc";
  import { isWorking } from "./projects";
  import { accountLabel, app, modelLabel, openThread, showError } from "./store.svelte";

  let { card }: { card: Card } = $props();

  let pending = $derived(card.status === "pending");
  let live = $derived(pending || !!card.held);
  let list = $derived(waves(card));
  let n = $derived(card.workers.length);
  let open = $state<Record<number, boolean>>({});
  let editing = $state<number | null>(null);
  let draft = $state<Worker | null>(null);
  let files = $state("");
  let busy = $state(false);

  async function act(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    try {
      await f();
    } catch (e) {
      showError(e);
    } finally {
      busy = false;
    }
  }

  function edit(at: number) {
    draft = $state.snapshot(card.workers[at]) as Worker;
    files = draft.files.join("\n");
    editing = at;
  }
  function save(at: number, w: Worker | null) {
    const workers = $state.snapshot(card.workers) as Worker[];
    if (w) workers[at] = { ...w, files: files.split(/[\n,]/).map((f) => f.trim()).filter(Boolean) };
    else workers.splice(at, 1);
    void act(async () => {
      await api.editCard(card.id, workers);
      editing = null;
    });
  }
  const setup = (w: Worker): Setup => {
    const usual = cat.setupFor(app.catalog, app.choices, w.provider);
    return { provider: w.provider, model: w.model ?? usual.model, effort: w.effort ?? usual.effort, account: w.account, access: w.access };
  };
  /** "Sonnet 5.6 · High · Sub" */
  function runs(w: Worker): string {
    const s = setup(w);
    const p = cat.provider(app.catalog, w.provider);
    return [modelLabel(s.model), cat.EFFORT_LABEL[s.effort ?? ""], p?.accounts.length ? (w.account ? accountLabel(w.account) : "Auto") : p?.label, w.access === "full" ? "" : cat.ACCESS_LABEL[w.access]].filter(Boolean).join(" · ");
  }
  /** The section of the reports it works on, or its division alone, by its name. */
  const sectionName = (tag: string) => app.reports.divisions.flatMap((d) => (d.tag === tag ? [d.name] : d.sections.filter((s) => `${d.tag} ${s.tag}` === tag).map((s) => s.name)))[0] ?? tag;
  const thread = (w: Worker) => (w.thread === null ? undefined : app.threads.find((t) => t.id === w.thread));
</script>

<div class="card" class:live data-card={card.id} data-status={card.status}>
  <div class="head">
    <b>DISPATCH · {n} WORKER{n === 1 ? "" : "S"}</b>
    <span class="state">{card.status.toUpperCase()}</span>
  </div>
  {#if card.summary}<p class="summary selectable">{card.summary}</p>{/if}
  {#each list as g (g.wave)}
    {#if list.length > 1}<div class="wave">Wave {g.wave}</div>{/if}
    {#each g.workers as { at, w } (at)}
      {@const t = thread(w)}
      {@const stands = standing(w, card.status)}
      {@const how = stands === "working" && t && !isWorking(t) && !t.doing ? "ending" : stands}
      <div class="worker">
        {#if editing === at && draft}
          <input class="field name" aria-label="Title" bind:value={draft.title} />
          <Controls setup={setup(draft)} change={(s) => (draft = { ...draft!, provider: s.provider, model: s.model, effort: s.effort, account: s.account, access: s.access })} />
          <label>Task <textarea class="field" rows="7" bind:value={draft.brief}></textarea></label>
          <label>Its files, one per line <textarea class="field" rows="2" bind:value={files}></textarea></label>
          <label class="inline">Wave <input class="field num" type="number" min="1" max="20" bind:value={draft.wave} /></label>
          <div class="row">
            <button class="btn" disabled={busy} onclick={() => save(at, null)}>Remove</button>
            <span class="grow"></span>
            <button class="btn" onclick={() => (editing = null)}>Back</button>
            <button class="btn primary" disabled={busy || !draft.brief.trim()} onclick={() => save(at, draft)}>Save</button>
          </div>
        {:else}
          <div class="row">
            {#if t}<span class="dot {t.status}"></span>{/if}
            <button class="title" onclick={() => (open[at] = !open[at])}>{w.title}</button>
            {#if how}<span class="how" class:good={how === "done"}>{how}</span>{/if}
            {#if pending}<button class="btn small" onclick={() => edit(at)}>Edit</button>
            {:else if w.thread !== null}<button class="btn small" onclick={() => openThread(w.thread!)}>#{t?.number ?? w.thread}</button>{/if}
          </div>
          <div class="runs">{runs(w)}{#if w.section}{" · "}{sectionName(w.section)}{/if}{#if w.files.length}{" · "}{w.files.length} file{w.files.length === 1 ? "" : "s"}{/if}</div>
          {#if t?.doing}<div class="doing">{t.doing}{#if t.tasks}{" · "}{t.tasks[0]}/{t.tasks[1]}{/if}</div>{/if}
          {#if w.error}<div class="error">{w.error}</div>{/if}
          {#if open[at]}
            <div class="brief selectable">{w.brief}</div>
            {#if w.files.length}<div class="brief files selectable">{w.files.join("\n")}</div>{/if}
          {/if}
        {/if}
      </div>
    {/each}
  {/each}
  {#if card.held}<p class="held">Wave {list.find((g) => g.workers.some((x) => x.w.thread === null))?.wave} waits: {card.held}.</p>{/if}
  {#if live && editing === null}
    <div class="row foot">
      <span class="grow"></span>
      <button class="btn" disabled={busy} onclick={() => act(() => api.cancelCard(card.id))}>Cancel</button>
      <button class="btn primary run" disabled={busy} onclick={() => act(() => api.runCard(card.id))}>{card.held ? "Start anyway" : `Run ${n}`}</button>
    </div>
  {:else if card.status === "running"}
    <div class="row foot"><button class="btn small" onclick={() => (app.evaluating = true)}>Evaluate…</button><span class="grow"></span><button class="btn small" disabled={busy} onclick={() => act(() => api.cancelCard(card.id))}>Stop all</button></div>
  {/if}
</div>

<style>
  .card {
    border: 1px solid var(--line);
    border-radius: 18px;
    padding: 12px 14px;
    background: var(--surface);
    font-size: var(--f13);
  }
  .card.live {
    border-color: var(--ink);
  }
  .head,
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .state {
    margin-left: auto;
    color: var(--muted);
    font-size: var(--f12);
  }
  .summary {
    margin: 4px 0 0;
    color: var(--ink-2);
  }
  .wave {
    margin: 10px 2px 0;
    color: var(--muted);
    font-size: var(--f11-5);
  }
  .head b {
    font-size: 11px;
    letter-spacing: 0.08em;
  }
  .worker {
    background: var(--panel);
    border-radius: 12px;
    padding: 9px 11px;
    margin-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .title {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    font-weight: 600;
    font-size: var(--f13-5);
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .how {
    color: var(--muted);
    font-size: var(--f11-5);
    white-space: nowrap;
  }
  .how.good {
    color: var(--ink);
    font-weight: 600;
  }
  .runs,
  .doing,
  .held {
    color: var(--muted);
    font-size: var(--f12);
  }
  .doing {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .held {
    margin: 8px 2px 0;
    color: var(--ink);
  }
  .error {
    border-left: 2px solid var(--ink);
    padding-left: 8px;
    font-size: var(--f12);
  }
  .brief {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    margin-top: 6px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
    font-size: var(--f12-5);
    max-height: 40vh;
    overflow-y: auto;
  }
  .files {
    font-family: var(--mono);
    font-size: var(--f11-5);
    color: var(--muted);
  }
  .foot {
    margin-top: 10px;
  }
  .grow {
    flex: 1;
  }
  .small {
    padding: 3px 9px;
    font-size: var(--f12);
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .run {
    min-width: 74px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    color: var(--muted);
    font-size: var(--f11-5);
  }
  label.inline {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .num {
    width: 60px;
  }
  textarea {
    resize: vertical;
    font-size: var(--f12-5);
  }
</style>
