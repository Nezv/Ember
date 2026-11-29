<script lang="ts">
  // One account's thread list: its Master pinned on top, then threads in spawn order. A row is a
  // tab. Collapses to a rail of status dots.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type Account, type ThreadInfo } from "./ipc";
  import { app, elapsed, keep, showError, STATUS_TEXT, threadsOf } from "./store.svelte";

  let { account, mirrored }: { account: Account; mirrored: boolean } = $props();

  let threads = $derived(threadsOf(account.id));
  let master = $derived(threads.find((t) => t.role === "master"));
  let others = $derived(threads.filter((t) => t.role !== "master"));
  let collapsed = $derived(!!app.collapsed[account.id]);
  let other = $derived(app.settings?.accounts.find((a) => a.id !== account.id));

  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let renaming = $state<number | null>(null);
  let renameText = $state("");

  function toggle() {
    app.collapsed[account.id] = !collapsed;
    keep("collapsed", app.collapsed);
  }

  function select(t: ThreadInfo) {
    app.selected[account.id] = t.id;
  }

  async function closeThread(t: ThreadInfo) {
    if (t.status !== "exited") {
      const ok = await ask(`End ${t.role === "master" ? "the Master" : `Thread #${t.number}`} and remove it from the list? Its conversation stays on disk.`, {
        title: "Close thread",
        kind: "warning",
      });
      if (!ok) return;
    }
    api.close(t.id).catch(showError);
  }

  async function newThread() {
    try {
      const id = await api.newThread(account.id, app.settings?.projectDir ?? null);
      app.selected[account.id] = id;
    } catch (e) {
      showError(e);
    }
  }

  function openMenu(e: MouseEvent, t: ThreadInfo) {
    e.preventDefault();
    menu = { x: Math.min(e.clientX, window.innerWidth - 200), y: Math.min(e.clientY, window.innerHeight - 190), t };
  }

  function act(f: () => Promise<unknown>) {
    menu = null;
    f().catch(showError);
  }

  function startRename(t: ThreadInfo) {
    menu = null;
    renaming = t.id;
    renameText = t.title;
  }

  function finishRename(t: ThreadInfo, save: boolean) {
    if (save && renameText.trim() && renameText !== t.title) api.rename(t.id, renameText).catch(showError);
    renaming = null;
  }

  function focusInput(el: HTMLInputElement) {
    el.focus();
    el.select();
  }

  function rowTitle(t: ThreadInfo): string {
    const bits = [`${t.role === "master" ? "Master" : `Thread #${t.number}`}: ${t.title}`, STATUS_TEXT[t.status], t.cwd];
    if (t.report) bits.push(`Report (${t.report.status}): ${t.report.summary}`);
    return bits.join("\n");
  }
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(e) => e.key === "Escape" && (menu = null)} />

