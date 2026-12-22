<script lang="ts">
  // The desktop's left pane: the threads, always beside the page. (A phone has no side panes.)
  import ThreadList from "./ThreadList.svelte";
</script>

<aside class="side"><ThreadList dense /></aside>

<style>
  .side {
    width: var(--left);
    flex: none;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 10px;
    background: var(--panel);
    border-right: 1px solid var(--line);
  }
  .side :global(.row:hover),
  .side :global(.row.active) {
    background: var(--sunken);
  }
</style>
