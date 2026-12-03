<script lang="ts">
  // The window has no Windows frame: minimise, maximise and close are drawn here, at the right
  // end of the top row, as Obsidian does.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    const check = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    check();
    const off = win.onResized(check);
    return () => {
      off.then((f) => f());
    };
  });
</script>

<div class="controls">
  <button title="Minimise" onclick={() => win.minimize()}><Icon name="win-min" size={16} stroke={1.1} /></button>
  <button title={maximized ? "Restore" : "Maximise"} onclick={() => win.toggleMaximize()}>
    <Icon name={maximized ? "win-restore" : "win-max"} size={16} stroke={1.1} />
  </button>
  <button class="close" title="Close" onclick={() => win.close()}><Icon name="win-close" size={16} stroke={1.1} /></button>
</div>

<style>
  .controls {
    display: flex;
    height: var(--header);
    flex: none;
  }
  button {
    width: 46px;
    height: 100%;
    display: grid;
    place-items: center;
    border: none;
    background: transparent;
    color: var(--ink-2);
    cursor: default;
  }
  button:hover {
    background: var(--sunken);
    color: var(--ink);
  }
  .close:hover {
    background: #e81123;
    color: #fff;
  }
</style>
