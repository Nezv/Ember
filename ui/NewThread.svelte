<script lang="ts">
  // Android's New Thread: what it runs on, the first message, Start. Nothing else to fill in.
  import Composer from "./Composer.svelte";
  import Pickers from "./Pickers.svelte";
  import { choose, newSetup, root, startChat } from "./store.svelte";

  let setup = $derived(newSetup());
</script>

<div class="scroll new-thread"><div class="column"><Pickers {setup} change={choose} /></div></div>
<Composer id="new:chat:{root().toLowerCase()}" placeholder="First message…" send={(text, images) => startChat(setup, text, images)} focus />
