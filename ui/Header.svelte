<script lang="ts">
  // The page's top line. On a phone: the project (its name opens the others) or the page's name, the theme
  // and the gear; in a chat only Back, its name and its menu, so the name has room. On the desktop, the
  // window's bar: the name, the chat's menu, and the two buttons that open the right pane on Quotas or on
  // Reports (pressed again they close it).
  import Icon from "@shell/Icon.svelte";
  import { flipTheme } from "@shell/shell.svelte";
  import WindowControls from "@shell/WindowControls.svelte";
  import { untrack } from "svelte";
  import Glyph from "./Glyph.svelte";
  import { api } from "./ipc";
  import { top } from "./nav";
  import ProjectButton from "./ProjectButton.svelte";
  import { idsOf, isSeat, nameOf } from "./projects";
  import { app, current, goBack, shell, showError, showSide, STATUS_TEXT, unreadReports, type Side } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  const PAGE = { chats: "Orchestrator", evaluator: "Evaluator", reports: "Reports", usage: "Quotas" };
  const SIDES: { id: Side; label: string }[] = [{ id: "usage", label: "Quotas" }, { id: "reports", label: "Reports" }];
  let over = $derived(top(app.nav));
  let thread = $derived(current());
  let title = $derived(
    !over ? PAGE[app.nav.page]
    : over.kind === "thread" ? (thread ? nameOf(thread) : "Thread")
    : over.kind === "report" ? over.title
    : over.kind === "division" ? (app.reports.divisions.find((d) => d.tag === over.id)?.name ?? "Report")
    : { new: "New Thread", map: "Map", orchestrator: "Orchestrator" }[over.kind],
  );
  /** Only what isn't plain to see in the chat itself. */
  let stands = $derived(thread && ["blocked", "failed", "limited"].includes(thread.status) ? STATUS_TEXT[thread.status] : "");
  let width = $state(1000);
  let news = $derived(unreadReports());
  let menu = $state<{ x: number; y: number } | null>(null);
  let text = $state("");
  let editing = $derived(!!thread && app.renaming === thread.id);
  // Once, as the field opens: the thread is a new object at every step it takes, and what is typed stays.
  $effect(() => {
    if (editing) text = untrack(() => (thread ? nameOf(thread) : ""));
  });
  function finish(save: boolean) {
    // Esc closes the field, and closing it blurs it: that blur must not save.
    if (!editing) return;
    // The plan's ids it was started under stay in front, unseen, unless others are typed.
    if (save && thread && text.trim() && text !== nameOf(thread)) api.rename(thread.id, (idsOf(text) ? "" : idsOf(thread.title)) + text).catch(showError);
    app.renaming = null;
  }
  const focus = (el: HTMLInputElement) => (el.focus(), el.select());
</script>

<header class="head" class:wide={!shell.narrow} class:over={!!over} data-tauri-drag-region bind:clientWidth={width}>
  {#if over}<button class="back" title="Back" onclick={goBack}><Icon name="back" size={shell.narrow ? 22 : 16} stroke={1.9} /></button>{/if}
  {#if shell.narrow && !over && app.nav.page === "chats"}
    <ProjectButton />
  {:else}
    <div class="words" data-tauri-drag-region>
      {#if editing && thread}
        <input class="field" bind:value={text} use:focus onkeydown={(e) => (e.key === "Enter" ? finish(true) : e.key === "Escape" && finish(false))} onblur={() => finish(true)} />
      {:else}
        <span class="title" role="textbox" tabindex="-1" ondblclick={() => thread && !isSeat(thread) && (app.renaming = thread.id)}>{title}</span>
        {#if stands}<span class="stands">{stands}</span>{/if}
      {/if}
    </div>
  {/if}
  {#if thread}
    <button class="round" title="More" onclick={(e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); menu = menu ? null : { x: r.right - 210, y: r.bottom + 4 }; }}><Icon name="dots" size={18} /></button>
  {/if}
  {#if !shell.narrow}
    <span class="grow" data-tauri-drag-region></span>
    {#each SIDES as s (s.id)}
      {@const on = shell.rightOpen && app.side === s.id}
      <button class="side" class:on data-side={s.id} aria-pressed={on} title={on ? `Hide ${s.label}` : s.label} onclick={() => showSide(s.id)}><Glyph name={s.id} size={18} />{#if width > 560}{s.label}{/if}{#if s.id === "reports" && news}<i class="news" title="Something unread"></i>{/if}</button>
    {/each}
    {#if !shell.rightOpen && !shell.remote}<WindowControls />{/if}
  {:else if !over}
    <button class="round theme" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={21} /></button>
    <button class="round gear" title="Accounts and programs" onclick={() => (shell.showSettings = true)}><Icon name="gear" size={21} /></button>
  {/if}
</header>
{#if menu && thread}<ThreadMenu {thread} x={menu.x} y={menu.y} onClose={() => (menu = null)} />{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 58px;
    padding: 8px 10px 8px 14px;
    flex: none;
  }
  .back {
    border: none;
    background: none;
    padding: 10px;
    margin-left: -8px;
    cursor: pointer;
    display: grid;
  }
  .words {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 0 4px;
  }
  .title {
    font: 700 var(--f23)/1.2 "Noto Serif", var(--display);
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    outline: none;
  }
  .over .title {
    font: 700 var(--f17)/1.3 var(--sans);
    letter-spacing: 0;
  }
  .stands {
    flex: none;
    font-size: var(--f12);
    color: var(--muted);
  }
  .round {
    flex: none;
    width: 42px;
    height: 42px;
    border: none;
    border-radius: 50%;
    background: none;
    color: var(--ink-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .round:hover {
    background: var(--sunken);
  }
  .wide {
    height: var(--header);
    min-height: 0;
    padding: 0 8px 0 16px;
    gap: 4px;
  }
  .wide .back {
    padding: 6px;
  }
  .wide .words {
    flex: 0 1 auto;
  }
  .wide .title {
    font: 700 var(--f14)/1.3 var(--sans);
    letter-spacing: 0;
  }
  .wide .round {
    width: 28px;
    height: 28px;
    border-radius: 6px;
  }
  .grow {
    flex: 1;
    align-self: stretch;
  }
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
  .wide :global(.controls) {
    margin-right: -8px;
  }
</style>
