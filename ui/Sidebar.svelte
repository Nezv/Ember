<script lang="ts">
  // The left pane, as Obsidian's file explorer: the pane's tabs (threads, search), its tool row
  // (new thread, account filter, History), the current project's threads as one flat list (the
  // ended ones only with History on, after the others), and at the bottom the project switcher
  // (Obsidian's vault switcher) and settings.
  import { open } from "@tauri-apps/plugin-dialog";
  import Icon from "@shell/Icon.svelte";
  import { api, settings, type ThreadInfo } from "./ipc";
  import * as rules from "./projects";
  import { accountLabel, app, baseName, ember, fixSelection, keep, listed, newThread, openThread, projectName, projects, root, showError } from "./store.svelte";
  import { shell, flipTheme } from "@shell/shell.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";
  import ReportPane from "./ReportPane.svelte";


  let accounts = $derived(settings()?.accounts ?? []);
  let shown = $derived(rules.flat(listed(), app.history));
  let project = $derived(settings()?.projectDir ?? null);
  let name = $derived(project ? projectName(project) : null);
  let away = $derived(rules.elsewhere(app.threads, root()));
  /** A thread's final report, opened from the map: it takes the list's place until closed. */
  let reported = $derived(ember.report === null ? undefined : app.threads.find((t) => t.id === ember.report));

  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let pop = $state<{ kind: "filter" | "project"; x: number; y: number } | null>(null);

  /** The word under a thread's square. */
  const SHORT: Record<string, string> = {
    starting: "starting",
    running: "working",
    idle: "ready",
    attention: "needs you",
    done: "done",
    blocked: "blocked",
    failed: "failed",
    limited: "limit",
    exited: "ended",
  };

  /** When a limited thread's limit resets. */
  function limitText(t: ThreadInfo): string | undefined {
    if (t.status !== "limited" || !t.limit) return undefined;
    const at = t.limit.resetsAt ?? t.limit.seenAt + 5 * 3600 * 1000;
    const time = new Date(at).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" });
    return `Usage limit: resets ${time}${t.limit.resetsAt ? "" : " (about)"}`;
  }

  function popAt(kind: "filter" | "project", e: MouseEvent, up = false) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    pop = pop?.kind === kind ? null : { kind, x: r.left, y: up ? r.top - 6 : r.bottom + 4 };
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

  async function switchProject(dir: string) {
    pop = null;
    if (project && rules.norm(dir) === rules.norm(project)) return;
    try {
      // The view moves first, so the list the core sends back lands in the new project.
      const s = settings();
      if (s) s.projectDir = dir;
      fixSelection();
      await api.setProject(dir);
    } catch (e) {
      showError(e);
    }
  }

  async function addProject() {
    pop = null;
    const dir = await open({ directory: true, defaultPath: project ?? undefined, title: "Open a project folder" });
    const s = settings();
    if (typeof dir !== "string" || !s) return;
    if (!(s.projects ?? []).some((p) => rules.norm(p.path) === rules.norm(dir))) {
      s.projects = [...(s.projects ?? []), { name: baseName(dir), path: dir }];
      await api.saveSettings($state.snapshot(s)).catch(showError);
    }
    await switchProject(dir);
  }


  /** The search field takes the keys as it opens (a click on Search leaves the focus on the button). */
  function focus(el: HTMLInputElement) {
    el.focus();
  }
</script>

