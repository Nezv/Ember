<script lang="ts">
  // A new chat, or the project's Orchestrator or Evaluator before its first message: the message
  // box with what it will run on, nothing else to fill in.
  import BurstIcon from "./BurstIcon.svelte";
  import Composer from "./Composer.svelte";
  import type { SeatRole } from "./ipc";
  import { choose, newSetup, projectName, root, startChat } from "./store.svelte";

  let { role = undefined }: { role?: SeatRole } = $props();
  let setup = $derived(newSetup());
  const ABOUT: Record<SeatRole, string> = {
    orchestrator: "The project's main chat. It does small work itself, and proposes workers on a card you run.",
    evaluator: "Checks what workers did: reads the changes, runs the tests, gives a verdict.",
  };
</script>

<section class="new" data-role={role ?? "manual"}>
  <div class="center">
    <BurstIcon size={46} />
    <h2>{role ? (role === "orchestrator" ? "Orchestrator" : "Evaluator") : projectName(root())}</h2>
    {#if role}<p>{ABOUT[role]}</p>{/if}
  </div>
  <div class="composer">
    <Composer id="new:{role ?? 'chat'}:{root().toLowerCase()}" placeholder={role ? "Message" : "What should be done?"} {setup} change={choose} send={(text, images) => startChat(setup, text, images, role)} focus />
  </div>
</section>

<style>
  .new {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
  }
  .center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 0 28px;
    text-align: center;
  }
  h2 {
    font-family: var(--display);
    font-size: 24px;
    margin: 0;
  }
  p {
    margin: 0;
    max-width: 420px;
    color: var(--muted);
    line-height: 1.5;
  }
  .composer {
    padding: 8px 28px 16px;
  }
  @media (max-width: 760px) {
    .composer {
      padding: 6px 10px calc(10px + env(safe-area-inset-bottom));
    }
  }
</style>
