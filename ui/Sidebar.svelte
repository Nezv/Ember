<script lang="ts">
  // The desktop's left pane: the project with the list's tools and New thread, the Orchestrator and the
  // Evaluator with what each is doing (their marks where the divisions have their tags), then the threads; the theme and the accounts' settings at the bottom.
  import Icon from "@shell/Icon.svelte";
  import Glyph from "./Glyph.svelte";
  import { flipTheme } from "@shell/shell.svelte";
  import type { SeatRole, ThreadInfo } from "./ipc";
  import ListTools from "./ListTools.svelte";
  import { top } from "./nav";
  import ProjectButton from "./ProjectButton.svelte";
  import * as rules from "./projects";
  import { app, goSeat, mine, open, seatOf, shell, STATUS_TEXT, waitingCount } from "./store.svelte";
  import ThreadList from "./ThreadList.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  const SEATS: { role: SeatRole; name: string }[] = [{ role: "orchestrator", name: "Orchestrator" }, { role: "evaluator", name: "Evaluator" }];
  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let waiting = $derived(waitingCount());
  let over = $derived(top(app.nav));
  const does = (t?: ThreadInfo) => (!t ? "" : t.doing || (rules.isWorking(t) || rules.needsYou(t) ? STATUS_TEXT[t.status] : ""));
  /** What it does itself, else what is out there for it. */
  let out = $derived(mine().filter((t) => !rules.isSeat(t) && !t.archived && (rules.isWorking(t) || rules.needsYou(t))).length);
  const says = (role: SeatRole) => does(seatOf(role)) || (role === "evaluator" ? (waiting ? `${waiting} to check` : "Nothing to check") : out ? `${out} thread${out === 1 ? "" : "s"} out` : "No threads out");
  const chosen = (role: SeatRole) => !over && app.nav.page === (role === "evaluator" ? "evaluator" : "chats");
</script>

<aside class="side">
  <div class="top"><ProjectButton /><ListTools /><button class="tool new" class:on={over?.kind === "new"} title="New thread" onclick={() => open({ kind: "new" })}><Icon name="plus" size={18} stroke={1.9} /></button></div>
  <div class="list">
    {#each SEATS as { role, name } (role)}
      {@const t = seatOf(role)}
      <button class="go" class:active={chosen(role)} data-seat-row={role} onclick={() => goSeat(role)} oncontextmenu={(e) => { e.preventDefault(); if (t) menu = { x: e.clientX, y: e.clientY, t }; }}>
        <span class="mark"><Glyph name={role} size={17} /></span>
        <span class="two"><span class="what">{#if t && (rules.isWorking(t) || rules.needsYou(t))}<span class="live" class:asks={rules.needsYou(t)}></span>{/if}{name}</span><span class="does">{says(role)}</span></span>
        {#if role === "evaluator" && waiting}<i class="count" title="{waiting} waiting to evaluate">{waiting}</i>{/if}
      </button>
    {/each}
    <ThreadList dense />
  </div>
  <div class="foot">
    <button class="tool theme" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={18} /></button>
    <button class="tool gear" title="Accounts, programs and paired devices" onclick={() => (shell.showSettings = true)}><Icon name="gear" size={18} /></button>
  </div>
</aside>

{#if menu}<ThreadMenu thread={menu.t} x={menu.x} y={menu.y} onClose={() => (menu = null)} />{/if}

<style>
  .side {
    width: var(--left);
    flex: none;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border-right: 1px solid var(--line);
    font-family: var(--sans);
  }
  .top,
  .foot {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: none;
    padding: 0 10px;
  }
  .top {
    height: var(--header);
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 10px 12px;
  }
  .go {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 44px;
    border: none;
    background: none;
    border-radius: 9px;
    padding: 5px 10px 5px 0;
    text-align: left;
    font: 700 var(--f13-5)/1.3 var(--sans);
    cursor: pointer;
  }
  .mark {
    display: grid;
    flex: none;
    width: 38px;
    padding-left: 9px;
    justify-content: start;
    color: var(--ink-2);
  }
  .two {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding-left: 10px;
  }
  .go:last-of-type {
    margin-bottom: 8px;
  }
  .what {
    display: flex;
    align-items: center;
  }
  .does {
    font: 400 var(--f12)/1.35 var(--sans);
    color: var(--ink-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .live {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--muted);
    margin-right: 8px;
    animation: pulse 1.4s ease-in-out infinite;
  }
  .live.asks {
    background: var(--ink);
    animation: none;
  }
  .count {
    margin-left: auto;
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--ink);
    color: var(--paper);
    font: 700 var(--f11-5)/20px var(--sans);
    text-align: center;
  }
  .go:hover,
  .go.active,
  .side :global(.row:hover),
  .side :global(.row.active) {
    background: var(--sunken);
  }
  .foot {
    padding: 6px 10px;
    border-top: 1px solid var(--line);
    gap: 4px;
  }
</style>
