<script lang="ts">
  // A new thread: the greeting and the message box, with what it runs on in the box; in the middle on the
  // desktop, the box at the bottom on a phone.
  import Composer from "./Composer.svelte";
  import Greeting from "./Greeting.svelte";
  import { choose, newSetup, root, shell, startChat } from "./store.svelte";

  let setup = $derived(newSetup());
  const send = (text: string, images: any[]) => startChat(setup, text, images);
</script>

<section class="new-thread" class:centre={!shell.narrow} class:phone={shell.narrow}>
  <div class="hello"><Greeting /></div>
  <Composer id="new:chat:{root().toLowerCase()}" placeholder="First message…" {send} {setup} change={choose} focus />
</section>

<style>
  .phone {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .phone .hello {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    display: grid;
    place-items: center;
    padding: 0 20px;
  }
</style>
