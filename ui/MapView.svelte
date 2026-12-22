<script lang="ts" module>
  import type { MapData } from "./map";
  /** The last map of each project, so opening it again draws at once (the core keeps the plan
   * until its file changes; this keeps the trip to the core off the first frame). */
  const kept = new Map<string, MapData>();
</script>

<script lang="ts">
  // The project map, where the chat is: the one map of every project (skills/project-map/
  // STANDARD.md) — the project as a circle in the middle, each area a cluster of item boxes
  // joined by curves to its pill label (ui/map.ts lays it out, from the project's plan via the
  // core). The stage is scaled to fit the pane, so it is never off the page. Hover a box for its
  // threads; click a box to open its newest thread's chat; click a pill (or its chevron) to fold
  // the area to its pill — kept per project; a legend chip picks a status, an owner or the gates
  // out (the rest dim), Esc clears. A plain folder (no project, no plan) has no map: its page
  // offers a new thread, as does a project with no plan.
  import { onMount } from "svelte";
  import { api } from "./ipc";
  import { layout, threadLine, type MapBox } from "./map";
  import { app, open, openThread, root, STATUS_TEXT } from "./store.svelte";

  const born = performance.now();
  let dir = $derived(root());
  let key = $derived(dir.toLowerCase());
  let data = $state<MapData | null>(kept.get(root().toLowerCase()) ?? null);
  let failed = $state<string | null>(null);
  let filter = $state<{ k: "status" | "owner" | "gate"; v: string } | null>(null);
  let collapsed = $state<Set<string>>(readFolded(root()));
  let tip = $state<{ x: number; y: number; box: MapBox } | null>(null);
  let el = $state<HTMLDivElement>();
  let cw = $state(800);
  let ch = $state(600);

  // The areas folded to their pill, kept per project (Unsorted starts folded).
  function readFolded(dir: string): Set<string> {
    try {
      const v = localStorage.getItem(`mapFolded:${dir.toLowerCase()}`);
      return new Set(v === null ? ["unsorted"] : (JSON.parse(v) as string[]));
    } catch {
      return new Set(["unsorted"]);
    }
  }
  function setFolded(next: Set<string>) {
    collapsed = next;
    try {
      localStorage.setItem(`mapFolded:${dir.toLowerCase()}`, JSON.stringify([...next]));
    } catch {}
  }
  function fold(key: string) {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    setFolded(next);
    tip = null;
  }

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

  // A new project: its own map, unfiltered; the plan is looked at again every few seconds
  // (the core answers from its cache until the file changes).
  $effect(() => {
    key;
    data = kept.get(key) ?? null;
    collapsed = readFolded(dir);
    filter = null;
    tip = null;
    load();
    const t = setInterval(load, 4000);
    return () => clearInterval(t);
  });

  // The stage is laid out for this pane's size (the columns and widths that fill it best) and
  // scaled to fit: nothing is off the page.
  let lay = $derived(data ? layout(data, app.threads, dir, { view: { w: Math.max(200, cw - 16), h: Math.max(200, ch - 16) }, collapsed }) : null);
  let scale = $derived(lay ? lay.scale : 1);

  onMount(() => {
    // The time to draw: from the page asking for the map to the frame after it is in the page
    // (kept on the element as data-ms, for the probe).
    const done = () => requestAnimationFrame(() => setTimeout(() => {
      const ms = Math.round((performance.now() - born) * 10) / 10;
      el?.setAttribute("data-ms", String(ms));
    }));
    if (lay) done();
    else {
      const t = setInterval(() => lay && (clearInterval(t), done()), 5);
    }
  });

  const STATUS: Record<string, string> = { done: "Done", running: "Running now", partial: "Partly done", todo: "To do", skipped: "Skipped" };
  const grey = (i: number) => `--map-a${i % 4}`;
  const onGrey = (i: number) => `--map-on-${i % 4}`;
  const shortId = (b: MapBox) => (b.id ? b.id.replace(/^[A-Z]/, "") : `#${b.threads[0]?.number ?? ""}`);
  const dim = (b: MapBox) =>
    filter !== null && !(filter.k === "status" ? b.status === filter.v : filter.k === "owner" ? b.owner === filter.v : b.gate);

  function pick(k: "status" | "owner" | "gate", v: string) {
    filter = filter && filter.k === k && filter.v === v ? null : { k, v };
  }

  function openBox(b: MapBox) {
    const t = b.threads.reduce((m, x) => (x.number > (m?.number ?? -1) ? x : m), b.threads[0]);
    if (t) openThread(t.id);
  }

  function showTip(e: MouseEvent, box: MapBox) {
    tip = { x: Math.min(e.clientX + 14, window.innerWidth - 356), y: Math.min(e.clientY + 14, window.innerHeight - 180), box };
  }

  function onKey(e: KeyboardEvent) {
    // Only while the map is on screen (a hidden module stays mounted).
    if (e.key === "Escape" && filter && el?.offsetParent) {
      filter = null;
      tip = null;
      e.preventDefault();
    }
  }

  let allBoxes = $derived((lay?.areas ?? []).flatMap((a) => (a.collapsed ? [] : a.boxes)));
  // The legend counts the whole plan (folded areas too), through the areas' own counts.
  let counts = $derived.by(() => {
    const c: Record<string, number> = { done: 0, running: 0, partial: 0, todo: 0, skipped: 0 };
    for (const a of lay?.areas ?? []) if (a.num) for (const st of Object.keys(c)) c[st] += a[st as "done"];
    return c;
  });
  let owners = $derived.by(() => {
    const c = new Map<string, number>();
    for (const a of lay?.areas ?? []) for (const b of a.boxes) if (b.owner && a.num) c.set(b.owner, (c.get(b.owner) ?? 0) + 1);
    return [...c];
  });
  let gates = $derived(allBoxes.filter((b) => b.gate).length);
  let runningIds = $derived(allBoxes.filter((b) => b.status === "running").map((b) => b.id || `#${b.threads[0]?.number}`).join(", "));
  let allFolded = $derived(!!lay && lay.areas.length > 0 && lay.areas.every((a) => a.collapsed));
