<script lang="ts">
  // The project's name, and behind it the others: switching, its map, opening another folder. At the top
  // of the desktop's left pane and in the phone's header.
  import Icon from "@shell/Icon.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import * as rules from "./projects";
  import { addProject, app, open, projectName, projects, root, shell, switchProject } from "./store.svelte";

  let at = $state<{ x: number; y: number } | null>(null);
  let picking = $state(false);
  let away = $derived(rules.elsewhere(app.threads, root()));
  const said = (c: rules.Counts) => [c.working && `${c.working} working`, c.waiting && `${c.waiting} waiting for you`].filter(Boolean).join(" · ");

  function show(e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    at = at ? null : { x: r.left, y: r.bottom + 4 };
  }
</script>

<svelte:window onclick={() => (at = null)} onkeydown={(e) => e.key === "Escape" && (at = null)} />

<button class="project" class:big={shell.narrow} title="{root()}{said(away) ? `\nOther projects: ${said(away)}` : ''}" aria-haspopup="menu" onclick={show}>
  <span class="name title">{projectName(root())}</span><Icon name="updown" size={shell.narrow ? 18 : 15} />
  {#if away.waiting || away.working}<span class="away" class:asks={!!away.waiting}>{away.waiting || away.working}</span>{/if}
</button>

{#if at}
  <div class="menu projects" style="left:{at.x}px; top:{at.y}px" role="menu" tabindex="-1">
    {#each projects() as p (p.path)}
      {@const n = said(rules.counts(app.threads, p.path))}
      <button title={p.path} onclick={() => ((at = null), void switchProject(p.path))}>
        <span class="check">{#if rules.norm(p.path) === rules.norm(root())}<Icon name="check" size={14} />{/if}</span><span class="name">{p.name}</span>{#if n}<small>{n}</small>{/if}
      </button>
    {/each}
    <hr />
    <button onclick={() => ((at = null), open({ kind: "map" }))}><span class="check"><Icon name="map" size={14} /></span>Map of {projectName(root())}</button>
    <button onclick={() => ((at = null), (picking = true))}><span class="check"><Icon name="folder" size={14} /></span>Open another folder…</button>
  </div>
{/if}
{#if picking}<FolderPicker start={root()} pick={(dir) => ((picking = false), void addProject(dir))} close={() => (picking = false)} />{/if}

<style>
  .project {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 6px 8px;
    font: 700 var(--f14-5)/1.2 var(--sans);
    text-align: left;
    cursor: pointer;
  }
  .project:hover {
    background: var(--sunken);
  }
  .big {
    padding: 6px 4px;
    font: 700 var(--f23)/1.2 "Noto Serif", var(--display);
    letter-spacing: -0.02em;
  }
  .big:hover {
    background: none;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .away {
    font: 700 10.5px/1 var(--sans);
    letter-spacing: 0;
    background: var(--sunken);
    color: var(--ink-2);
    border-radius: 9px;
    padding: 4px 7px;
  }
  .away.asks {
    background: var(--ink);
    color: var(--paper);
  }
  .projects {
    min-width: 230px;
    max-height: 70vh;
    overflow-y: auto;
    font-family: var(--sans);
  }
  small {
    margin-left: auto;
    padding-left: 14px;
    color: var(--muted);
    font-size: 11px;
  }
</style>
