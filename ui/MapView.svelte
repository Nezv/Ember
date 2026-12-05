<script lang="ts" module>
  import type { MapData } from "./map";
  /** The last map of each project, so opening it again draws at once (the core keeps the plan
   * until its file changes; this keeps the trip to the core off the first frame). */
  const kept = new Map<string, MapData>();
</script>

<script lang="ts">
  // The project map, where the chat is: the project in the middle and its areas around it, from
  // PROGRESS.md (ui/map.ts lays it out). Click an area: its items and their threads; click a
  // thread: its final report in the left pane. Esc goes back to the whole map. A plain folder (no
  // project, no plan) has no map: its page offers a new thread, as does a project with no plan.
  import Icon from "@shell/Icon.svelte";
  import { onMount } from "svelte";
  import { api } from "./ipc";
  import { areaView, clip, overview, wrap, PALETTE, threadLine, UNSORTED, type AreaBox, type Edge } from "./map";
  import { app, ember, newThread, root, shell } from "./store.svelte";

  const born = performance.now();
  let dir = $derived(root());
  let key = $derived(dir.toLowerCase());
  let data = $state<MapData | null>(kept.get(root().toLowerCase()) ?? null);
  let failed = $state<string | null>(null);
  let open = $state<string | null>(null);
  let el = $state<HTMLDivElement>();
  let cw = $state(800);
  let ch = $state(600);

  async function load() {
    const asked = dir;
    try {
      const d = await api.planMap(asked);
      failed = null;
      if (asked !== dir) return;
      kept.set(asked.toLowerCase(), d);
      if (!data || d.stamp !== data.stamp || d.root !== data.root || d.error !== data.error || d.plain !== data.plain) data = d;
    } catch (e) {
      failed = String(e);
    }
  }

  // A new project: its own map, closed; the plan is looked at again every few seconds (the core
  // answers from its cache until the file changes).
  $effect(() => {
    key;
    data = kept.get(key) ?? null;
    open = null;
    load();
    const t = setInterval(load, 4000);
    return () => clearInterval(t);
  });

  let ov = $derived(data ? overview(data, app.threads, dir) : null);
  let av = $derived(data && open ? areaView(data, app.threads, dir, open) : null);
  let shown = $derived(av ?? ov);
  let scale = $derived(shown ? Math.max(0.7, Math.min(1.35, (cw - 32) / shown.w, (ch - 24) / shown.h)) : 1);

  onMount(() => {
    // The time to draw: from the page asking for the map to the frame after it is in the page
    // (kept on the element as data-ms, for the probe).
    const done = () => requestAnimationFrame(() => setTimeout(() => {
      const ms = Math.round((performance.now() - born) * 10) / 10;
      el?.setAttribute("data-ms", String(ms));
    }));
    if (ov) done();
    else {
      const t = setInterval(() => ov && (clearInterval(t), done()), 5);
    }
  });

  function key_(e: KeyboardEvent) {
    // Only while the map is on screen (a hidden module stays mounted).
    if (e.key === "Escape" && open && el?.offsetParent) {
      open = null;
      e.preventDefault();
    }
  }

  function path(e: Edge): string {
    return e.points.map((p, i) => `${i ? "L" : "M"}${p[0]} ${p[1]}`).join(" ");
  }

  function showReport(id: number) {
    ember.report = id;
    shell.leftOpen = true;
  }

  const STATUS: Record<string, string> = { x: "done", "~": "started", " ": "open" };
</script>

<svelte:window onkeydown={key_} />

