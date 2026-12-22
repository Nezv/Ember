<script lang="ts">
  // Picks a folder of the PC, from the PC or a phone: goes in and out of folders, projects first.
  import Icon from "@shell/Icon.svelte";
  import { api, type Folder } from "./ipc";
  import { baseName, showError } from "./store.svelte";

  let { start, pick, close }: { start: string; pick: (dir: string) => void; close: () => void } = $props();
  let at = $state("");
  let up = $state<string | null>(null);
  let folders = $state<Folder[]>([]);

  async function go(path: string) {
    try {
      const r = await api.folders(path);
      at = r.path;
      up = r.up;
      folders = r.folders;
    } catch (e) {
      showError(e);
    }
  }
  // Beside the project shown now: where the others usually are.
  $effect(() => void go(start.replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "")));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />
<div class="over" role="presentation" onclick={close}>
  <div class="box" role="dialog" aria-label="Open a folder" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header>
      <button class="tool" title="Up" disabled={up === null} onclick={() => go(up ?? "")}><Icon name="back" size={17} /></button>
      <span class="path" title={at}>{at || "This PC"}</span>
      <button class="tool" title="Close" onclick={close}><Icon name="close" size={16} /></button>
    </header>
    <div class="list">
      {#each folders as f (f.path)}
        <button onclick={() => go(f.path)}><Icon name="folder" size={16} /><span>{f.name}</span>{#if f.project}<small>project</small>{/if}</button>
      {:else}
        <p>No folders in here.</p>
      {/each}
    </div>
    <footer>
      <button class="btn" onclick={close}>Cancel</button>
      <button class="btn primary" disabled={!at} onclick={() => pick(at)}>Open {at ? baseName(at) : ""}</button>
    </footer>
  </div>
</div>

<style>
  .over {
    position: fixed;
    inset: 0;
    z-index: 70;
    background: rgba(0, 0, 0, 0.35);
    display: grid;
    place-items: center;
  }
  .box {
    width: min(460px, 94vw);
    height: min(560px, 82vh);
    display: flex;
    flex-direction: column;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 16px;
    box-shadow: var(--shadow);
    overflow: hidden;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  footer {
    justify-content: flex-end;
    border: none;
    border-top: 1px solid var(--line);
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-2);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 8px 10px;
    text-align: left;
    cursor: pointer;
  }
  .list button:hover {
    background: var(--sunken);
  }
  .list span {
    flex: 1;
  }
  small,
  p {
    color: var(--muted);
  }
  p {
    padding: 8px 10px;
  }
</style>
