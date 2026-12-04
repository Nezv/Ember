<script lang="ts">
  // What can be done to a thread: from the page's ⋮, a right-click in the list or on a tab.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, settings, type ThreadInfo } from "./ipc";
  import { accountLabel, app, shell, closeTab, openThread, showError } from "./store.svelte";

  let { thread, x, y, onClose }: { thread: ThreadInfo; x: number; y: number; onClose: () => void } = $props();

  let other = $derived(settings()?.accounts.find((a) => a.id !== thread.account));
  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting");

  // Every action takes the thread as the menu opened on it: closing the menu (or a tab) can change
  // which thread the header shows, and the action must not follow it.
  function act(f: (t: ThreadInfo) => Promise<unknown>) {
    const t = thread;
    onClose();
    f(t).catch(showError);
  }

  function rename() {
    const t = thread;
    onClose();
    openThread(t.id);
    app.renaming = t.id;
  }

  async function archive() {
    const t = thread;
    const busy = working;
    onClose();
    if (busy) {
      const ok = await ask(`Thread #${t.number} is working. Archive it anyway? Its session ends; the conversation is kept.`, {
        title: "Archive thread",
        kind: "warning",
      });
      if (!ok) return;
    }
    closeTab(t.id);
    api.archive(t.id, true).catch(showError);
  }

  async function closeThread() {
    const t = thread;
    onClose();
    if (t.status !== "exited") {
      const ok = await ask(`End Thread #${t.number} and remove it from the list? Its conversation stays on disk.`, {
        title: "Close thread",
        kind: "warning",
      });
      if (!ok) return;
    }
    api.close(t.id).catch(showError);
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
    <button onclick={() => act((t) => api.resume(t.id))}>Resume</button>
  {:else}
    {#if thread.busy || thread.status === "running"}
      <button onclick={() => act((t) => api.interrupt(t.id))}>Stop this turn</button>
    {/if}
    <button onclick={() => act((t) => api.stop(t.id))}>End session</button>
  {/if}
  {#if other}
    <button onclick={() => act((t) => api.move(t.id))}>Move to {accountLabel(other.id)}</button>
  {/if}
  <button onclick={() => act((t) => navigator.clipboard.writeText(t.sessionId))}>Copy session id</button>
  <hr />
  {#if thread.archived}
    <button onclick={() => act((t) => api.archive(t.id, false))}>Take out of the archive</button>
  {:else}
    <button onclick={archive}>Archive</button>
  {/if}
  <button class="danger" onclick={closeThread}>Close</button>
</div>
