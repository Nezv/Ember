<script lang="ts">
  // Ember's page: the page header and the open thread's chat, the project's map, or a new
  // chat page when no thread is open. (No tab strip: the list and the map open threads.)
  import Station from "./Station.svelte";
  import ChatView from "./ChatView.svelte";
  import MapView from "./MapView.svelte";
  import NewChat from "./NewChat.svelte";
  import { untrack } from "svelte";
  import { settings } from "./ipc";
  import { app, fixSelection, root } from "./store.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let current = $derived(app.threads.find((t) => t.id === app.view.selected));

  // The project can change anywhere the settings can: the view follows it.
  $effect(() => {
    settings()?.projectDir;
    untrack(fixSelection);
  });
</script>

<ViewHeader thread={app.seat || app.view.map ? undefined : current} />
{#if app.seat}
  {#key app.seat + root()}<Station project={root()} role={app.seat} />{/key}
{:else if current && !app.view.map}
  <ChatView thread={current} />
{:else if app.ready && app.view.map}
  <MapView />
{:else if app.ready}
  <NewChat />
{/if}
