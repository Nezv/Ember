<script lang="ts">
  // One report, with its pictures; a thread's own can be opened or put up for evaluation.
  import { api } from "./ipc";
  import Markdown from "./Markdown.svelte";
  import { awaitEvaluation, openThread, root, showError } from "./store.svelte";

  let { id }: { id: string } = $props();
  let report = $state<{ text: string; folder: string } | null>(null);
  let thread = $derived(id.startsWith("thread:") ? Number(id.slice(7)) : null);
  $effect(() => {
    api.report(root(), id).then((r) => (report = r)).catch(showError);
  });
</script>

<div class="scroll">
  <div class="column">
    {#if thread !== null}
      <div class="bar"><button class="pill" onclick={() => openThread(thread!)}>Open Thread ↗</button><button class="pill strong" onclick={() => awaitEvaluation(thread!)}>Evaluate…</button></div>
    {/if}
    {#if report}<Markdown text={report.text} folder={report.folder} />{/if}
  </div>
</div>

<style>
  .bar {
    display: flex;
    gap: 8px;
    padding-bottom: 12px;
  }
</style>
