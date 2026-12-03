<script lang="ts">
  // Ember's tool in the ribbon, under the shell's: a new thread.
  import Icon from "../../shell/Icon.svelte";
  import { app, newThread } from "./store.svelte";
</script>

<button class="tool" title="New thread (Ctrl+N)" onclick={() => newThread()} disabled={!app.ready}><Icon name="new-thread" size={18} /></button>
