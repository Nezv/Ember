<script lang="ts">
  // The desktop's right pane: Quotas or Reports, whichever button of the header opened it. Its name stands
  // in the window's own row, beside the window's buttons.
  import Quotas from "./Quotas.svelte";
  import Reports from "./Reports.svelte";
  import { app, root } from "./store.svelte";
</script>

<div class="ember pane" data-pane={app.side}>
  <h2>{app.side === "usage" ? "Quotas" : "Reports"}</h2>
  {#if app.side === "usage"}<div class="scroll"><div class="column"><Quotas /></div></div>{:else}{#key root()}<Reports />{/key}{/if}
</div>

<style>
  .pane {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    font-family: var(--sans);
  }
  h2 {
    margin: calc(-1 * var(--header)) 0 0;
    height: var(--header);
    padding: 0 16px;
    flex: none;
    font: 700 var(--f14)/var(--header) var(--sans);
    /* The row under it still drags the window. */
    pointer-events: none;
  }
  .pane :global(.column) {
    padding: 8px 14px 16px;
  }
</style>
