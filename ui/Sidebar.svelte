<script lang="ts">
  // The left pane (D21): the project on top, the tools under it, then the project's Orchestrator and
  // Evaluator and its threads: what needs you and what works first, the rest from the newest to
  // the oldest, the ended ones with History on.
  import Icon from "@shell/Icon.svelte";
  import { flipTheme } from "@shell/shell.svelte";
  import * as cat from "./catalog";
  import FolderPicker from "./FolderPicker.svelte";
  import type { SeatRole, ThreadInfo } from "./ipc";
  import * as rules from "./projects";
  import { addProject, app, clock, elapsed, keep, listed, modelLabel, newThread, openSeat, openThread, placeLabel, projectName, projects, root, seatOf, shell, showPage, STATUS_TEXT, switchProject } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let shown = $derived(rules.sections(listed(), app.history, app.now));
  let other = $derived(rules.elsewhere(app.threads, root()));
  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let pop = $state<{ kind: "filter" | "project"; x: number; y: number } | null>(null);
  let picking = $state(false);
  const SEATS: [SeatRole, string][] = [["orchestrator", "Orchestrator"], ["evaluator", "Evaluator"]];

  /** What the filter offers: each Claude account, then the other providers. */
  let filters = $derived([
    { id: "all", label: "Everything" },
    ...(cat.provider(app.catalog, "claude")?.accounts ?? []).map((a) => ({ id: a.id, label: a.label })),
    ...app.catalog.providers.filter((p) => p.id !== "claude" && p.found).map((p) => ({ id: p.id, label: p.label })),
  ]);

  function popAt(kind: "filter" | "project", e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    pop = pop?.kind === kind ? null : { kind, x: Math.max(6, r.left), y: r.bottom + 4 };
  }

  function setFilter(id: string) {
    app.filter = id;
    keep("filter", id);
    pop = null;
  }

  function flipHistory() {
    app.history = !app.history;
    keep("history", app.history);
  }

  /** The line under a thread's name: what it does, asks or waits for. */
  function line(t: ThreadInfo): string {
    if (t.status === "limited") {
      const wake = app.wakes.find((w) => w.thread === t.id);
      return wake ? `Usage limit · goes on at ${clock(wake.at)}` : `Usage limit${t.limit?.resetsAt ? ` until ${clock(t.limit.resetsAt)}` : ""}`;
    }
    if (t.doing) return t.doing;
    if (rules.isWorking(t)) return t.background ? `${t.background} in the background` : STATUS_TEXT[t.status];
    if (t.status === "blocked" || t.status === "failed") return t.report?.summary.split("\n")[0] || STATUS_TEXT[t.status];
    return "";
  }

  let press: ReturnType<typeof setTimeout> | undefined;
  /** Held on a phone, right-clicked on the desktop: what can be done to the thread. */
  function hold(e: PointerEvent, t: ThreadInfo) {
    if (e.pointerType !== "touch") return;
    const { clientX: x, clientY: y } = e;
    clearTimeout(press);
    press = setTimeout(() => {
      navigator.vibrate?.(12);
      menu = { x, y, t };
    }, 480);
  }
  const release = () => clearTimeout(press);
</script>

<svelte:window onclick={() => (pop = null)} onkeydown={(e) => e.key === "Escape" && (pop = null)} />

