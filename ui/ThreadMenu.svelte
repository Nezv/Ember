<script lang="ts">
  // What can be done to a thread: from the page's ⋮, a right-click in the list or on a tab.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, settings, type ThreadInfo } from "./ipc";
  import { accountLabel, app, shell, closeTab, openThread, showError } from "./store.svelte";

  let { thread, x, y, onClose }: { thread: ThreadInfo; x: number; y: number; onClose: () => void } = $props();

  let other = $derived(settings()?.accounts.find((a) => a.id !== thread.account));
  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting");

  function act(f: () => Promise<unknown>) {
    onClose();
    f().catch(showError);
  }

  function rename() {
    onClose();
    openThread(thread.id);
    app.renaming = thread.id;
  }

  async function archive() {
    onClose();
    if (working) {
      const ok = await ask(`Thread #${thread.number} is working. Archive it anyway? Its session ends; the conversation is kept.`, {
        title: "Archive thread",
        kind: "warning",
      });
      if (!ok) return;
    }
    closeTab(thread.id);
    api.archive(thread.id, true).catch(showError);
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
  style="left:{Math.max(4, Math.min(x, window.innerWidth - 220))}px; top:{Math.min(y, window.innerHeight - 260)}px"
  role="menu"
  tabindex="-1"
  onclick={(e) => e.stopPropagation()}
  onkeydown={() => {}}
>
  <button onclick={rename}>Rename</button>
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
  {#if thread.archived}
    <button onclick={() => act(() => api.archive(thread.id, false))}>Take out of the archive</button>
  {:else}
    <button onclick={archive}>Archive</button>
  {/if}
  <button class="danger" onclick={closeThread}>Close</button>
</div>
