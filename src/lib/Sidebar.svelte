<script lang="ts">
  // The left pane, as a Panel UI mode's page: the mode's name, the project, starting a thread,
  // every thread (newest first), and at the bottom which accounts' threads to show.
  import { ask, open } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import { api, type ThreadInfo } from "./ipc";
  import { accountLabel, app, elapsed, keep, listed, modelLabel, showError, STATUS_TEXT } from "./store.svelte";
  import ThreadMenu from "./ThreadMenu.svelte";

  let { renaming = $bindable(null) }: { renaming: number | null } = $props();

  let accounts = $derived(app.settings?.accounts ?? []);
  let threads = $derived(listed());
  let newOn = $derived(accounts.some((a) => a.id === app.newOn) ? app.newOn : (accounts[0]?.id ?? ""));
  let project = $derived(app.settings?.projectDir ?? null);
  let projectName = $derived(project ? project.split(/[\\/]/).filter(Boolean).pop() : null);

  let menu = $state<{ x: number; y: number; t: ThreadInfo } | null>(null);
  let pick = $state<{ x: number; y: number } | null>(null);
  let renameText = $state("");

  export async function newThread(account = newOn) {
    try {
      const id = await api.newThread(account, app.settings?.projectDir ?? null);
      app.selected = id;
    } catch (e) {
      showError(e);
    }
  }

  function chooseAccount(id: string) {
    app.newOn = id;
    keep("newOn", id);
    pick = null;
  }

  async function pickProject() {
    const dir = await open({ directory: true, defaultPath: project ?? undefined, title: "Project folder" });
    if (typeof dir !== "string" || dir === project) return;
    const ok = await ask(`New threads will start in ${dir}. Threads already running keep their folder.`, {
      title: "Change project",
      kind: "info",
    });
    if (!ok) return;
    try {
      await api.setProject(dir);
      if (app.settings) app.settings.projectDir = dir;
    } catch (e) {
      showError(e);
    }
  }

  function setFilter(id: string) {
    app.filter = id;
    keep("filter", id);
  }

  $effect(() => {
    const t = app.threads.find((t) => t.id === renaming);
    if (t) renameText = t.title;
  });

  function finishRename(t: ThreadInfo, save: boolean) {
    if (save && renameText.trim() && renameText !== t.title) api.rename(t.id, renameText).catch(showError);
    renaming = null;
  }

  function focusInput(el: HTMLInputElement) {
    el.focus();
    el.select();
  }

  function rowTitle(t: ThreadInfo): string {
    const bits = [`Thread #${t.number}: ${t.title}`, `${STATUS_TEXT[t.status]} · ${accountLabel(t.account)}`, t.cwd];
    if (t.report) bits.push(`Report (${t.report.status}): ${t.report.summary}`);
    return bits.join("\n");
  }
</script>

