<script lang="ts">
  // What can be done to a thread: from the page's ⋮ or a right-click in the list.
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, settings, type ThreadInfo } from "./ipc";
  import { isSeat } from "./projects";
  import { accountLabel, app, awaitEvaluation, forgetThread, open, openThread, showError } from "./store.svelte";

  let { thread, x, y, onClose }: { thread: ThreadInfo; x: number; y: number; onClose: () => void } = $props();

  let other = $derived(thread.account ? settings()?.accounts.find((a) => a.id !== thread.account) : undefined);
  let seat = $derived(isSeat(thread));
  /** The section of the reports it works on. */
  let section = $derived.by(() => {
    const d = app.reports.divisions.find((d) => thread.section?.startsWith(d.tag));
    const s = d?.sections.find((s) => thread.section === `${d.tag} ${s.tag}`);
    return d && s ? { d, s } : null;
  });
  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting");

  // Every action takes the thread as the menu opened on it: closing the menu can change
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
      const ok = await ask(`#${t.number} is working. Put it away anyway? Its session ends; the conversation is kept.`, {
        title: "Archive",
        kind: "warning",
      });
      if (!ok) return;
    }
    forgetThread(t.id);
    api.archive(t.id, true).catch(showError);
  }

  async function closeThread() {
    const t = thread;
    onClose();
    if (t.status !== "exited") {
      const ok = await ask(`End Thread #${t.number} and remove it from the list? Its conversation stays on disk.`, {
        title: "Remove thread",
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
  style="left:{Math.max(4, Math.min(x, window.innerWidth - 220))}px; top:{Math.min(y, window.innerHeight - 300)}px"
  role="menu"
  tabindex="-1"
  onclick={(e) => e.stopPropagation()}
  onkeydown={() => {}}
>
  {#if !seat}<button onclick={rename}>Rename</button>{/if}
  {#if thread.busy || thread.status === "running"}
    <button onclick={() => act((t) => api.interrupt(t.id))}>Stop this turn</button>
  {/if}
  {#if thread.status !== "exited"}
    <button onclick={() => act((t) => api.stop(t.id))}>End session</button>
  {/if}
  {#if other}
    <button onclick={() => act((t) => api.move(t.id))}>Move to {accountLabel(other.id)}</button>
  {/if}
  {#if !seat}<button onclick={() => (awaitEvaluation(thread.id), onClose())}>Evaluate…</button>{/if}
  {#if section}<button onclick={() => (open({ kind: "division", id: section!.d.tag, at: section!.s.tag }), onClose())}>Report: {section.s.name}</button>{/if}
  <button onclick={() => ((app.sent = thread.id), onClose())}>What was sent</button>
  <button onclick={() => act((t) => navigator.clipboard.writeText(t.sessionId))}>Copy session id</button>
  <hr />
  {#if seat && !thread.archived}
    <button onclick={archive}>Start afresh</button>
  {:else if thread.archived}
    <button onclick={() => act((t) => api.archive(t.id, false))}>Take out of the archive</button>
  {:else}
    <button onclick={archive}>Archive</button>
  {/if}
  {#if !seat || thread.archived}<button class="danger" onclick={closeThread}>Remove from the list</button>{/if}
</div>
