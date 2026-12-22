<script lang="ts">
  // Android's header: Back when something is open on top, the mark, the title over a small line, the
  // chat's menu, the theme's switch and the gear. On the desktop it is the window's bar too.
  import Icon from "@shell/Icon.svelte";
  import { flipTheme } from "@shell/shell.svelte";
  import WindowControls from "@shell/WindowControls.svelte";
  import { api } from "./ipc";
  import { top } from "./nav";
  import { isSeat } from "./projects";
  import { app, current, goBack, open, projectName, root, shell, showError, toggle } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  const PAGE = { chat: "", projects: "Projects", reports: "Reports", usage: "Quotas" };
  let over = $derived(top(app.nav));
  let thread = $derived(current());
  let title = $derived(
    !over ? PAGE[app.nav.page] || projectName(root())
    : over.kind === "thread" ? (thread?.title ?? "Thread")
    : over.kind === "report" ? over.title
    : { new: "New Thread", map: "Map", config: "Configuration" }[over.kind],
  );
  let menu = $state<{ x: number; y: number } | null>(null);
  let text = $state("");
  let editing = $derived(!!thread && app.renaming === thread.id);
  $effect(() => {
    if (editing && thread) text = thread.title;
  });
  function finish(save: boolean) {
    // Esc closes the field, and closing it blurs it: that blur must not save.
    if (!editing) return;
    if (save && thread && text.trim() && text !== thread.title) api.rename(thread.id, text).catch(showError);
    app.renaming = null;
  }
  const focus = (el: HTMLInputElement) => (el.focus(), el.select());
</script>

<header class="head" data-tauri-drag-region>
  {#if over}<button class="back" title="Back" onclick={goBack}><Icon name="back" size={20} stroke={2} /></button>{/if}
  <span class="mark" data-tauri-drag-region>
    <svg viewBox="0 0 84 84" width="38" height="38" fill="none" stroke="currentColor" stroke-width="4.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path transform="translate(-12 -12)" d="M39,30 H69 Q79,30 79,40 V68 Q79,78 69,78 H39 Q29,78 29,68 V40 Q29,30 39,30 Z M41,45 L50,54 L41,63 M57,63 H67" /></svg>
  </span>
  <div class="words" data-tauri-drag-region>
    {#if editing && thread}
      <input class="field" bind:value={text} use:focus onkeydown={(e) => (e.key === "Enter" ? finish(true) : e.key === "Escape" && finish(false))} onblur={() => finish(true)} />
    {:else}
      <span class="title" role="textbox" tabindex="-1" ondblclick={() => thread && !isSeat(thread) && (app.renaming = thread.id)}>{title}</span>
    {/if}
    <span class="sub">{shell.remote ? "REMOTE ACCESS" : "DESKTOP"}</span>
  </div>
  {#if thread}
    <button class="round" title="More" onclick={(e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); menu = menu ? null : { x: r.right - 210, y: r.bottom + 4 }; }}><Icon name="dots" size={18} /></button>
  {/if}
  <button class="round theme" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={20} /></button>
  {#if over?.kind !== "config"}<button class="round gear" title="Configuration" onclick={() => open({ kind: "config" })}><Icon name="gear" size={20} /></button>{/if}
  {#if !shell.narrow}
    <button class="tool" class:on={shell.rightOpen} title="Show or hide the quotas pane" onclick={() => toggle("rightOpen")}><Icon name="right" size={18} /></button>
    {#if !shell.rightOpen && !shell.remote}<WindowControls />{/if}
  {/if}
</header>
{#if menu && thread}<ThreadMenu {thread} x={menu.x} y={menu.y} onClose={() => (menu = null)} />{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    flex: none;
  }
  .back {
    border: none;
    background: none;
    padding: 8px 4px;
    margin-left: -6px;
    cursor: pointer;
    display: grid;
  }
  .mark {
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 11px;
    background: var(--ink);
    color: var(--paper);
    display: grid;
    place-items: center;
  }
  .words {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 0 3px;
  }
  .title {
    font: 700 21px/1.2 "Noto Serif", Georgia, serif;
    letter-spacing: -0.025em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    outline: none;
  }
  .sub {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.2em;
    color: var(--muted);
    margin-top: 2px;
  }
  .round {
    flex: none;
    width: 42px;
    height: 42px;
    border: none;
    border-radius: 50%;
    background: var(--panel);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .round:hover {
    background: var(--sunken);
  }
</style>
