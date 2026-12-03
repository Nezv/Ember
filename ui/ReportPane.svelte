<script lang="ts">
  // A thread's final report in the left pane, opened from the map: the last `report_result`, as
  // Markdown, with its time; a button opens the thread's chat. × gives the list back.
  import Icon from "@shell/Icon.svelte";
  import type { ThreadInfo } from "./ipc";
  import { threadLine } from "./map";
  import Markdown from "./Markdown.svelte";
  import { ember, openThread, STATUS_TEXT } from "./store.svelte";

  let { thread }: { thread: ThreadInfo } = $props();
  let r = $derived(thread.report);
  let text = $derived(r ? [r.summary, r.details].filter((s) => s && s.trim()).join("\n\n") : "");
  let when = $derived(r ? new Date(r.at).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : "");
</script>

<div class="report">
  <div class="head">
    <span class="title" title={threadLine(thread)}>{threadLine(thread)}</span>
    <button class="tool" title="Back to the threads" onclick={() => (ember.report = null)}><Icon name="close" size={15} /></button>
  </div>
  {#if r}
    <div class="meta"><span class="chip {r.status}">{r.status}</span><span>{when}</span></div>
    <div class="body"><Markdown {text} /></div>
  {:else}
    <div class="meta"><span class="sq {thread.status}"></span><span>{STATUS_TEXT[thread.status] ?? thread.status}</span></div>
    <p class="none">No report yet.</p>
  {/if}
  <div class="foot">
    <button class="btn primary" onclick={() => openThread(thread.id)}><Icon name="threads" size={15} /> Open the chat</button>
  </div>
</div>

<style>
  .report {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 2px 8px 8px 12px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-family: var(--display);
    font-size: 15px;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .head .tool {
    color: var(--muted);
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
    margin: 4px 0 8px;
  }
  .chip {
    border-radius: 4px;
    padding: 0 6px;
    font-size: 11.5px;
    color: #fff;
    background: var(--muted);
  }
  .chip.done {
    background: var(--good);
  }
  .chip.blocked {
    background: var(--warning);
  }
  .chip.failed {
    background: var(--critical);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    font-size: 13px;
    line-height: 1.5;
    color: var(--ink);
    padding-right: 4px;
  }
  .none {
    color: var(--muted);
    font-size: 13px;
    flex: 1;
  }
  .foot {
    padding-top: 10px;
  }
  .foot .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
</style>
