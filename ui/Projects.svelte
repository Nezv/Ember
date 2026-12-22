<script lang="ts">
  // Android's Projects page: one flat list; a tap goes to that project's Orchestrator.
  import FolderPicker from "./FolderPicker.svelte";
  import * as rules from "./projects";
  import { addProject, app, open, projects, root, switchProject } from "./store.svelte";

  let picking = $state(false);
</script>

<div class="scroll">
  <div class="column">
    <div class="bar">
      <span class="section">{projects().length} projects</span>
      <button class="pill" onclick={() => open({ kind: "map" })}>Map</button>
      <button class="pill" onclick={() => (picking = true)}>Open folder…</button>
    </div>
    {#each projects() as p (p.path)}
      {@const here = rules.norm(p.path) === rules.norm(root())}
      {@const c = rules.counts(app.threads, p.path)}
      <button class="project" class:here title={p.path} onclick={() => void switchProject(p.path)}>
        <span class="name">{here ? "●  " : ""}{p.name}</span>
        {#if c.working || c.waiting}<small>{[c.working && `${c.working} working`, c.waiting && `${c.waiting} waiting for you`].filter(Boolean).join(" · ")}</small>{/if}
        <span class="go">›</span>
      </button>
      <hr class="line" />
    {/each}
  </div>
</div>
{#if picking}<FolderPicker start={root()} pick={(dir) => ((picking = false), void addProject(dir))} close={() => (picking = false)} />{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 2px 8px;
  }
  .section {
    flex: 1;
  }
  .project {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border: none;
    background: none;
    text-align: left;
    padding: 15px 12px;
    font: 500 16px/1.3 var(--sans);
    cursor: pointer;
  }
  .project:hover {
    background: var(--panel);
  }
  .here {
    font-weight: 700;
  }
  .name {
    flex: 1;
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small,
  .go {
    color: var(--muted);
    font-weight: 500;
    font-size: 11.5px;
  }
  .go {
    font-size: 20px;
  }
</style>
