<script lang="ts">
  // The desktop's right pane: Quotas or Reports, with the two buttons for them on top (D42).
  import Quotas from "./Quotas.svelte";
  import Reports from "./Reports.svelte";
  import SideButtons from "./SideButtons.svelte";
  import { app, root } from "./store.svelte";
</script>

<div class="ember pane" data-pane={app.side}>
  <div class="bar"><SideButtons /></div>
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
  .bar {
    display: flex;
    gap: 4px;
    flex: none;
    padding: 2px 12px 6px;
  }
  .pane :global(.column) {
    padding: 8px 14px 16px;
  }
</style>