<aside class="sidebar" class:collapsed class:mirrored>
  <header>
    {#if !collapsed}
      <span class="account">{account.label}</span>
    {/if}
    <button class="icon" title={collapsed ? "Expand" : "Collapse"} onclick={toggle}>
      {#if collapsed === mirrored}‹{:else}›{/if}
    </button>
  </header>

  {#snippet row(t: ThreadInfo)}
    <div
      class="row"
      class:active={app.selected[account.id] === t.id}
      class:master={t.role === "master"}
      role="tab"
      tabindex="0"
      aria-selected={app.selected[account.id] === t.id}
      title={rowTitle(t)}
      onclick={() => select(t)}
      onkeydown={(e) => e.key === "Enter" && select(t)}
      oncontextmenu={(e) => openMenu(e, t)}
    >
      <span class="dot {t.status}"></span>
      {#if !collapsed}
        <span class="name">
          {#if renaming === t.id}
            <input
              bind:value={renameText}
              use:focusInput
              onclick={(e) => e.stopPropagation()}
              onkeydown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") finishRename(t, true);
                if (e.key === "Escape") finishRename(t, false);
              }}
              onblur={() => finishRename(t, true)}
            />
          {:else}
            <span class="title">
              {#if t.role === "master"}<b>Master</b>{:else}<span class="num">#{t.number}</span> {t.title}{/if}
            </span>
            <span class="meta">
              {STATUS_TEXT[t.status]}
              {#if t.origin}<span class="badge">from {t.origin}</span>{/if}
              <span class="time">{elapsed(t.startedAt)}</span>
            </span>
          {/if}
        </span>
        <button class="close" title="Close" onclick={(e) => (e.stopPropagation(), closeThread(t))}>×</button>
      {/if}
    </div>
  {/snippet}

  <div class="list">
    {#if master}
      {@render row(master)}
      <div class="divider"></div>
    {/if}
    {#each others as t (t.id)}
      {@render row(t)}
    {/each}
  </div>

  <button class="new" title="New thread on {account.label}" onclick={newThread}>
    {#if collapsed}+{:else}+ New thread{/if}
  </button>
</aside>

{#if menu}
  {@const t = menu.t}
  <div class="menu" style="left:{menu.x}px; top:{menu.y}px" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <button onclick={() => startRename(t)}>Rename</button>
    {#if t.status === "exited"}
      <button onclick={() => act(() => api.resume(t.id))}>Resume</button>
    {:else}
      <button onclick={() => act(() => api.stop(t.id))}>Stop</button>
    {/if}
    {#if other}
      <button onclick={() => act(() => api.move(t.id))}>Move to {other.label}</button>
    {/if}
    <button onclick={() => act(() => navigator.clipboard.writeText(t.sessionId))}>Copy session id</button>
    <hr />
    <button class="danger" onclick={() => ((menu = null), closeThread(t))}>Close</button>
  </div>
{/if}

<style>
  .sidebar {
    width: 230px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--side);
    border-right: 1px solid var(--line);
    min-height: 0;
    transition: width 0.12s ease;
  }
  .sidebar.mirrored {
    border-right: none;
    border-left: 1px solid var(--line);
  }
  .sidebar.collapsed {
    width: 44px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 8px 6px 12px;
    gap: 6px;
  }
  .mirrored header {
    flex-direction: row-reverse;
    padding: 8px 12px 6px 8px;
  }
  .collapsed header {
    justify-content: center;
    padding: 8px 0 6px;
  }
  .account {
    font-weight: 600;
    font-size: 12px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding: 0 6px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 6px 8px;
    border-radius: 6px;
    cursor: pointer;
    color: var(--text);
    outline: none;
  }
  .collapsed .row {
    justify-content: center;
    padding: 9px 0;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.active {
    background: var(--active);
  }
  .row:focus-visible {
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .name {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .title {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 13px;
  }
  .num {
    color: var(--muted);
  }
  .meta {
    font-size: 11px;
    color: var(--muted);
    display: flex;
    gap: 6px;
    align-items: center;
    white-space: nowrap;
  }
  .time {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  .badge {
    background: var(--badge);
    color: var(--badge-text);
    border-radius: 4px;
    padding: 0 5px;
    font-size: 10px;
  }
  input {
    width: 100%;
    font: inherit;
    font-size: 13px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--accent);
    border-radius: 4px;
    padding: 1px 4px;
  }
  .close {
    visibility: hidden;
    border: none;
    background: none;
    color: var(--muted);
    font-size: 16px;
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
  }
  .row:hover .close {
    visibility: visible;
  }
  .close:hover {
    color: var(--text);
  }
  .divider {
    height: 1px;
    background: var(--line);
    margin: 6px 4px;
  }
  .new {
    margin: 8px;
    padding: 7px;
    border: 1px dashed var(--line-strong);
    border-radius: 6px;
    background: none;
    color: var(--muted);
    cursor: pointer;
    font: inherit;
    font-size: 12px;
  }
  .new:hover {
    color: var(--text);
    border-color: var(--accent);
  }
  .icon {
    border: none;
    background: none;
    color: var(--muted);
    cursor: pointer;
    font-size: 16px;
    padding: 0 4px;
    border-radius: 4px;
  }
  .icon:hover {
    color: var(--text);
    background: var(--hover);
  }

  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex: none;
    background: var(--st-idle);
  }
  .dot.starting {
    background: var(--st-starting);
  }
  .dot.running {
    background: var(--st-running);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .dot.attention {
    background: var(--st-attention);
    animation: pulse 0.8s ease-in-out infinite;
  }
  .dot.done {
    background: var(--st-done);
  }
  .dot.blocked {
    background: var(--st-blocked);
  }
  .dot.failed {
    background: var(--st-failed);
  }
  .dot.limited {
    background: var(--st-limited);
  }
  .dot.exited {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--st-idle);
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }

  .menu {
    position: fixed;
    z-index: 50;
    min-width: 180px;
    background: var(--panel);
    border: 1px solid var(--line-strong);
    border-radius: 8px;
    box-shadow: var(--shadow);
    padding: 4px;
    display: flex;
    flex-direction: column;
  }
  .menu button {
    text-align: left;
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    padding: 6px 10px;
    border-radius: 5px;
    cursor: pointer;
  }
  .menu button:hover {
    background: var(--hover);
  }
  .menu .danger {
    color: var(--st-failed);
  }
  .menu hr {
    border: none;
    border-top: 1px solid var(--line);
    margin: 4px 2px;
  }
</style>
