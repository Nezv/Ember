<script lang="ts">
  // The Orchestrator before its first message, with Android's starters: one is sent at once, the others
  // begin the message. On the desktop the message box is in the middle.
  import Composer from "./Composer.svelte";
  import Greeting from "./Greeting.svelte";
  import { chooseSeat, root, seatSetup, shell, showError, startChat } from "./store.svelte";

  const STARTERS: [string, string, boolean][] = [["Plan a feature", "Help me plan ", false], ["Active threads", "Check active threads and summarize their status.", true], ["Dispatch split", "Split this task across parallel workers: ", false]];
  let setup = $derived(seatSetup("orchestrator"));
  let composer: Composer;
  const send = (t: string, images: any[] = []) => startChat(setup, t, images, "orchestrator");
</script>

<section class="seat" class:centre={!shell.narrow} data-role="orchestrator">
  <div class="words">
    <Greeting />
    <p>Plan tasks, coordinate workers, or ask for a Dispatch Card.</p>
  </div>
  <div class="starters">
    {#each STARTERS as [label, words, now] (label)}
      <button class="pill" onclick={() => (now ? send(words).catch(showError) : composer.begin(words))}>{label}</button>
    {/each}
  </div>
  <div class="box"><Composer bind:this={composer} id="new:orchestrator:{root().toLowerCase()}" placeholder="Message Orchestrator…" {send} {setup} change={(s) => chooseSeat("orchestrator", s)} focus /></div>
</section>

<style>
  .seat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .words,
  .starters {
    padding: 0 22px;
    text-align: center;
  }
  .words {
    padding-top: 12vh;
  }
  .words :global(h1) {
    margin-bottom: 0;
  }
  p {
    margin: 9px 0 17px;
    font-size: var(--f13-5);
    color: var(--muted);
  }
  .starters {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-flow: row wrap;
    justify-content: center;
    align-content: flex-start;
    gap: 7px;
  }
  /* The desktop: the box right under the words, the starters under it. */
  .centre .words {
    padding-top: 0;
  }
  .centre .starters {
    order: 1;
    flex: none;
    padding-top: 8px;
  }
</style>
