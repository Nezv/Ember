<script lang="ts">
  // The page's header: on a phone the list's button, else back and forward; where this is; and what
  // can be done with the chat.
  import Icon from "@shell/Icon.svelte";
  import WindowControls from "@shell/WindowControls.svelte";
  import { api, type ThreadInfo } from "./ipc";
  import { isSeat } from "./projects";
  import { app, go, newThread, placeLabel, projectName, root, shell, showError, toggle } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { thread }: { thread: ThreadInfo | undefined } = $props();

  let menu = $state<{ x: number; y: number } | null>(null);
  let text = $state("");
  let editing = $derived(thread !== undefined && app.renaming === thread.id);
  const SEAT = { orchestrator: "Orchestrator", evaluator: "Evaluator" };
  let name = $derived(app.view.page === "map" ? "Map" : app.view.page === "reports" ? "Reports" : app.view.seat ? SEAT[app.view.seat] : (thread?.title ?? "New chat"));

  $effect(() => {
    if (editing && thread) text = thread.title;
  });

  function finish(save: boolean) {
    // Esc closes the field, and closing it blurs it: that blur must not save.
    if (!editing) return;
    if (save && thread && text.trim() && text !== thread.title) api.rename(thread.id, text).catch(showError);
    app.renaming = null;
  }

  function focus(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
</script>

<div class="head" data-tauri-drag-region>
  {#if shell.narrow}
    <button class="tool list" title="Threads" onclick={() => (shell.leftOpen = !shell.leftOpen)}><Icon name="menu" size={20} /></button>
  {:else}
    <button class="tool" title="Back" disabled={!app.view.back.length} onclick={() => go("back")}><Icon name="back" size={17} /></button>
    <button class="tool" title="Forward" disabled={!app.view.forward.length} onclick={() => go("forward")}><Icon name="forward" size={17} /></button>
  {/if}

  <div class="crumbs">
    <span class="folder">{projectName(thread?.project ?? root())}</span><span class="sep">/</span>
    {#if editing && thread}
      <input
        class="field"
        bind:value={text}
        use:focus
        onkeydown={(e) => {
          if (e.key === "Enter") finish(true);
          if (e.key === "Escape") finish(false);
        }}
        onblur={() => finish(true)}
      />
    {:else}
      <span class="name" role="textbox" tabindex="-1" ondblclick={() => thread && !isSeat(thread) && (app.renaming = thread.id)}>{name}</span>
    {/if}
    {#if thread}<span class="acc">{placeLabel(thread)}</span>{/if}
  </div>
  {#if thread}
    <button
      class="tool"
      title="More"
      onclick={(e) => {
        e.stopPropagation();
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        menu = menu ? null : { x: r.right - 210, y: r.bottom + 4 };
      }}><Icon name="dots" size={16} /></button
    >
  {/if}
  {#if shell.narrow}
    <button class="tool" title="New chat" onclick={newThread}><Icon name="new-thread" size={19} /></button>
  {/if}
  <button class="tool" class:on={shell.rightOpen} title="Usage" onclick={() => toggle("rightOpen")}><Icon name="right" size={18} /></button>
  {#if !shell.rightOpen && !shell.remote}<WindowControls />{/if}
</div>

{#if menu && thread}
  <ThreadMenu {thread} x={menu.x} y={menu.y} onClose={() => (menu = null)} />
{/if}

<style>
  .head {
    height: var(--header);
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 10px 0 12px;
    background: var(--paper);
    flex: none;
  }
  .head .tool {
    color: var(--muted);
  }
  .head .tool:hover:not(:disabled) {
    color: var(--ink);
  }
  .head .tool:disabled {
    opacity: 0.5;
  }
  .crumbs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: 10px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .folder {
    flex: none;
    color: var(--muted);
  }
  .sep {
    color: var(--muted);
  }
  .name {
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    outline: none;
  }
  .crumbs input {
    width: min(360px, 40vw);
    padding: 1px 6px;
  }
  .acc {
    flex: none;
    font-size: 11.5px;
    color: var(--ink-2);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 5px;
    padding: 0 6px;
  }
  @media (max-width: 760px) {
    .head {
      padding: 0 4px;
      height: 50px;
      border-bottom: 1px solid var(--line);
    }
    .head .tool {
      min-width: 42px;
      min-height: 42px;
    }
    .crumbs {
      margin-left: 2px;
      font-size: 15px;
    }
    .folder,
    .sep {
      display: none;
    }
    .name {
      font-family: var(--display);
      font-weight: 600;
    }
  }
</style>
