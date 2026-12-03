<script lang="ts">
  // Ember's words in the status line: how many threads, how many working, how many wait for you.
  import * as rules from "./projects";
  import { app, ember, mine, root } from "./store.svelte";

  // This project's, as everywhere; the others show on the project switcher.
  let here = $derived(rules.counts(app.threads, root()));
  let total = $derived(mine().filter((t) => !t.archived).length);
</script>

<span title={ember.port ? `The front door a Master chat uses: port ${ember.port} (${ember.dataDir}\external.json)` : ""}>{total} threads</span>
{#if here.working}<span>{here.working} working</span>{/if}
{#if here.waiting}<span class="warn">{here.waiting} waiting for you</span>{/if}

<style>
  .warn {
    color: var(--warning);
  }
</style>