{#snippet marks(c: rules.Counts)}
  {#if c.working}<span class="busy" title="{c.working} working"><span class="sq running"></span>{c.working}</span>{/if}
  {#if c.waiting}<span class="wait" title="{c.waiting} waiting for you">{c.waiting}</span>{/if}
{/snippet}

{#snippet row(t: ThreadInfo, name: string, active: boolean, go: () => void)}
  {@const under = line(t)}
  <button
    class="row"
    class:active
    class:ended={rules.isEnded(t)}
    data-id={t.id}
    aria-pressed={active}
    title="#{t.number} {t.title} · {modelLabel(t.model)}"
    onclick={() => (menu ? null : go())}
    onpointerdown={(e) => hold(e, t)}
    onpointerup={release}
    onpointermove={(e) => Math.abs(e.movementX) + Math.abs(e.movementY) > 6 && release()}
    onpointercancel={release}
    oncontextmenu={(e) => {
      e.preventDefault();
      release();
      menu = { x: e.clientX, y: e.clientY, t };
    }}
  >
    <span class="sq {t.status}"></span>
    <span class="text">
      <span class="name">{name}</span>
      {#if under}<span class="under">{under}</span>{/if}
    </span>
    <span class="meta">
      {#if t.tasks && rules.isWorking(t)}<span class="tag">{t.tasks[0]}/{t.tasks[1]}</span>{:else}<span class="tag">{placeLabel(t)}</span>{/if}
      <span class="when">{elapsed(rules.isWorking(t) ? t.promptAt || t.statusAt : rules.lastAt(t))}</span>
    </span>
  </button>
{/snippet}

<aside class="side">
  <div class="top" data-tauri-drag-region>
    <button class="project-name" title={root()} onclick={(e) => popAt("project", e)}>
      <Icon name="menu" size={15} />
      <span>{projectName(root())}</span>
      <span class="spare">{@render marks(other)}</span>
    </button>
    <button class="tool" title="Settings" onclick={() => (shell.showSettings = true)}><Icon name="gear" size={17} /></button>
  </div>

  <div class="nav">
    <button class="tool new" title="New chat" onclick={newThread} disabled={!app.ready}><Icon name="new-thread" size={18} /></button>
    <button class="tool map" class:on={app.view.page === "map"} title="Map: the project's plan" onclick={() => showPage("map")}><Icon name="map" size={18} /></button>
    <button class="tool reports" class:on={app.view.page === "reports"} title="Reports" onclick={() => showPage("reports")}>
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d="M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6" /></svg>
    </button>
    <button class="tool filter" class:on={app.filter !== "all"} title="Show: {filters.find((f) => f.id === app.filter)?.label ?? 'everything'}" onclick={(e) => popAt("filter", e)}><Icon name="filter" size={18} /></button>
    <button class="tool history" class:on={app.history} aria-pressed={app.history} title={app.history ? "Hide the ended threads" : "History: show the ended threads"} onclick={flipHistory}><Icon name="history" size={18} /></button>
    <button class="tool theme" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={17} /></button>
  </div>

  <div class="list">
    <div class="seats">
      {#each SEATS as [role, name] (role)}
        {@const t = seatOf(role)}
        {@const active = !app.view.page && app.view.seat === role}
        {#if t}{@render row(t, name, active, () => openSeat(role))}
        {:else}
          <button class="row" class:active data-seat={role} aria-pressed={active} onclick={() => openSeat(role)}><span class="sq exited"></span><span class="text"><span class="name">{name}</span></span></button>
        {/if}
      {/each}
    </div>
    {#each shown.sections as s (s.name)}
      <div class="rule" data-section={s.name}>{s.name}{#if s.threads.length > 1}<small>{s.threads.length}</small>{/if}</div>
      {#each s.threads as t (t.id)}{@render row(t, t.title, !app.view.page && app.view.selected === t.id, () => openThread(t.id))}{/each}
    {/each}
    {#if !shown.sections.length}
      <p class="empty">Nothing open here.{#if shown.hidden}<br />{shown.hidden} ended: History shows {shown.hidden === 1 ? "it" : "them"}.{/if}</p>
    {/if}
  </div>
</aside>

{#if menu}
  <ThreadMenu thread={menu.t} x={menu.x} y={menu.y} onClose={() => (menu = null)} />
{/if}

{#if pop?.kind === "filter"}
  <div class="menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    <div class="label">Show the threads of</div>
    {#each filters as f (f.id)}
      <button onclick={() => setFilter(f.id)}><span class="check">{#if app.filter === f.id}<Icon name="check" size={14} />{/if}</span>{f.label}</button>
    {/each}
  </div>
{:else if pop?.kind === "project"}
  <div class="menu projects-menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    <div class="projects">
      {#each projects() as p (p.path)}
        <button title={p.path} onclick={() => ((pop = null), void switchProject(p.path))}>
          <span class="check">{#if rules.norm(p.path) === rules.norm(root())}<Icon name="check" size={14} />{/if}</span>
          <span class="grow">{p.name}</span>
          {@render marks(rules.counts(app.threads, p.path))}
        </button>
      {/each}
    </div>
    <hr />
    <button onclick={() => ((pop = null), (picking = true))}><span class="check"></span>Open another folder…</button>
  </div>
{/if}

{#if picking}
  <FolderPicker start={root()} pick={(dir) => ((picking = false), void addProject(dir))} close={() => (picking = false)} />
{/if}

<style>
  aside {
    width: var(--left);
    flex: none;
    font-size: 12.5px;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border-right: 1px solid var(--line);
    min-height: 0;
  }
  .top {
    height: var(--header);
    display: flex;
    align-items: center;
    padding: 0 6px;
    gap: 2px;
    flex: none;
    border-bottom: 1px solid var(--line);
  }
  .tool {
    color: var(--muted);
  }
  .project-name {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 6px;
    border: none;
    background: none;
    font-family: var(--display);
    font-size: 14px;
    padding: 5px 8px;
    border-radius: 8px;
    cursor: pointer;
    min-width: 0;
  }
  .project-name > span:first-of-type {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .project-name :global(svg) {
    color: var(--muted);
  }
  .project-name:hover {
    background: var(--sunken);
  }
  .spare {
    display: inline-flex;
    justify-content: flex-end;
    gap: 6px;
    font-family: "Segoe UI", system-ui, sans-serif;
  }
  .nav {
    display: flex;
    justify-content: center;
    gap: 6px;
    padding: 6px 0 8px;
    flex: none;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
    min-height: 0;
    padding: 0 8px 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border: none;
    background: none;
    text-align: left;
    padding: 5px 8px;
    border-radius: 8px;
    cursor: pointer;
    color: var(--ink-2);
    -webkit-touch-callout: none;
  }
  .row:hover,
  .row.active {
    background: var(--sunken);
    color: var(--ink);
  }
  .seats .name {
    font-weight: 600;
    color: var(--ink);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name,
  .under {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .under {
    font-size: 11.5px;
    color: var(--muted);
  }
  .meta {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1px;
    font-family: "Segoe UI", system-ui, sans-serif;
    font-size: 10.5px;
    line-height: 1.25;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .tag {
    color: var(--ink-2);
  }
  .ended .name,
  .ended .tag {
    color: var(--muted);
  }
  .rule {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 12px 8px 4px;
    font-size: 11px;
    color: var(--muted);
  }
  .rule::after {
    content: "";
    flex: 1;
    border-top: 1px solid var(--line);
  }
  .empty {
    color: var(--muted);
    font-size: 12px;
    margin: 12px 8px;
    line-height: 1.5;
  }
  .projects {
    max-height: 60vh;
    overflow-y: auto;
  }
  .grow {
    flex: 1;
  }
  .busy {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-2);
  }
  .busy .sq {
    width: 9px;
    height: 9px;
  }
  .wait {
    background: var(--ink);
    color: var(--paper);
    border-radius: 8px;
    font-size: 11px;
    padding: 0 6px;
  }
  @media (max-width: 760px) {
    aside {
      font-size: 14.5px;
      border-right: none;
    }
    .nav {
      justify-content: space-between;
      padding: 8px 14px;
    }
    .nav .tool,
    .top .tool {
      min-width: 40px;
      min-height: 40px;
    }
    .row {
      padding: 9px 10px;
      gap: 12px;
      user-select: none;
    }
    .under {
      font-size: 12.5px;
    }
    .meta {
      font-size: 11.5px;
    }
    .project-name {
      font-size: 16px;
      padding: 8px;
    }
    .list {
      padding-bottom: calc(16px + env(safe-area-inset-bottom));
    }
  }
</style>