<aside class="side">
  <h1>Claude</h1>
  <p class="about">Threads on {accounts.map((a) => a.label).join(" and ")}. Start one here, or from a Master chat with the tandem skill.</p>

  <button class="project" title={project ?? "Choose the project folder"} onclick={pickProject}>
    <Icon name="folder" size={16} />
    <span>{projectName ?? "Choose a project…"}</span>
  </button>

  <div class="new">
    <button class="btn start" onclick={() => newThread()}>
      <Icon name="plus" size={15} /> New thread
    </button>
    <button
      class="btn on"
      title="The account new threads start on"
      onclick={(e) => {
        e.stopPropagation();
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        pick = pick ? null : { x: r.left, y: r.bottom + 4 };
      }}
    >
      {accountLabel(newOn)}
      <Icon name="chevron" size={14} />
    </button>
  </div>

  <div class="group">Threads</div>
  <div class="list">
    {#each threads as t (t.id)}
      <div
        class="row"
        class:active={app.selected === t.id}
        role="tab"
        tabindex="0"
        aria-selected={app.selected === t.id}
        title={rowTitle(t)}
        onclick={() => (app.selected = t.id)}
        onkeydown={(e) => e.key === "Enter" && (app.selected = t.id)}
        oncontextmenu={(e) => {
          e.preventDefault();
          menu = { x: e.clientX, y: e.clientY, t };
        }}
      >
        <span class="dot {t.status}"></span>
        <span class="name">
          {#if renaming === t.id}
            <input
              class="field"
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
            <span class="title"><span class="num">#{t.number}</span> {t.title}</span>
            <span class="meta">
              <span>{STATUS_TEXT[t.status]}</span>
              <span class="acc {t.account === accounts[0]?.id ? 'first' : 'second'}">{accountLabel(t.account)}</span>
              <span class="model">{modelLabel(t.model)}</span>
              {#if t.usage?.window}<span class="pct" class:warn={t.usage.context / t.usage.window > 0.8} title="Context used">{Math.round((t.usage.context / t.usage.window) * 100)}%</span>{/if}
              <span class="time">{elapsed(t.statusAt)}</span>
            </span>
          {/if}
        </span>
      </div>
    {:else}
      <p class="empty">No threads{app.filter === "all" ? "" : ` on ${accountLabel(app.filter)}`} yet.</p>
    {/each}
  </div>

  <div class="filter" role="radiogroup" aria-label="Show threads of">
    {#each [{ id: "all", label: "All" }, ...accounts] as a (a.id)}
      <button role="radio" aria-checked={app.filter === a.id} class:on={app.filter === a.id} onclick={() => setFilter(a.id)}>{a.label}</button>
    {/each}
  </div>
</aside>

<svelte:window onclick={() => (pick = null)} />

{#if menu}
  {@const t = menu.t}
  <ThreadMenu thread={t} x={menu.x} y={menu.y} onClose={() => (menu = null)} onRename={() => (renaming = t.id)} />
{/if}

{#if pick}
  <div class="menu" style="left:{pick.x}px; top:{pick.y}px" role="menu" tabindex="-1">
    <div class="label">New threads start on</div>
    {#each accounts as a (a.id)}
      <button onclick={() => chooseAccount(a.id)}>
        <span class="check">{#if a.id === newOn}<Icon name="check" size={14} />{/if}</span>
        {a.label}
      </button>
    {/each}
  </div>
{/if}

<style>
  .side {
    width: 280px;
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border-right: 1px solid var(--line);
    min-height: 0;
    padding: 14px 10px 10px;
  }
  h1 {
    font-family: var(--display);
    font-weight: 400;
    font-size: 20px;
    margin: 4px 8px 8px;
  }
  .about {
    margin: 0 8px 12px;
    color: var(--muted);
    font-size: 12.5px;
    line-height: 1.5;
  }
  .project {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 2px 10px;
    padding: 6px 8px;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--ink-2);
    cursor: pointer;
    text-align: left;
  }
  .project span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .project:hover {
    background: var(--sunken);
    color: var(--ink);
  }
  .new {
    display: flex;
    gap: 6px;
    margin: 0 6px 14px;
  }
  .new .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .start {
    flex: 1;
    justify-content: center;
  }
  .on {
    color: var(--ink-2);
  }
  .group {
    color: var(--muted);
    font-size: 12px;
    padding: 2px 8px 6px;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 8px;
    cursor: pointer;
    outline: none;
  }
  .row:hover {
    background: var(--sunken);
  }
  .row.active {
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--line);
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
  }
  .num {
    color: var(--muted);
  }
  .meta {
    font-size: 11.5px;
    color: var(--muted);
    display: flex;
    gap: 6px;
    align-items: center;
    white-space: nowrap;
  }
  .acc {
    border-radius: 4px;
    padding: 0 5px;
    font-size: 10.5px;
  }
  .acc.first {
    background: var(--accent-tint);
    color: var(--accent-ink);
  }
  .acc.second {
    background: var(--sunken);
    color: var(--ink-2);
  }
  .model,
  .pct {
    font-variant-numeric: tabular-nums;
  }
  .pct.warn {
    color: var(--warning);
  }
  .time {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  .row input {
    width: 100%;
    padding: 1px 5px;
  }
  .empty {
    color: var(--muted);
    font-size: 12.5px;
    margin: 4px 8px;
  }
  /* As Panel UI's arrangement switch at the bottom of the left pane. */
  .filter {
    display: flex;
    gap: 2px;
    margin-top: 8px;
    padding: 3px;
    border-radius: 8px;
    background: var(--sunken);
  }
  .filter button {
    flex: 1;
    border: none;
    background: none;
    color: var(--ink-2);
    padding: 5px 0;
    border-radius: 6px;
    cursor: pointer;
  }
  .filter button.on {
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
  }
</style>
