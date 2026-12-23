<script lang="ts">
  // The phone's one way around: Chats, Evaluator (with how many wait), Reports, Quotas.
  import Glyph from "./Glyph.svelte";
  import type { Page } from "./nav";
  import { app, goPage, unreadReports, waitingCount } from "./store.svelte";

  const PAGES: { id: Page; label: string }[] = [{ id: "chats", label: "Chats" }, { id: "evaluator", label: "Evaluator" }, { id: "reports", label: "Reports" }, { id: "usage", label: "Quotas" }];
  let waiting = $derived(waitingCount());
  let news = $derived(unreadReports());
</script>

<nav class="bottom" aria-label="Pages">
  {#each PAGES as p (p.id)}
    <button data-page={p.id} title={p.label} aria-current={app.nav.page === p.id} class:on={app.nav.page === p.id} onclick={() => goPage(p.id)}>
      <span class="shape"><Glyph name={p.id} />{#if p.id === "evaluator" && waiting}<i>{waiting}</i>{:else if p.id === "reports" && news}<i class="news" title="Something unread"></i>{/if}</span>
      <span class="label">{p.label}</span>
    </button>
  {/each}
</nav>

<style>
  .bottom {
    display: flex;
    width: 100%;
    padding: 7px 8px calc(8px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--line);
    flex: none;
  }
  button {
    flex: 1;
    border: none;
    background: none;
    padding: 0;
    display: grid;
    justify-items: center;
    gap: 3px;
    color: var(--muted);
    font: 500 var(--f12)/1.3 var(--sans);
    cursor: pointer;
  }
  .shape {
    position: relative;
    width: 56px;
    height: 31px;
    border-radius: 16px;
    display: grid;
    place-items: center;
  }
  .on {
    color: var(--ink);
    font-weight: 700;
  }
  .on .shape,
  button:active .shape {
    background: var(--sunken);
  }
  i {
    position: absolute;
    top: -3px;
    left: 35px;
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--ink);
    color: var(--paper);
    font: 700 var(--f11-5)/20px var(--sans);
    text-align: center;
  }
  .news {
    top: 3px;
    left: 38px;
    min-width: 0;
    width: 8px;
    height: 8px;
    padding: 0;
  }
</style>
