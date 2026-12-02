<script lang="ts">
  // What can be done to a thread: from its title in the top bar, or a right-click in the list.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type ThreadInfo } from "./ipc";
  import { accountLabel, app, showError } from "./store.svelte";

  let { thread, x, y, onClose, onRename }: { thread: ThreadInfo; x: number; y: number; onClose: () => void; onRename: () => void } =
    $props();

  let other = $derived(app.settings?.accounts.find((a) => a.id !== thread.account));

  function act(f: () => Promise<unknown>) {
    onClose();
    f().catch(showError);
  }

  async function closeThread() {
    onClose();
    if (thread.status !== "exited") {
      const ok = await ask(`End Thread #${thread.number} and remove it from the list? Its conversation stays on disk.`, {
        title: "Close thread",
        kind: "warning",
      });
      if (!ok) return;
    }
    api.close(thread.id).catch(showError);
  }
</script>

<svelte:window onclick={onClose} onkeydown={(e) => e.key === "Escape" && onClose()} />

<div
  class="menu"
  style="left:{Math.min(x, window.innerWidth - 220)}px; top:{Math.min(y, window.innerHeight - 230)}px"
  role="menu"
  tabindex="-1"
  onclick={(e) => e.stopPropagation()}
  onkeydown={() => {}}
>
  <button onclick={() => (onClose(), onRename())}>Rename</button>
  {#if thread.status === "exited"}
    <button onclick={() => act(() => api.resume(thread.id))}>Resume</button>
  {:else}
    {#if thread.busy || thread.status === "running"}
      <button onclick={() => act(() => api.interrupt(thread.id))}>Stop this turn</button>
    {/if}
    <button onclick={() => act(() => api.stop(thread.id))}>End session</button>
  {/if}
  {#if other}
    <button onclick={() => act(() => api.move(thread.id))}>Move to {accountLabel(other.id)}</button>
  {/if}
  <button onclick={() => act(() => navigator.clipboard.writeText(thread.sessionId))}>Copy session id</button>
  <hr />
  <button class="danger" onclick={closeThread}>Close</button>
</div>