{#snippet bar(a: AreaBox, x: number, y: number, w: number, on: boolean)}
  {@const t = Math.max(1, a.total)}
  <rect {x} {y} width={w} height="4" rx="2" class={on ? "bar-open on" : "bar-open"} />
  <rect {x} {y} width={(w * (a.done + a.started)) / t} height="4" rx="2" class={on ? "bar-started on" : "bar-started"} />
  <rect {x} {y} width={(w * a.done) / t} height="4" rx="2" class={on ? "bar-done on" : "bar-done"} />
{/snippet}

<div class="map" bind:this={el} bind:clientWidth={cw} bind:clientHeight={ch}>
  {#if !data}
    <p class="note">{failed ? `The map can't be read: ${failed}` : "Reading the plan…"}</p>
  {:else if data.plain}
    <div class="problem plain">
      <h2>{data.name}</h2>
      <p>A plain folder. A thread here needs only a short name.</p>
      <button class="btn primary" onclick={() => newThread()}>New thread</button>
    </div>
  {:else if data.error && !ov?.areas.length}
    <div class="problem">
      <h2>{data.name}</h2>
      <p>The plan can't be drawn.</p>
      <pre>{data.error}</pre>
      <p class="file">{data.file}</p>
      <button class="btn" onclick={() => newThread()}>New thread</button>
    </div>
  {:else if av && open}
    {@const a = av.area}
    <div class="crumb">
      <button class="tool" title="The whole map (Esc)" onclick={() => (open = null)}><Icon name="back" size={16} /></button>
      <span class="proj">{data.name}</span><span class="sep">/</span>
      {#if a}
        <span class="sw" style:background={PALETTE[a.color]}></span>
        <span class="area">{a.num} · {a.name}</span>
        <span class="count">{a.done}/{a.total} done</span>
      {:else}
        <span class="area">Unsorted</span>
        <span class="count">{av.items[0].threads.length} threads</span>
      {/if}
    </div>
    <div class="canvas">
      <svg width={av.w * scale} height={av.h * scale} viewBox="{av.x0} {av.y0} {av.w} {av.h}" role="img" aria-label="{a?.name ?? 'Unsorted'}: items and threads">
        <defs>
          <marker id="arrow-i" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" class="head" /></marker>
        </defs>
        {#each av.edges as e (e.from + e.to)}<path d={path(e)} class="edge" marker-end="url(#arrow-i)" />{/each}
        {#each av.items as it (it.key)}
          <g class="item {STATUS[it.status]}">
            <rect x={it.x} y={it.y} width={it.w} height={it.h} rx="6" class="card" />
            <rect x={it.x} y={it.y} width="5" height={it.h} rx="2" fill={a ? PALETTE[a.color] : "var(--rule)"} />
            {#if it.id}
              <text x={it.x + 16} y={it.y + 19} class="id">{it.id}</text>
              {#if it.outside.length}<text x={it.x + 60} y={it.y + 19} class="needs">needs {it.outside.join(", ")}</text>{/if}
              <rect x={it.x + it.w - 22} y={it.y + 9} width="11" height="11" rx="2.5" class="st {STATUS[it.status]}"><title>{STATUS[it.status]}</title></rect>
              <text x={it.x + 16} y={it.y + 39} class="iname">{clip(it.name, 36)}<title>{it.name}</title></text>
            {:else}
              <text x={it.x + 16} y={it.y + 30} class="iname">{it.name}</text>
            {/if}
            {#if it.threads.length}<line x1={it.x + 12} x2={it.x + it.w - 10} y1={it.y + 50} y2={it.y + 50} class="rule" />{/if}
            {#each it.threads as t, k (t.id)}
              {@const y = it.y + 54 + k * 22}
              <g
                class="thread"
                class:sel={ember.report === t.id}
                role="button"
                tabindex="0"
                onclick={() => showReport(t.id)}
                onkeydown={(e) => e.key === "Enter" && showReport(t.id)}
              >
                <rect x={it.x + 8} {y} width={it.w - 14} height="21" rx="4" class="hit" />
                <rect x={it.x + 16} y={y + 5.5} width="10" height="10" rx="2.5" class="ts {t.status}" />
                <text x={it.x + 34} y={y + 15} class="tline">{clip(threadLine(t), it.w > 300 ? 46 : 40)}<title>{threadLine(t)}</title></text>
              </g>
            {/each}
            {#if !it.id && !it.threads.length}<text x={it.x + 16} y={it.y + 70} class="needs">No threads.</text>{/if}
          </g>
        {/each}
      </svg>
    </div>
  {:else if ov}
    <div class="canvas">
      <svg width={ov.w * scale} height={ov.h * scale} viewBox="{ov.x0} {ov.y0} {ov.w} {ov.h}" role="img" aria-label="{data.name}: the project map">
        <defs>
          <marker id="arrow-a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" class="head" /></marker>
        </defs>
        {#each ov.spokes as s (s.to)}<path d={path(s)} class="spoke" />{/each}
        {#each ov.edges as e (e.from + e.to)}<path d={path(e)} class="edge" marker-end="url(#arrow-a)" />{/each}
        {#each ov.edges as e (e.from + e.to)}
          <rect x={e.lx - e.label.length * 3.3 - 6} y={e.ly - 9} width={e.label.length * 6.6 + 12} height="18" class="lbg" />
          <text x={e.lx} y={e.ly + 4} class="label">{e.label}</text>
        {/each}

        <g class="center">
          <rect x={ov.center.x} y={ov.center.y} width={ov.center.w} height={ov.center.h} rx="8" />
          <text x="0" y={ov.center.now ? -12 : 7} class="cname">{clip(ov.center.name, 24)}</text>
          {#each ov.center.now ? wrap(ov.center.now, 40) : [] as l, k}<text x="0" y={14 + k * 15} class="cnow">{l}<title>Now: {ov.center.now}</title></text>{/each}
        </g>

        {#each ov.areas as a (a.key)}
          <g class="area" role="button" tabindex="0" onclick={() => (open = a.num)} onkeydown={(e) => e.key === "Enter" && (open = a.num)}>
            <title>{a.num} · {a.name}: {a.done} done, {a.started} started, {a.open} open; {a.threads} threads</title>
            <rect x={a.x} y={a.y} width={a.w} height={a.h} rx="6" fill={PALETTE[a.color]} />
            <text x={a.x + 12} y={a.y + 18} class="anum">{a.num}</text>
            <text x={a.x + a.w - 12} y={a.y + 18} class="acount">{a.done}/{a.total}</text>
            {#each wrap(a.name, 22) as l, k}<text x={a.x + a.w / 2} y={a.y + (wrap(a.name, 22).length > 1 ? 38 : 46) + k * 17} class="aname">{l}</text>{/each}
            {@render bar(a, a.x + 12, a.y + a.h - 14, a.w - 24, true)}
          </g>
        {/each}

        {#if ov.unsorted}
          {@const u = ov.unsorted}
          <g class="area unsorted" role="button" tabindex="0" onclick={() => (open = UNSORTED)} onkeydown={(e) => e.key === "Enter" && (open = UNSORTED)}>
            <rect x={u.x} y={u.y} width={u.w} height={u.h} rx="6" />
            <text x={u.x + u.w / 2} y={u.y + 25} class="uname">Unsorted</text>
            <text x={u.x + u.w / 2} y={u.y + 42} class="ucount">{u.count} threads with no item</text>
          </g>
        {/if}
      </svg>
      {#if data.error}<p class="warn" title={data.error}>The plan has a problem: {clip(data.error, 90)}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .map {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    overflow: hidden;
  }
  .canvas {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: safe center;
    padding: 12px 16px;
  }
  svg {
    flex: none;
    font-family: var(--text);
    /* Sitka's old-style figures make "S002" read "Soo2". */
    font-variant-numeric: lining-nums;
  }
  .note,
  .problem {
    margin: auto;
    color: var(--muted);
    max-width: 560px;
    padding: 24px;
  }
  .problem h2 {
    font-family: var(--display);
    font-weight: 400;
    color: var(--ink);
    margin: 0 0 6px;
  }
  .plain {
    text-align: center;
  }
  .problem pre {
    white-space: pre-wrap;
    font-family: var(--mono);
    font-size: 12.5px;
    color: var(--critical);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 10px 12px;
  }
  .problem .file,
  .warn {
    font-size: 12px;
    color: var(--muted);
  }
  .crumb {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px 0 10px;
    color: var(--ink-2);
    flex: none;
  }
  .crumb .tool {
    color: var(--muted);
  }
  .crumb .area {
    color: var(--ink);
    font-family: var(--display);
    font-size: 16px;
  }
  .crumb .sep,
  .crumb .count {
    color: var(--muted);
    font-size: 12.5px;
  }
  .sw {
    width: 12px;
    height: 12px;
    border-radius: 3px;
  }

  /* The overview. */
  .spoke {
    fill: none;
    stroke: var(--rule);
    stroke-width: 1.3;
  }
  .edge {
    fill: none;
    stroke: var(--muted);
    stroke-width: 1.4;
  }
  .head {
    fill: var(--muted);
  }
  .lbg {
    fill: var(--paper);
  }
  .label {
    font-size: 11.5px;
    fill: var(--ink-2);
    text-anchor: middle;
  }
  .center rect {
    fill: #e2b04e;
  }
  .cname {
    font-family: var(--display);
    font-size: 20px;
    fill: #2b2118;
    text-anchor: middle;
  }
  .cnow {
    font-size: 11.5px;
    fill: #5a4526;
    text-anchor: middle;
  }
  .area {
    cursor: pointer;
    outline: none;
  }
  .area:hover > rect:first-of-type,
  .area:focus-visible > rect:first-of-type {
    filter: brightness(1.1);
  }
  .area:focus-visible > rect:first-of-type {
    stroke: var(--ink);
    stroke-width: 1.5;
  }
  .anum,
  .acount {
    font-size: 11px;
    fill: rgba(255, 255, 255, 0.75);
  }
  .acount {
    text-anchor: end;
  }
  .aname {
    font-size: 15px;
    fill: #fff;
    text-anchor: middle;
  }
  .bar-open.on {
    fill: rgba(255, 255, 255, 0.22);
  }
  .bar-started.on {
    fill: rgba(255, 255, 255, 0.55);
  }
  .bar-done.on {
    fill: #fff;
  }
  .unsorted rect {
    fill: var(--panel);
    stroke: var(--rule);
    stroke-dasharray: 4 3;
  }
  .uname {
    font-size: 14px;
    fill: var(--ink);
    text-anchor: middle;
  }
  .ucount {
    font-size: 11px;
    fill: var(--muted);
    text-anchor: middle;
  }

  /* An area, opened. */
  .card {
    fill: var(--paper);
    stroke: var(--line);
  }
  .item.done .card {
    fill: var(--panel);
  }
  .id {
    font-family: var(--mono);
    font-size: 12px;
    fill: var(--ink-2);
  }
  .needs {
    font-size: 11px;
    fill: var(--muted);
  }
  .iname {
    font-size: 14px;
    fill: var(--ink);
  }
  .rule {
    stroke: var(--line);
  }
  .st.done {
    fill: var(--good);
  }
  .st.started {
    fill: var(--accent);
  }
  .st.open {
    fill: none;
    stroke: var(--rule);
    stroke-width: 1.5;
  }
  .thread {
    cursor: pointer;
    outline: none;
  }
  .hit {
    fill: transparent;
  }
  .thread:hover .hit,
  .thread:focus-visible .hit {
    fill: var(--sunken);
  }
  .thread.sel .hit {
    fill: var(--accent-tint);
  }
  .tline {
    font-size: 12.5px;
    fill: var(--ink);
  }
  /* A thread's status square, as the list's (.sq in Shell's app.css). */
  .ts {
    fill: var(--muted);
  }
  .ts.starting {
    fill: var(--cat-slate);
  }
  .ts.running {
    fill: var(--accent);
  }
  .ts.attention,
  .ts.blocked {
    fill: var(--warning);
  }
  .ts.idle {
    fill: var(--cat-teal);
  }
  .ts.done {
    fill: var(--good);
  }
  .ts.failed {
    fill: var(--critical);
  }
  .ts.limited {
    fill: var(--cat-plum);
  }
  .ts.exited {
    fill: none;
    stroke: var(--rule);
    stroke-width: 1.5;
  }
</style>
