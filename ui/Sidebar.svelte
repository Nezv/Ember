<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Icon from "@shell/Icon.svelte";
  import { api, settings, type ThreadInfo } from "./ipc";
  import * as rules from "./projects";
  import { accountLabel, app, baseName, fixSelection, keep, listed, newThread, openThread, projectName, projects, root, showChat, showError, showMap } from "./store.svelte";
  import { shell, flipTheme } from "@shell/shell.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  $effect(() => {
    let live = true;
    const check = () => api.station<{ok:boolean}>("/health",{}).then(() => {if(live) app.connected=true;}).catch(() => {if(live) app.connected=false;});
    check();
    const timer=setInterval(check,15000);
    return () => {live=false; clearInterval(timer);};
  });

  let accounts = $derived(settings()?.accounts ?? []);
  const seats = ["Orchestration", "Evaluator"] as const;
  let leads = $derived(seats.flatMap(title => {
    const lead = app.threads.find(t => !t.archived && t.title === title && rules.norm(t.project) === rules.norm(root()));
    return lead ? [lead] : [];
  }));
  let shown = $derived(rules.flat(listed().filter(t => !leads.includes(t)), app.history));

  async function visit(t: ThreadInfo) {
    if (rules.norm(t.project) !== rules.norm(root())) await switchProject(t.project);
    openThread(t.id);
  }
  let project = $derived(settings()?.projectDir ?? null);
  let name = $derived(project ? projectName(project) : null);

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

  function popAt(kind: "filter" | "project", e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    pop = pop?.kind === kind ? null : { kind, x: r.left, y: r.bottom + 4 };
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
    app.seat = "Orchestration";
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
</script>

{#snippet marks(c: rules.Counts)}
  {#if c.working}<span class="busy" title="{c.working} working"><span class="sq running"></span>{c.working}</span>{/if}
  {#if c.waiting}<span class="wait" title="{c.waiting} waiting for you">{c.waiting}</span>{/if}
{/snippet}

<svelte:window onclick={() => (pop = null)} onkeydown={(e) => e.key === "Escape" && (pop = null)} />

{#snippet row(t: ThreadInfo)}
  <div
    class="row"
    class:active={!app.seat && !app.view.map && app.view.selected === t.id}
    class:ended={rules.isEnded(t)}
    data-id={t.id}
    role="button"
    tabindex="0"
    aria-pressed={app.view.selected === t.id}
    title="Thread #{t.number} · {t.title}"
    onclick={() => visit(t)}
    onkeydown={(e) => e.key === "Enter" && visit(t)}
    oncontextmenu={(e) => {
      e.preventDefault();
      menu = { x: e.clientX, y: e.clientY, t };
    }}
  >
    <span class="state" title={limitText(t)}><span class="sq {t.status}"></span><span class="word">{t.archived ? "archived" : SHORT[t.status]}</span></span>
    <span class="name">{leads.includes(t) && t.title === "Orchestration" ? "Orchestrator" : t.title}</span>
    <span class="acc" class:first={t.account === accounts[0]?.id}>{accountLabel(t.account)}</span>
  </div>
{/snippet}

<aside class="side">
  <div class="top" data-tauri-drag-region>
    <button class="project-name" title={project ?? "Choose a project"} onclick={(e) => popAt("project", e)}>
      <span>{name ?? "Choose a project"}</span>
      <svg aria-hidden="true" width="14" height="14" viewBox="0 0 16 16"><path d="m4 6 4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
    </button>
    <button class="tool" title="Settings" onclick={() => (shell.showSettings = true)}><Icon name="gear" size={17} /></button>
  </div>

  <div class="nav">
    <button class="tool threads" class:on={!app.view.map} aria-pressed={!app.view.map} title="Threads: the chat page" onclick={() => showChat()}>
      <Icon name="threads" size={18} />
    </button>
    <button class="tool new" title="New thread" onclick={() => newThread()} disabled={!app.ready}><Icon name="new-thread" size={18} /></button>
    <button class="tool map" class:on={app.view.map} aria-pressed={app.view.map} title="Map: the project map" onclick={() => showMap()}>
      <!-- Inline, as the old Map tab drew it: the "map" icon only exists in newer Shell builds;
           in an older one Icon falls back to a square. -->
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path d="M9 4L3 6v14l6-2 6 2 6-2V4l-6 2-6-2zM9 4v14M15 6v14" /></svg>
    </button>
    <button class="tool filter" class:on={app.filter !== "all"} title="Show the threads of: {app.filter === 'all' ? 'every account' : accountLabel(app.filter)}" onclick={(e) => popAt("filter", e)}>
      <Icon name="filter" size={18} />
    </button>
    <button class="tool history" class:on={app.history} aria-pressed={app.history} title={app.history ? "Hide the ended threads" : "History: show the ended threads"} onclick={flipHistory}>
      <Icon name="history" size={18} />
    </button>
    <button class="tool theme" title={shell.theme === "dark" ? "Light theme" : "Dark theme"} onclick={flipTheme}><Icon name={shell.theme === "dark" ? "sun" : "moon"} size={17} /></button>
  </div>

  <div class="leads">
    <button class="lead" class:selected={!!app.seat} onclick={() => app.seat="Orchestration"}>
      <span class="lamp" class:online={app.connected}></span>Orchestrator
    </button>
    <div class="rule">Threads</div>
  </div>
  <div class="list">
    {#each shown.live as t (t.id)}{@render row(t)}{/each}
    {#if !shown.live.length && !shown.ended.length}
      <p class="empty">
        No threads here yet.
        {#if shown.hidden}<br />{shown.hidden} ended: History shows {shown.hidden === 1 ? "it" : "them"}.{/if}
      </p>
    {/if}
    {#if shown.ended.length}
      <div class="rule">Ended</div>
      {#each shown.ended as t (t.id)}{@render row(t)}{/each}
    {/if}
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
  <div class="menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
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
    display: grid;
    grid-template-columns: 28px 1fr 28px;
    align-items: center;
    padding: 0 6px;
    flex: none;
    border-bottom: 1px solid var(--line);
  }
  .top .tool {
    color: var(--muted);
  }
  .project-name {
    grid-column: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: none;
    background: none;
    color: var(--ink);
    font: inherit;
    font-family: var(--display);
    font-size: 14px;
    text-align: center;
    padding: 4px 8px;
    border-radius: 6px;
    cursor: default;
    min-width: 0;
  }
  .project-name svg { flex: none; }
  .project-name span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .project-name:hover {
    background: var(--sunken);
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
  .leads { flex: none; padding: 0 8px; }
  .lead { display:flex; width:100%; align-items:center; gap:16px; color:var(--ink-2); font:600 13px var(--sans,system-ui); padding:10px 12px; border-radius:7px; }
  .lead:hover,.lead.selected { background:var(--sunken); color:var(--ink); }
  .lamp { width:14px; height:14px; border-radius:5px; background:var(--muted); }
  .lamp.online { background:#25b761; }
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
  .projects {
    max-height: 60vh;
    overflow-y: auto;
  }
  .busy {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-2);
  }
  .wait {
    background: var(--ink);
    color: var(--paper);
    border-radius: 8px;
    font-size: 11px;
    padding: 0 6px;
  }
</style>
