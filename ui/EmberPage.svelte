<script lang="ts">
  // Ember's page: the tabs, the page header and the open thread's chat (or the empty page).
  import BurstIcon from "./BurstIcon.svelte";
  import ChatView from "./ChatView.svelte";
  import { untrack } from "svelte";
  import { settings } from "./ipc";
  import NewThreadDialog from "./NewThreadDialog.svelte";
  import { app, ember, fixSelection, newThread } from "./store.svelte";
  import TabBar from "./TabBar.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let current = $derived(app.threads.find((t) => t.id === app.view.selected));

  // The project can change anywhere the settings can: the view follows it.
  $effect(() => {
    settings()?.projectDir;
    untrack(fixSelection);
  });
</script>

{#if ember.picking}<NewThreadDialog />{/if}
<TabBar />
<ViewHeader thread={current} />
{#if current}
  <ChatView thread={current} />
{:else}
  <div class="empty">
    <BurstIcon size={48} />
    <h2>No thread open</h2>
    <button class="btn primary" onclick={() => newThread()} disabled={!app.ready}>New thread</button>
  </div>
{/if}

<style>
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    padding: 24px;
  }
  .empty h2 {
    font-family: var(--display);
    font-weight: 400;
    font-size: 22px;
    color: var(--ink);
    margin: 8px 0 10px;
  }
</style>
