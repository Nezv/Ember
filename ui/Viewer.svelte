<script lang="ts">
  // A picture over the whole window: < and > (or the arrow keys) to the others, Esc or a click
  // beside it to close.
  import { onMount } from "svelte";
  import Picture from "./Picture.svelte";
  import type { Shot } from "./pictures";

  let { pictures, start, close }: { pictures: Shot[]; start: number; close: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let at = $state(start);
  let n = $derived(pictures.length);
  let now = $derived(pictures[Math.min(at, n - 1)]);
  const step = (by: number) => (at = (at + by + n) % n);
  let shut: HTMLButtonElement;

  onMount(() => {
    const before = document.activeElement as HTMLElement | null;
    shut.focus();
    return () => before?.focus();
  });

  /** Before anything else hears it: Esc here must not stop the thread's turn. */
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") close();
    else if (e.key === "ArrowLeft" && n > 1) step(-1);
    else if (e.key === "ArrowRight" && n > 1) step(1);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="viewer" role="dialog" aria-modal="true" aria-label="Picture">
  <button class="shut" bind:this={shut} title="Close (Esc)" onclick={close}>✕</button>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="stage" onclick={(e) => (e.target as HTMLElement).tagName !== "IMG" && close()}>
    <Picture picture={now} />
  </div>
  <div class="bar">
    {#if n > 1}<button title="Previous picture" onclick={() => step(-1)}>&lt;</button>{/if}
    <span class="selectable">{now.caption || now.name}</span>
    {#if n > 1}
      <span class="count">{at + 1} / {n}</span>
      <button title="Next picture" onclick={() => step(1)}>&gt;</button>
    {/if}
  </div>
</div>

<style>
  .viewer {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 44px 24px 18px;
    background: rgba(20, 18, 16, 0.92);
    color: #eee;
  }
  .stage {
    flex: 1;
    min-height: 0;
    align-self: stretch;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 30px;
    font-size: var(--f13);
  }
  .count {
    opacity: 0.7;
    font-variant-numeric: tabular-nums;
  }
  button {
    min-width: 34px;
    height: 30px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    cursor: pointer;
  }
  button:hover {
    background: rgba(255, 255, 255, 0.18);
  }
  .shut {
    position: absolute;
    top: 8px;
    right: 12px;
  }
</style>
