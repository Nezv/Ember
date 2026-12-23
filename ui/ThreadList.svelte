<script lang="ts">
  // The project's threads by the divisions of its reports (D40), their tags down the side; in each, what needs
  // you and what works first, then from the newest to the oldest, the ended ones with History on. The phone's first page, under the Orchestrator, and in the desktop's left
  // pane (`dense`), where the pane has the tools and the Orchestrator. A press on a division's
  // name or tag folds it.
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import type { ThreadInfo } from "./ipc";
  import ListTools from "./ListTools.svelte";
  import Logo from "./Logo.svelte";
  import * as rules from "./projects";
  import { app, clock, current, elapsed, fold, goSeat, isFolded, listed, modelLabel, open, openThread, placeLabel, projectName, root, seatOf, STATUS_TEXT } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { dense = false }: { dense?: boolean } = $props();
  let shown = $derived(rules.byDivision(listed(), app.reports.divisions, app.history, app.now));
  let boss = $derived(seatOf("orchestrator"));
  let selected = $derived(current()?.id);
  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);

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

<div class="threads" class:dense>
  {#if !dense}
    <button class="boss" data-seat-row="orchestrator" onclick={() => goSeat("orchestrator")}>
      <span class="text"><span class="name">{#if boss && (rules.isWorking(boss) || rules.needsYou(boss))}<span class="live" class:asks={rules.needsYou(boss)}></span>{/if}Orchestrator</span><span class="does">{(boss && now(boss)) || "Plan tasks, coordinate workers"}</span></span>
      <Icon name="chevron-right" size={20} />
    </button>
    <div class="bar"><ListTools /></div>
  {/if}
  {#each shown.sections as s (s.name)}
    <section class="part" class:tagged={s.tag !== undefined} data-group={s.tag ?? s.name}>
    {#if s.tag === undefined}<span class="tag"></span>{:else}<button class="tag" tabindex="-1" aria-hidden="true" onclick={() => fold(s.tag!)}>{s.tag}</button>{/if}
    <div class="in">
    {#if s.tag === undefined}<div class="group">{s.name}</div>{:else}<button class="group" aria-expanded={!isFolded(s.tag)} onclick={() => fold(s.tag!)}>{s.name}</button>{/if}
    {#each isFolded(s.tag) ? [] : s.threads as t (t.id)}
      {@const does = now(t)}
      <button
        class="row"
        class:active={selected === t.id}
        class:ended={rules.isEnded(t)}
        data-id={t.id}
        title="#{t.number} {t.title}\n{meta(t)}"
        onclick={() => !menu && openThread(t.id)}
        onpointerdown={(e) => hold(e, t)}
        onpointerup={release}
        onpointercancel={release}
        onpointermove={(e) => Math.abs(e.movementX) + Math.abs(e.movementY) > 6 && release()}
        oncontextmenu={(e) => (e.preventDefault(), release(), (menu = { x: e.clientX, y: e.clientY, t }))}
      >
        <span class="text">
          <span class="name">{#if rules.isWorking(t) || rules.needsYou(t)}<span class="live" class:asks={rules.needsYou(t)}></span>{/if}{rules.nameOf(t)}</span>
          {#if does}<span class="does">{does}</span>{/if}
        </span>
        <span class="when">{t.tasks && rules.isWorking(t) ? `${t.tasks[0]}/${t.tasks[1]}` : when(t)}</span>
        <Logo provider={t.provider} account={t.account} size={dense ? 14 : 16} />
      </button>
    {/each}
    </div>
    </section>
  {:else}
    <p>No threads open in {projectName(root())}.{#if shown.hidden}{" "}{shown.hidden} ended: History shows {shown.hidden === 1 ? "it" : "them"}.{/if}</p>
  {/each}
</div>

{#if !dense}<button class="fab new" title="New Thread" onclick={() => open({ kind: "new" })}><Icon name="plus" size={19} stroke={2.2} />New</button>{/if}
{#if menu}<ThreadMenu thread={menu.t} x={menu.x} y={menu.y} onClose={() => (menu = null)} />{/if}

<style>
  .threads {
    font-family: var(--sans);
  }
  .boss,
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    border: none;
    background: none;
    text-align: left;
    cursor: pointer;
    font: inherit;
    user-select: none;
    -webkit-touch-callout: none;
  }
  .boss {
    background: var(--panel);
    border-radius: 18px;
    padding: 14px 14px 14px 16px;
  }
  .bar {
    display: flex;
    justify-content: flex-end;
    gap: 4px;
    height: 0;
  }
  /* Beside the first group's name. */
  .bar :global(.tool) {
    width: 38px;
    height: 38px;
    margin-top: 4px;
    z-index: 1;
  }
  .group {
    font-size: var(--f13);
    font-weight: 700;
    color: var(--muted);
    padding: 16px 4px 4px;
  }
  /* A division's name and tag are pressed to fold it, and look like the text they are. */
  button.group,
  button.tag {
    border: none;
    background: none;
    text-align: left;
    cursor: pointer;
    user-select: none;
  }
  button.group {
    display: block;
    width: 100%;
    font-family: inherit;
    line-height: inherit;
  }
  button.tag {
    align-self: flex-start;
  }
  .row {
    padding: 11px 4px;
  }
  /* A division: its tag at the side, a soft line over its name and threads only. */
  .part {
    display: flex;
    --edge: color-mix(in srgb, var(--line) 60%, var(--rule));
  }
  .in {
    flex: 1;
    min-width: 0;
    border-top: 1px solid var(--edge);
    padding: 5px 0 9px;
  }
  .tag {
    flex: none;
    display: none;
    width: 38px;
    padding: 13px 0 0 4px;
    font: 700 11px/1.5 var(--sans);
    color: var(--muted);
  }
  .tagged .tag {
    display: block;
  }
  .tagged .group {
    font-size: var(--f15);
    color: var(--ink);
    padding: 7px 4px 3px;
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
    font-size: var(--f15-5);
    font-weight: 600;
  }
  .live {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--muted);
    margin-right: 8px;
    vertical-align: 1.5px;
    animation: pulse 1.4s ease-in-out infinite;
  }
  .live.asks {
    background: var(--ink);
    animation: none;
  }
  .does {
    font-size: var(--f13);
    color: var(--ink-2);
  }
  .when {
    font-size: var(--f13);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .ended .name {
    font-weight: 400;
    color: var(--ink-2);
  }
  p {
    color: var(--muted);
    font-size: var(--f14);
    padding: 34px 4px 10px;
    margin: 0;
  }
  .tagged .row:not(.ended) .name {
    font-weight: 500;
  }
  /* Under the Orchestrator's card there is no line to draw. */
  .threads:not(.dense) .part:first-of-type .in {
    border-top: none;
  }
  /* Over the end of the list, above the bottom bar. */
  .fab {
    position: fixed;
    right: 18px;
    bottom: calc(86px + env(safe-area-inset-bottom));
    display: flex;
    align-items: center;
    gap: 7px;
    border: none;
    border-radius: 26px;
    padding: 14px 20px 14px 16px;
    background: var(--ink);
    color: var(--paper);
    font: 700 var(--f15)/1.2 var(--sans);
    box-shadow: var(--shadow);
    cursor: pointer;
    z-index: 3;
  }
  .threads:not(.dense) {
    padding-bottom: 76px;
  }
  .dense .part {
    padding-top: 4px;
  }
  .dense .group {
    font-size: var(--f12);
    padding: 6px 10px 4px;
  }
  .dense .tag {
    display: block;
    padding: 12px 0 0 10px;
    font-size: 10.5px;
  }
  .dense .tagged .group {
    font-size: var(--f13-5);
    padding: 5px 10px 3px;
  }
  .dense .row {
    padding: 5px 10px;
    min-height: 32px;
    border-radius: 9px;
  }
  .dense .name {
    font-size: var(--f13-5);
  }
  .dense .does,
  .dense .when {
    font-size: var(--f12);
  }
  .dense p {
    font-size: var(--f12-5);
    padding: 16px 10px;
  }
</style>
