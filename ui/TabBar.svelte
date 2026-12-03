<script lang="ts">
  // The top row over the page, as Obsidian's tab strip: one tab per open thread, + for a new
  // thread, the list of tabs and the right pane's button. Empty space drags the window; a
  // double click there maximises it.
  import Icon from "@shell/Icon.svelte";
  import { app, shell, closeTab, newThread, openThread, showMap, toggle } from "./store.svelte";
  import WindowControls from "@shell/WindowControls.svelte";

  let tabs = $derived(app.view.tabs.map((id) => app.threads.find((t) => t.id === id)).filter((t) => t !== undefined));
  let list = $state<{ x: number; y: number } | null>(null);
</script>

<svelte:window onclick={() => (list = null)} onkeydown={(e) => e.key === "Escape" && (list = null)} />

<div class="strip" data-tauri-drag-region>
  <div class="tabs" data-tauri-drag-region>
    <button
      class="tab map"
      class:active={app.view.map || app.view.selected === null}
      role="tab"
      aria-selected={app.view.map || app.view.selected === null}
      title="The project's map"
      onclick={showMap}
      ><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"
        ><path d="M9 4L3 6v14l6-2 6 2 6-2V4l-6 2-6-2zM9 4v14M15 6v14" /></svg
      ><span class="name">Map</span></button
    >
    {#each tabs as t (t.id)}
      <div
        class="tab"
        class:active={!app.view.map && app.view.selected === t.id}
        role="tab"
        tabindex="0"
        aria-selected={app.view.selected === t.id}
        title="Thread #{t.number} · {t.title}"
        onclick={() => openThread(t.id)}
        onauxclick={(e) => e.button === 1 && closeTab(t.id)}
        onkeydown={(e) => e.key === "Enter" && openThread(t.id)}
      >
        <span class="name">{t.title}</span>
        <button
          class="x"
          title="Close the tab (Ctrl+W)"
          onclick={(e) => {
            e.stopPropagation();
            closeTab(t.id);
          }}><Icon name="close" size={14} /></button
        >
      </div>
    {/each}
    <button class="tool new" title="New thread (Ctrl+N)" onclick={() => newThread()} disabled={!app.ready}><Icon name="plus" size={18} /></button>
  </div>

  <button
    class="tool"
    title="Open tabs"
    onclick={(e) => {
      e.stopPropagation();
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      list = list ? null : { x: r.right - 240, y: r.bottom + 2 };
    }}><Icon name="chevron" size={18} /></button
  >
  <button class="tool" class:on={shell.rightOpen} title="Show or hide the right pane" onclick={() => toggle("rightOpen")}><Icon name="right" size={18} /></button>
  {#if !shell.rightOpen}<WindowControls />{/if}
</div>

{#if list}
  <div class="menu" style="left:{list.x}px; top:{list.y}px; width:240px" role="menu" tabindex="-1">
    {#each tabs as t (t.id)}
      <button onclick={() => openThread(t.id)}>
        <span class="check">{#if app.view.selected === t.id}<Icon name="check" size={14} />{/if}</span>
        <span class="ell">{t.title}</span>
      </button>
    {:else}
      <div class="label">No open tabs</div>
    {/each}
    {#if tabs.length}
      <hr />
      <button onclick={() => [...app.view.tabs].forEach(closeTab)}><span class="check"></span>Close all tabs</button>
    {/if}
  </div>
{/if}

<style>
  .strip {
    height: var(--header);
    display: flex;
    align-items: center;
    gap: 2px;
    background: var(--panel);
    padding-left: 6px;
    flex: none;
  }
  .strip > .tool:last-of-type {
    margin-right: 6px;
  }
  .tabs {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: flex-end;
    gap: 1px;
    overflow: hidden;
  }
  .tab {
    position: relative;
    flex: 0 1 200px;
    min-width: 60px;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 6px 0 14px;
    border-radius: 8px 8px 0 0;
    color: var(--ink-2);
    cursor: default;
    outline: none;
  }
  .tab:not(.active):hover::before {
    content: "";
    position: absolute;
    inset: 2px 2px 4px;
    border-radius: 6px;
    background: var(--sunken);
    z-index: 0;
  }
  .tab.active {
    background: var(--paper);
    color: var(--ink);
  }
  /* The active tab's curved feet, as Obsidian's. */
  .tab.active::before,
  .tab.active::after {
    content: "";
    position: absolute;
    bottom: 0;
    width: 8px;
    height: 8px;
  }
  .tab.active::before {
    left: -8px;
    background: radial-gradient(circle at 0 0, transparent 8px, var(--paper) 8.5px);
  }
  .tab.active::after {
    right: -8px;
    background: radial-gradient(circle at 100% 0, transparent 8px, var(--paper) 8.5px);
  }
  .tab + .tab:not(.active)::after {
    content: "";
    position: absolute;
    left: -1px;
    top: 9px;
    height: 16px;
    width: 1px;
    background: var(--line);
  }
  .tab.active + .tab::after {
    display: none;
  }
  .name {
    position: relative;
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* The Map tab: always first, never closed. */
  .tab.map {
    flex: none;
    min-width: 0;
    padding: 0 12px;
    border: none;
    background: none;
    font: inherit;
  }
  .tab.map.active {
    background: var(--paper);
  }
  .tab.map svg {
    position: relative;
  }
  .x {
    position: relative;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: none;
    border-radius: 4px;
    background: none;
    color: var(--muted);
    padding: 0;
    flex: none;
    visibility: hidden;
  }
  .tab.active .x,
  .tab:hover .x {
    visibility: visible;
  }
  .x:hover {
    background: var(--sunken);
    color: var(--ink);
  }
  .new {
    align-self: center;
    margin-left: 6px;
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
