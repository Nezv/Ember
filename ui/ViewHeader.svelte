<script lang="ts">
  // The page's header, as Obsidian's: back and forward, where the thread is (project / name, its
  // account), and on the right renaming and the thread's menu.
  import Icon from "@shell/Icon.svelte";
  import WindowControls from "@shell/WindowControls.svelte";
  import { api, type ThreadInfo } from "./ipc";
  import { accountLabel, app, go, projectName, root, shell, showError, toggle } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { thread }: { thread: ThreadInfo | undefined } = $props();

  let menu = $state<{ x: number; y: number } | null>(null);
  let text = $state("");
  let project = $derived(thread ? projectName(thread.project) : null);
  let editing = $derived(thread !== undefined && app.renaming === thread.id);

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
  <button class="tool" title="Back" disabled={!app.view.back.length} onclick={() => go("back")}><Icon name="back" size={17} /></button>
  <button class="tool" title="Forward" disabled={!app.view.forward.length} onclick={() => go("forward")}><Icon name="forward" size={17} /></button>

  {#if thread}
    <div class="crumbs">
      {#if project}<span class="folder">{project}</span><span class="sep">/</span>{/if}
      {#if editing}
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
        <span class="name" role="textbox" tabindex="-1" ondblclick={() => (app.renaming = thread.id)}>{thread.title}</span>
      {/if}
      <span class="acc">{accountLabel(thread.account)}</span>
    </div>
    <button class="tool" title="Rename" onclick={() => (app.renaming = thread.id)}><Icon name="pencil" size={16} /></button>
    <button
      class="tool"
      title="More"
      onclick={(e) => {
        e.stopPropagation();
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        menu = menu ? null : { x: r.right - 200, y: r.bottom + 4 };
      }}><Icon name="dots" size={16} /></button
    >
  {:else}
    <span class="crumbs"><span class="folder">{projectName(root())}</span><span class="sep">/</span><span class="name">{app.seat ? "Workstation" : app.view.map ? "Map" : "New chat"}</span></span>
  {/if}
  <button class="tool" class:on={shell.rightOpen} title="Show or hide the right pane" onclick={() => toggle("rightOpen")}><Icon name="right" size={18} /></button>
  {#if !shell.rightOpen}<WindowControls />{/if}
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
    margin-left: 14px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .folder {
    overflow: hidden;
    text-overflow: ellipsis;
    flex: 0 1 auto;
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
    font-size: 11.5px;
    color: var(--ink-2);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 6px;
  }
</style>
