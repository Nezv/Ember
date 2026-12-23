<script lang="ts">
  // Quotas and Reports: in the right pane while it is open (the other one changes it, the same one closes
  // it), else in the page's bar, where either opens it.
  import Glyph from "./Glyph.svelte";
  import { app, shell, showSide, unreadReports, type Side } from "./store.svelte";

  let { words = true }: { words?: boolean } = $props();
  const SIDES: { id: Side; label: string }[] = [{ id: "usage", label: "Quotas" }, { id: "reports", label: "Reports" }];
  let news = $derived(unreadReports());
</script>

{#each SIDES as s (s.id)}
  {@const on = shell.rightOpen && app.side === s.id}
  <button class="side" class:on data-side={s.id} aria-pressed={on} title={on ? `Hide ${s.label}` : s.label} onclick={() => showSide(s.id)}><Glyph name={s.id} size={18} />{#if words}{s.label}{/if}{#if s.id === "reports" && news}<i class="news" title="Something unread"></i>{/if}</button>
{/each}

<style>
  .side {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
    height: 28px;
    padding: 0 10px 0 7px;
    border: none;
    border-radius: 14px;
    background: none;
    color: var(--ink-2);
    font: 500 var(--f13)/1 var(--sans);
    cursor: pointer;
  }
  .side:hover,
  .side.on {
    background: var(--sunken);
    color: var(--ink);
  }
  .news {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ink);
  }
</style>
