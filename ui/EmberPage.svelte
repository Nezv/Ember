<script lang="ts">
  // Ember's page: the header, then the chat that is open, the project's Orchestrator or Evaluator, a
  // new chat, the map or the reports. (No tab strip: the list opens threads.)
  import ChatView from "./ChatView.svelte";
  import MapView from "./MapView.svelte";
  import NewChat from "./NewChat.svelte";
  import Reports from "./Reports.svelte";
  import Sent from "./Sent.svelte";
  import { app, current, root } from "./store.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let thread = $derived(current());
</script>

<ViewHeader {thread} />
{#if !app.ready}
  <span></span>
{:else if app.view.page === "map"}
  <MapView />
{:else if app.view.page === "reports"}
  {#key root()}<Reports />{/key}
{:else if thread}
  <ChatView {thread} />
{:else}
  {#key `${app.view.seat} ${root()}`}<NewChat role={app.view.seat ?? undefined} />{/key}
{/if}

{#if app.sent !== null}
  <Sent id={app.sent} close={() => (app.sent = null)} />
{/if}