</script>

<svelte:window onkeydown={onKey} />

<div class="map" bind:this={el}>
  {#if !data}
    <p class="note">{failed ? `The map can't be read: ${failed}` : "Reading the plan…"}</p>
  {:else if data.plain}
    <div class="problem plain">
      <h2>{data.name}</h2>
      <p>A plain folder. A thread here needs only a short name.</p>
      <button class="btn primary" onclick={() => open({ kind: "new" })}>New thread</button>
    </div>
  {:else if data.error && !lay?.areas.length}
    <div class="problem">
      <h2>{data.name}</h2>
      <p>The plan can't be drawn.</p>
      <pre>{data.error}</pre>
      <p class="file">{data.file}</p>
      <button class="btn" onclick={() => open({ kind: "new" })}>New thread</button>
    </div>
  {:else if lay}
    <div class="legend" role="group" aria-label="Map filters">
      <span class="hint">Hover a box for its threads · click a box to open its newest thread · click an area to fold it</span>
      {#each [["done", "Done"], ["running", "Running now"], ["partial", "Partly done"], ["todo", "To do"], ["skipped", "Skipped"]] as [v, label] (v)}
        <button aria-pressed={filter?.k === "status" && filter.v === v} onclick={() => pick("status", v)}>
          <i class="sw {v}"></i>{label}
          <small>{counts[v] ?? 0}{v === "running" && runningIds ? ` · ${runningIds}` : ""}</small>
        </button>
      {/each}
      {#each owners as [who, n] (who)}
        <button aria-pressed={filter?.k === "owner" && filter.v === who} onclick={() => pick("owner", who)}>
          <i class="sw owner"></i>{who.length > 14 ? `${who.slice(0, 13)}…` : who}<small>{n}</small>
        </button>
      {/each}
      {#if gates}
        <button aria-pressed={filter?.k === "gate"} onclick={() => pick("gate", "")}>
          <i class="sw gate"></i>Gate<small>{gates}</small>
        </button>
      {/if}
      <button class="fold" onclick={() => setFolded(allFolded ? new Set() : new Set(lay!.areas.map((a) => a.key)))}>
        {allFolded ? "Unfold all" : "Fold all"}
      </button>
    </div>
    <div class="stagewrap" bind:clientWidth={cw} bind:clientHeight={ch}>
      <div class="stagebox" style="width:{lay.w * scale}px;height:{lay.h * scale}px">
      <div class="stage" class:one={lay.lines === 1} style="width:{lay.w}px;height:{lay.h}px;transform:scale({scale})">
        <svg width={lay.w} height={lay.h} viewBox="0 0 {lay.w} {lay.h}" role="img" aria-label="{data.name}: the project map">
          {#each lay.segments as s, i (i)}
            <line x1={s.x1} y1={s.y1} x2={s.x2} y2={s.y2} stroke={`var(${grey(s.area)})`} stroke-width={s.w} />
          {/each}
          {#each lay.curves as c, i (i)}
            <path d={c.d} fill="none" stroke={`var(${grey(c.area)})`} stroke-width={c.w} />
          {/each}
        </svg>

        <div
          class="core"
          style="left:{lay.center.x}px;top:{lay.center.y}px;width:{lay.center.w}px;height:{lay.center.h}px"
          title={lay.center.now ? `Now: ${lay.center.now}` : lay.center.name}
        >
          {lay.center.name}<small>{lay.center.done}/{lay.center.total} done</small>
        </div>

        {#each lay.areas as a (a.key + a.index)}
          <div
            class="area"
            class:folded={a.collapsed}
            role="button"
            tabindex="0"
            aria-expanded={!a.collapsed}
            style="left:{a.x}px;top:{a.y}px;width:{a.w}px;height:{a.h}px;--c:var({grey(a.index)});--onc:var({onGrey(a.index)})"
            title={`${a.num ? `${a.num} · ` : ""}${a.name}: ${a.done} done, ${a.running} running, ${a.partial} partly, ${a.todo} to do${a.skipped ? `, ${a.skipped} skipped` : ""}; ${a.threads} threads. Click to ${a.collapsed ? "unfold" : "fold"}.`}
            onclick={() => fold(a.key)}
            onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), fold(a.key))}
          >
            <span class="chev" aria-hidden="true">{a.collapsed ? "▸" : "▾"}</span>
            {a.name}<small>{a.num ? `${a.done}/${a.total} done` : `${a.total} ${a.total === 1 ? "thread" : "threads"}`}</small>
          </div>
          {#each a.boxes as b (b.key)}
            <svelte:element
              this={b.threads.length > 0 ? "button" : "div"}
              type={b.threads.length > 0 ? "button" : undefined}
              role={b.threads.length > 0 ? undefined : "img"}
              aria-label={b.threads.length > 0 ? undefined : `${b.id} ${b.name}`}
              class="box {b.status}"
              class:dim={dim(b)}
              class:gate={b.gate}
              class:owned={!!b.owner}
              class:clickable={b.threads.length > 0}
              style="left:{b.x}px;top:{b.y}px;width:{b.w}px;height:{b.h}px;border-color:var({grey(b.area)});--c:var({grey(b.area)});--onc:var({onGrey(b.area)})"
              title={b.threads.length ? `${b.id || `#${b.threads[0].number}`} · ${b.title} (${b.threads.length} ${b.threads.length === 1 ? "thread" : "threads"})` : undefined}
              onclick={() => openBox(b)}
              onmouseenter={(e: MouseEvent) => showTip(e, b)}
              onmousemove={(e: MouseEvent) => showTip(e, b)}
              onmouseleave={() => (tip = null)}
            >
              <span><b>{shortId(b)}</b>{b.name}</span>
              {#if b.owner}<em class="tag">{b.owner.slice(0, 6).toUpperCase()}</em>{/if}
            </svelte:element>
          {/each}
        {/each}
      </div>
      </div>
    </div>
    {#if data.error}<p class="warn" title={data.error}>The plan has a problem: {data.error.slice(0, 90)}…</p>{/if}
  {/if}
</div>

{#if tip && lay}
  {@const b = tip.box}
  <div class="tip" style="left:{tip.x}px;top:{tip.y}px">
    <b>{b.id ? `${b.id} · ` : ""}{b.title}</b>
    <p>{lay.areas[b.area]?.num} {lay.areas[b.area]?.name}{b.tag ? ` · ${b.tag}` : ""}</p>
    <p>{STATUS[b.status]}{b.owner ? ` · owner: ${b.owner}` : ""}{b.gate ? " · milestone gate" : ""}{b.note ? ` · ${b.note}` : ""}{b.needs.length ? ` · needs ${b.needs.join(", ")}` : ""}</p>
    {#if b.threads.length}
      {#each b.threads as t (t.id)}<p>{threadLine(t)} ({STATUS_TEXT[t.status] ?? t.status})</p>{/each}
    {:else}
      <p>No threads yet.</p>
    {/if}
  </div>
{/if}

<style>
  .map {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    overflow: hidden;
  }
  .legend {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    justify-content: center;
    align-items: center;
    padding: 6px 10px 2px;
  }
  .legend .hint {
    font-size: 11px;
    color: var(--muted);
    margin-right: 6px;
  }
  .legend button {
    background: var(--panel);
    color: var(--ink-2);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 4px 9px;
    font: inherit;
    font-size: 11px;
    white-space: nowrap;
    cursor: pointer;
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .legend button:hover {
    background: var(--sunken);
  }
  .legend button[aria-pressed="true"] {
    background: var(--ink);
    color: var(--paper);
    border-color: var(--ink);
  }
  .legend .sw {
    display: inline-block;
    width: 18px;
    height: 11px;
    border-radius: 4px;
    border: 1.5px solid var(--rule);
    background: var(--paper);
  }
  .legend .sw.done {
    background: var(--ink);
  }
  .legend .sw.partial {
    background: linear-gradient(90deg, var(--rule) 50%, var(--paper) 50%);
  }
  .legend .sw.skipped {
    border-style: dashed;
  }
  .legend .sw.owner {
    background: repeating-linear-gradient(135deg, var(--rule) 0 3px, transparent 3px 6px);
  }
  .legend .sw.gate {
    box-shadow: 0 0 0 1.5px var(--ink);
  }
  .legend .fold {
    margin-left: 6px;
  }
  .legend .sw.running {
    border-width: 2.5px;
    border-color: var(--ink);
  }
  .stagewrap {
    flex: 1;
    min-height: 0;
    position: relative;
    overflow: auto;
    display: flex;
  }
  /* Centered when it fits, scrollable when the readable floor (0.8) makes it bigger than the pane. */
  .stagebox {
    margin: auto;
    flex: none;
    position: relative;
  }
  /* The stage: project_map.html's fixed canvas, scaled to the pane. */
  .stage {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    font-family: var(--text);
    font-variant-numeric: lining-nums;
  }
  .stage svg {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .box {
    position: absolute;
    box-sizing: border-box;
    border-radius: 8px;
    padding: 3px 7px;
    text-align: left;
    font-size: 10.5px;
    line-height: 12px;
    overflow: hidden;
    cursor: default;
    border: 1.5px solid;
    background: var(--paper);
    color: var(--ink-2);
    transition: opacity 0.15s;
  }
  .box b {
    font-size: 10.5px;
    margin-right: 4px;
  }
  .box span {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .box.clickable {
    cursor: pointer;
  }
  .box.done {
    background: var(--c);
    color: var(--onc, var(--paper));
    border-color: var(--c);
  }
  .box.partial {
    color: var(--ink);
    border-width: 2px;
    background: linear-gradient(90deg, color-mix(in srgb, var(--c) 40%, var(--paper)) 50%, var(--paper) 50%);
  }
  .box.skipped {
    border-style: dashed;
    opacity: 0.55;
  }
  .box.skipped span {
    text-decoration: line-through;
  }
  .box.gate {
    box-shadow: 0 0 0 1.5px var(--ink);
  }
  .box.owned {
    padding-right: 42px;
  }
  .box .tag {
    position: absolute;
    right: 3px;
    top: 2px;
    font: 700 8.5px var(--text);
    font-style: normal;
    padding: 0 3px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--paper);
  }
  /* The compact rows: one line of text, the full title in the tooltip. */
  .stage.one .box {
    padding-top: 1px;
    padding-bottom: 0;
    line-height: 14px;
  }
  .stage.one .box span {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }
  .box.running {
    color: var(--ink);
    border-width: 2.5px;
    animation: glow 1.6s ease-in-out infinite;
  }
  @keyframes glow {
    50% {
      box-shadow: 0 0 10px var(--c);
    }
  }
  .box.dim {
    opacity: 0.13;
  }
  .area {
    position: absolute;
    box-sizing: border-box;
    border-radius: 25px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    font-weight: 650;
    font-size: 13px;
    background: var(--c);
    color: var(--onc);
    text-align: center;
    line-height: 15px;
    padding: 0 8px;
    cursor: pointer;
    transition: opacity 0.15s;
  }
  .area small {
    font-weight: 500;
    font-size: 11px;
    opacity: 0.75;
  }
  .area .chev {
    position: absolute;
    right: 9px;
    top: 4px;
    font-size: 10px;
    opacity: 0.8;
  }
  .area.folded {
    opacity: 0.8;
    border: 1.5px dashed var(--onc);
  }
  .area:focus-visible,
  .box:focus-visible {
    outline: 2px solid var(--ink);
    outline-offset: 1px;
  }
  .core {
    position: absolute;
    box-sizing: border-box;
    border-radius: 58px;
    text-align: center;
    background: var(--ink);
    color: var(--paper);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    font-weight: 750;
    font-size: 20px;
    line-height: 22px;
    padding: 0 10px;
    overflow: hidden;
  }
  .core small {
    font-weight: 500;
    font-size: 12px;
    opacity: 0.7;
    margin-top: 3px;
  }
  .tip {
    position: fixed;
    z-index: 60;
    max-width: 340px;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 10px 12px;
    font: 13px/1.35 var(--text);
    box-shadow: var(--shadow);
    pointer-events: none;
  }
  .tip p {
    margin: 4px 0 0;
    color: var(--ink-2);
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
  .warn {
    flex: none;
    margin: 0;
    padding: 0 16px 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
