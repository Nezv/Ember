<script lang="ts">
  // The desktop's left pane: the project with the list's tools, New thread, the Orchestrator and the
  // Evaluator, then the threads; the theme and the accounts' settings at the bottom.
  import Icon from "@shell/Icon.svelte";
  import { flipTheme } from "@shell/shell.svelte";
  import type { SeatRole, ThreadInfo } from "./ipc";
  import ListTools from "./ListTools.svelte";
  import { top } from "./nav";
  import ProjectButton from "./ProjectButton.svelte";
  import * as rules from "./projects";
  import { app, goSeat, open, seatOf, shell, STATUS_TEXT, waitingCount } from "./store.svelte";
  import ThreadList from "./ThreadList.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  const SEATS: { role: SeatRole; name: string }[] = [{ role: "orchestrator", name: "Orchestrator" }, { role: "evaluator", name: "Evaluator" }];
  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let waiting = $derived(waitingCount());
  let over = $derived(top(app.nav));
  const does = (t?: ThreadInfo) => (!t ? "" : t.doing || (rules.isWorking(t) || rules.needsYou(t) ? STATUS_TEXT[t.status] : ""));
  const chosen = (role: SeatRole) => !over && app.nav.page === (role === "evaluator" ? "evaluator" : "chats");
</script>

<aside class="side">
  <div class="top"><ProjectButton /><ListTools /></div>
  <div class="list">
    <button class="go new" class:active={over?.kind === "new"} onclick={() => open({ kind: "new" })}><span class="what"><Icon name="plus" size={17} stroke={1.9} />New thread</span></button>
    {#each SEATS as { role, name } (role)}
      {@const t = seatOf(role)}
      <button class="go" class:active={chosen(role)} data-seat-row={role} onclick={() => goSeat(role)} oncontextmenu={(e) => { e.preventDefault(); if (t) menu = { x: e.clientX, y: e.clientY, t }; }}>
        <span class="what">{#if t && (rules.isWorking(t) || rules.needsYou(t))}<span class="live" class:asks={rules.needsYou(t)}></span>{/if}{name}{#if role === "evaluator" && waiting}<i class="count" title="{waiting} waiting to evaluate">{waiting}</i>{/if}</span>
        {#if does(t)}<span class="does">{does(t)}</span>{/if}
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
    flex-direction: column;
    justify-content: center;
    width: 100%;
    min-height: 32px;
    border: none;
    background: none;
    border-radius: 9px;
    padding: 5px 10px;
    text-align: left;
    font: 700 var(--f13-5)/1.3 var(--sans);
    cursor: pointer;
  }
  .new {
    margin-bottom: 6px;
  }
  .what {
    display: flex;
    align-items: center;
  }
  .new .what {
    gap: 8px;
    margin-left: -2px;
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
