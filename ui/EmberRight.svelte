<script lang="ts">
  // Ember's right pane: the quotas, as on their page.
  import Quotas from "./Quotas.svelte";
</script>

<div class="pane"><Quotas /></div>

<style>
  .pane {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 6px 16px 40px;
  }
</style>
