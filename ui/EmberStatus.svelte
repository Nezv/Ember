<script lang="ts">
  // Ember's words in the status line: how many threads, how many working, how many wait for you.
  import { app, ember } from "./store.svelte";

  let working = $derived(app.threads.filter((t) => t.busy || t.status === "running").length);
  let waiting = $derived(app.threads.filter((t) => !t.archived && ["attention", "blocked", "limited"].includes(t.status)).length);
</script>

<span title={ember.port ? `The front door a Master chat uses: port ${ember.port} (${ember.dataDir}\external.json)` : ""}>{app.threads.filter((t) => !t.archived).length} threads</span>
{#if working}<span>{working} working</span>{/if}
{#if waiting}<span class="warn">{waiting} waiting for you</span>{/if}

<style>
  .warn {
    color: var(--warning);
  }
</style>
