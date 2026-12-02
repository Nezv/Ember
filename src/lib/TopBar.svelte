<script lang="ts">
  // Panel UI's top bar: the ☰ menu and the left pane's button, the mode switch (one mode: Claude),
  // the shown thread's name with its menu, and the side pane's button on the right.
  import ClaudeIcon from "./ClaudeIcon.svelte";
  import ConfigBar from "./ConfigBar.svelte";
  import Icon from "./Icon.svelte";
  import type { ThreadInfo } from "./ipc";
  import { accountLabel, app, keep } from "./store.svelte";
  import { resolve, type ThemeChoice } from "./theme";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { thread, onSettings, onRename }: { thread: ThreadInfo | undefined; onSettings: () => void; onRename: () => void } = $props();

  let main = $state<{ x: number; y: number } | null>(null);
  let threadMenu = $state<{ x: number; y: number } | null>(null);

  function below(e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return { x: r.left, y: r.bottom + 4 };
  }

  function setTheme(id: ThemeChoice) {
    app.themeChoice = id;
    app.theme = resolve(id);
    keep("theme", id);
    main = null;
  }

  function toggle(which: "leftOpen" | "rightOpen") {
    app[which] = !app[which];
    keep(which, app[which]);
  }
</script>

<header class="bar">
  <button class="tool" title="Menu" onclick={(e) => (main = main ? null : below(e))}><Icon name="menu" /></button>
  <button class="tool" class:on={app.leftOpen} title="Show or hide the left pane (Ctrl+B)" onclick={() => toggle("leftOpen")}>
    <Icon name="left" />
  </button>

  <div class="modes" role="tablist" aria-label="Mode">
    <button class="mode on" role="tab" aria-selected="true" title="Claude (Ctrl+1)"><ClaudeIcon size={21} /></button>
  </div>

  {#if thread}
    <button class="title" onclick={(e) => (threadMenu = threadMenu ? null : below(e))}>
      <span class="t">Thread #{thread.number} · {thread.title}</span>
      <span class="acc">{accountLabel(thread.account)}</span>
      <Icon name="chevron" size={16} />
    </button>
  {:else}
    <span class="title idle">No thread</span>
  {/if}

  <span class="grow"></span>
  <ConfigBar {thread} />
  <button class="tool" class:on={app.rightOpen} title="Show or hide the side pane" onclick={() => toggle("rightOpen")}>
    <Icon name="right" />
  </button>
</header>

<svelte:window onclick={() => (main = null)} onkeydown={(e) => e.key === "Escape" && (main = null)} />

{#if main}
  <div class="menu" style="left:{main.x}px; top:{main.y}px" role="menu" tabindex="-1">
    <div class="label">Theme</div>
    {#each [{ id: "light", label: "Light" }, { id: "dark", label: "Dark" }, { id: "system", label: "Same as Windows" }] as t (t.id)}
      <button onclick={() => setTheme(t.id as ThemeChoice)}>
        <span class="check">{#if app.themeChoice === t.id}<Icon name="check" size={14} />{/if}</span>
        {t.label}
      </button>
    {/each}
    <hr />
    <button onclick={() => ((main = null), onSettings())}><span class="check"></span>Settings…</button>
  </div>
{/if}

{#if threadMenu && thread}
  <ThreadMenu {thread} x={threadMenu.x} y={threadMenu.y} onClose={() => (threadMenu = null)} {onRename} />
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 48px;
    padding: 0 8px;
    background: var(--paper);
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .modes {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    margin: 0 6px 0 4px;
    border-radius: 9px;
    background: var(--sunken);
  }
  .mode {
    display: grid;
    place-items: center;
    width: 38px;
    height: 30px;
    border: none;
    border-radius: 7px;
    background: transparent;
    cursor: default;
  }
  .mode.on {
    background: var(--paper);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
  }
  .title {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: none;
    color: var(--ink);
    font-size: 14px;
    padding: 4px 8px;
    border-radius: 6px;
    cursor: pointer;
    min-width: 0;
    max-width: 55vw;
  }
  .title:hover {
    background: var(--sunken);
  }
  .title.idle {
    color: var(--muted);
    cursor: default;
  }
  .t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acc {
    font-size: 11px;
    color: var(--ink-2);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 6px;
  }
  .grow {
    flex: 1;
  }
</style>