{#snippet marks(c: rules.Counts)}
  {#if c.working}<span class="busy" title="{c.working} working"><span class="sq running"></span>{c.working}</span>{/if}
  {#if c.waiting}<span class="wait" title="{c.waiting} waiting for you">{c.waiting}</span>{/if}
{/snippet}

<svelte:window onclick={() => (pop = null)} onkeydown={(e) => e.key === "Escape" && (pop = null)} />

{#snippet row(t: ThreadInfo)}
  <div
    class="row"
    class:active={!app.view.map && app.view.selected === t.id}
    class:ended={rules.isEnded(t)}
    data-id={t.id}
    role="tab"
    tabindex="0"
    aria-selected={app.view.selected === t.id}
    title="Thread #{t.number} · {t.title}"
    onclick={() => openThread(t.id)}
    onkeydown={(e) => e.key === "Enter" && openThread(t.id)}
    oncontextmenu={(e) => {
      e.preventDefault();
      menu = { x: e.clientX, y: e.clientY, t };
    }}
  >
    <span class="state" title={limitText(t)}><span class="sq {t.status}"></span><span class="word">{t.archived ? "archived" : SHORT[t.status]}</span></span>
    <span class="name">{t.title}</span>
    <span class="acc" class:first={t.account === accounts[0]?.id}>{accountLabel(t.account)}</span>
  </div>
{/snippet}

<aside class="side">
  <div class="top" data-tauri-drag-region>
    <button class="tool" class:on={!app.searching} title="Threads" onclick={() => ((app.searching = false), (app.query = ""))}><Icon name="threads" size={18} /></button>
    <button class="tool" class:on={app.searching} title="Search threads" onclick={() => (app.searching = !app.searching)}><Icon name="search" size={18} /></button>
  </div>

  <div class="nav">
    <button class="tool new" title="New thread (Ctrl+N)" onclick={() => newThread()} disabled={!app.ready}><Icon name="new-thread" size={18} /></button>
    <button class="tool" class:on={app.filter !== "all"} title="Show the threads of: {app.filter === 'all' ? 'every account' : accountLabel(app.filter)}" onclick={(e) => popAt("filter", e)}>
      <Icon name="filter" size={18} />
    </button>
    <button class="tool history" class:on={app.history} aria-pressed={app.history} title={app.history ? "Hide the ended threads" : "History: show the ended threads"} onclick={flipHistory}>
      <Icon name="history" size={18} />
    </button>
  </div>

  {#if app.searching}
    <input class="field search" placeholder="Search threads…" bind:value={app.query} use:focus onkeydown={(e) => e.key === "Escape" && ((app.query = ""), (app.searching = false))} />
  {/if}

  {#if reported}
    <ReportPane thread={reported} />
  {:else}
  <div class="list">
    {#each shown.live as t (t.id)}{@render row(t)}{/each}
    {#if !shown.live.length && !shown.ended.length}
      <p class="empty">
        {app.query ? "No thread by that name." : "No threads here yet."}
        {#if shown.hidden}<br />{shown.hidden} ended: History shows {shown.hidden === 1 ? "it" : "them"}.{/if}
      </p>
    {/if}
    {#if shown.ended.length}
      <div class="rule">Ended</div>
      {#each shown.ended as t (t.id)}{@render row(t)}{/each}
    {/if}
  </div>
  {/if}

  <div class="bottom">
    <button class="project" title={project ?? "Choose a project"} onclick={(e) => popAt("project", e, true)}>
      <Icon name="updown" size={15} />
      <span>{name ?? "Choose a project"}</span>
    </button>
    {#if away.working || away.waiting}
      <button class="away" title="In the other projects: {away.working} working, {away.waiting} waiting for you" onclick={(e) => popAt("project", e, true)}>
        {@render marks(away)}
      </button>
    {/if}
    <span class="grow"></span>
    <button class="tool" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={17} /></button>
    <button class="tool" title="Settings" onclick={() => (shell.showSettings = true)}><Icon name="gear" size={17} /></button>
  </div>
</aside>

{#if menu}
  <ThreadMenu thread={menu.t} x={menu.x} y={menu.y} onClose={() => (menu = null)} />
{/if}

{#if pop?.kind === "filter"}
  <div class="menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    <div class="label">Show the threads of</div>
    {#each [{ id: "all", label: "Every account" }, ...accounts] as a (a.id)}
      <button onclick={() => setFilter(a.id)}>
        <span class="check">{#if app.filter === a.id}<Icon name="check" size={14} />{/if}</span>
        {a.label}
      </button>
    {/each}
  </div>
{:else if pop?.kind === "project"}
  <div class="menu up" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    <div class="label">Projects</div>
    <div class="projects">
      {#each projects() as p (p.path)}
        <button title={p.path} onclick={() => switchProject(p.path)}>
          <span class="check">{#if rules.norm(p.path) === rules.norm(root())}<Icon name="check" size={14} />{/if}</span>
          <span class="grow">{p.name}</span>
          {@render marks(rules.counts(app.threads, p.path))}
        </button>
      {/each}
    </div>
    <hr />
    <button onclick={addProject}><span class="check"></span>Open another folder…</button>
  </div>
{/if}

<style>
  .side {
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
    gap: 4px;
    padding: 0 10px;
    flex: none;
  }
  .nav {
    display: flex;
    justify-content: center;
    gap: 6px;
    padding: 6px 0 10px;
    flex: none;
  }
  .tool {
    color: var(--muted);
  }
  .search {
    margin: 0 10px 8px;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    padding: 0 8px 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 8px 3px 6px;
    border-radius: 6px;
    cursor: default;
    outline: none;
    color: var(--ink-2);
  }
  .row:hover {
    background: var(--sunken);
    color: var(--ink);
  }
  .row.active {
    background: var(--sunken);
    color: var(--ink);
  }
  .row:focus-visible {
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .state {
    width: 40px;
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }
  .word {
    font-family: "Segoe UI", system-ui, sans-serif;
    font-size: 9.5px;
    line-height: 1;
    color: var(--muted);
    white-space: nowrap;
  }
  .name {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acc {
    flex: none;
    border-radius: 4px;
    padding: 0 5px;
    font-size: 10.5px;
    background: var(--line);
    color: var(--ink-2);
  }
  .acc.first {
    background: var(--accent-tint);
    color: var(--accent-ink);
  }
  .row.ended .name {
    color: var(--muted);
  }
  .rule {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 6px 4px;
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
    margin: 4px 12px;
  }
  .bottom {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 46px;
    padding: 0 8px 0 10px;
    border-top: 1px solid var(--line);
    flex: none;
  }
  .project {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    border: none;
    background: none;
    color: var(--ink);
    padding: 4px 8px;
    border-radius: 6px;
    cursor: default;
  }
  .project :global(svg) {
    color: var(--muted);
    flex: none;
  }
  .project span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .project:hover {
    background: var(--sunken);
  }
  .grow {
    flex: 1;
  }
  .menu.up {
    transform: translateY(-100%);
    min-width: 230px;
  }
  .projects {
    max-height: 60vh;
    overflow-y: auto;
  }
  .away {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
    border: none;
    background: none;
    padding: 3px 4px;
    border-radius: 6px;
    cursor: default;
  }
  .away:hover {
    background: var(--sunken);
  }
  .busy {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-2);
  }
  .wait {
    background: var(--warning);
    color: #fff;
    border-radius: 8px;
    font-size: 11px;
    padding: 0 6px;
  }
</style>
