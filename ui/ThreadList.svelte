<script lang="ts">
  // The project's threads: what needs you and what works first, then from the newest to the oldest, the
  // ended ones with History on. Android's Threads tab, and the desktop's left pane (`dense`).
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import type { ThreadInfo } from "./ipc";
  import * as rules from "./projects";
  import { app, clock, current, elapsed, keep, listed, modelLabel, open, openThread, placeLabel, projectName, root, STATUS_TEXT } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { dense = false }: { dense?: boolean } = $props();
  let shown = $derived(rules.sections(listed(), app.history, app.now));
  let count = $derived(shown.sections.reduce((n, s) => n + s.threads.length, 0));
  let selected = $derived(current()?.id);
  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let pop = $state<{ x: number; y: number } | null>(null);
  let filters = $derived([
    { id: "all", label: "Everything" },
    ...(cat.provider(app.catalog, "claude")?.accounts ?? []).map((a) => ({ id: a.id, label: a.label })),
    ...app.catalog.providers.filter((p) => p.id !== "claude" && p.found).map((p) => ({ id: p.id, label: p.label })),
  ]);

  /** What it does, asks or waits for. */
  function now(t: ThreadInfo): string {
    const wake = app.wakes.find((w) => w.thread === t.id);
    if (t.status === "limited") return wake ? `Usage limit · goes on at ${clock(wake.at)}` : `Usage limit${t.limit?.resetsAt ? ` until ${clock(t.limit.resetsAt)}` : ""}`;
    if (t.doing) return t.doing;
    if (rules.isWorking(t)) return t.background ? `${t.background} in the background` : STATUS_TEXT[t.status];
    if (t.status === "blocked" || t.status === "failed") return t.report?.summary.split("\n")[0] || STATUS_TEXT[t.status];
    return wake ? `Goes on at ${clock(wake.at)}` : "";
  }
  const when = (t: ThreadInfo) => elapsed(rules.isWorking(t) ? t.promptAt || t.statusAt : rules.lastAt(t));
  const meta = (t: ThreadInfo) => [placeLabel(t), modelLabel(t.model), cat.EFFORT_LABEL[t.effort ?? ""], t.archived ? "archived" : STATUS_TEXT[t.status], when(t)].filter(Boolean).join(" · ");

  let press: ReturnType<typeof setTimeout> | undefined;
  /** Held on a phone, right-clicked on the desktop: what can be done to the thread. */
  function hold(e: PointerEvent, t: ThreadInfo) {
    if (e.pointerType !== "touch") return;
    const { clientX: x, clientY: y } = e;
    clearTimeout(press);
    press = setTimeout(() => (navigator.vibrate?.(12), (menu = { x, y, t })), 480);
  }
  const release = () => clearTimeout(press);
</script>

<svelte:window onclick={() => (pop = null)} onkeydown={(e) => e.key === "Escape" && (pop = null)} />

<div class="threads" class:dense>
  <div class="bar">
    <span class="section">{dense ? "Threads" : `Live Threads (${count})`}</span>
    <button class="tool filter" class:on={app.filter !== "all"} title="Show: {filters.find((f) => f.id === app.filter)?.label ?? 'everything'}" onclick={(e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); pop = pop ? null : { x: Math.min(r.left, innerWidth - 210), y: r.bottom + 4 }; }}><Icon name="filter" size={17} /></button>
    <button class="tool history" class:on={app.history} aria-pressed={app.history} title={app.history ? "Hide the ended threads" : "History: show the ended threads"} onclick={() => ((app.history = !app.history), keep("history", app.history))}><Icon name="history" size={17} /></button>
    <button class="pill solid new" title="New Thread" onclick={() => open({ kind: "new" })}>+ New</button>
  </div>
  {#each shown.sections as s (s.name)}
    <div class="group" data-section={s.name}>{s.name}</div>
    {#each s.threads as t (t.id)}
      {@const does = now(t)}
      <button
        class="row"
        class:active={selected === t.id}
        class:ended={rules.isEnded(t)}
        data-id={t.id}
        title="#{t.number} {t.title}"
        onclick={() => !menu && openThread(t.id)}
        onpointerdown={(e) => hold(e, t)}
        onpointerup={release}
        onpointercancel={release}
        onpointermove={(e) => Math.abs(e.movementX) + Math.abs(e.movementY) > 6 && release()}
        oncontextmenu={(e) => (e.preventDefault(), release(), (menu = { x: e.clientX, y: e.clientY, t }))}
      >
        <span class="text">
          <span class="name">{#if rules.isWorking(t) || rules.needsYou(t)}<span class="live" class:asks={rules.needsYou(t)}>●</span>{/if}{t.title}</span>
          {#if does}<span class="does">{does}</span>{/if}
          <span class="meta">{dense ? [placeLabel(t), when(t)].join(" · ") : meta(t)}</span>
        </span>
        {#if t.tasks && rules.isWorking(t)}<span class="count">{t.tasks[0]}/{t.tasks[1]}</span>{/if}
        {#if !dense}<span class="go">›</span>{/if}
      </button>
      {#if !dense}<hr class="line" />{/if}
    {/each}
  {:else}
    <p>No threads open in {projectName(root())}.{#if shown.hidden}{" "}{shown.hidden} ended: History shows {shown.hidden === 1 ? "it" : "them"}.{/if}</p>
  {/each}
</div>

{#if menu}<ThreadMenu thread={menu.t} x={menu.x} y={menu.y} onClose={() => (menu = null)} />{/if}
{#if pop}
  <div class="menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    {#each filters as f (f.id)}
      <button onclick={() => ((app.filter = f.id), keep("filter", f.id), (pop = null))}><span class="check">{#if app.filter === f.id}<Icon name="check" size={14} />{/if}</span>{f.label}</button>
    {/each}
  </div>
{/if}

<style>
  .threads {
    font-family: var(--sans);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 2px 8px;
  }
  .bar .section {
    flex: 1;
    font-size: 13px;
    font-weight: 700;
    color: var(--muted);
  }
  .new {
    border: 1px solid var(--ink);
    background: var(--ink);
    color: var(--paper);
    border-radius: 16px;
    padding: 8px 14px;
    font: 700 13px/1.2 var(--sans);
    cursor: pointer;
  }
  .group {
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    padding: 12px 12px 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border: none;
    background: none;
    text-align: left;
    padding: 12px;
    cursor: pointer;
    font: inherit;
    user-select: none;
    -webkit-touch-callout: none;
  }
  .row:hover,
  .row.active {
    background: var(--panel);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text > span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    font-size: 15px;
    font-weight: 700;
  }
  .live {
    margin-right: 7px;
    animation: pulse 1.4s ease-in-out infinite;
  }
  .live.asks {
    animation: none;
  }
  .does {
    font-size: 12.5px;
  }
  .meta,
  .count {
    font-size: 11.5px;
    color: var(--muted);
  }
  .go {
    font-size: 20px;
    color: var(--muted);
  }
  .ended .name {
    font-weight: 500;
  }
  p {
    color: var(--muted);
    font-size: 14px;
    padding: 10px 4px;
  }
  .dense .row {
    padding: 7px 10px;
    border-radius: 12px;
  }
  .dense .name {
    font-size: 13px;
  }
  .dense .does {
    font-size: 11.5px;
  }
  .dense .meta,
  .dense .count {
    font-size: 11px;
  }
  .dense .new {
    padding: 6px 11px;
    font-size: 12px;
  }
  .dense p {
    font-size: 12.5px;
  }
</style>
