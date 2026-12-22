<script lang="ts">
  // The Orchestrator or the Evaluator before its first message, with Android's starters: one is sent
  // at once, the others begin the message.
  import Composer from "./Composer.svelte";
  import type { SeatRole } from "./ipc";
  import StatusLine from "./StatusLine.svelte";
  import { app, chooseSeat, evaluations, root, seatSetup, showError, startChat } from "./store.svelte";

  let { role }: { role: SeatRole } = $props();
  const TEXT = {
    orchestrator: { title: "Orchestrator", about: "Plan tasks, coordinate workers, or ask for a Dispatch Card.", starters: [["Plan a feature", "Help me plan ", false], ["Active threads", "Check active threads and summarize their status.", true], ["Dispatch split", "Split this task across parallel workers: ", false]] },
    evaluator: { title: "Evaluator", about: "Independent critic & verifier — separate from Orchestrator.", starters: [["Audit latest changes", "Audit the latest changes in this project and report findings in a compact table.", true], ["Verify test coverage", "Check what tests exist and flag any unverified behavior.", true]] },
  } as const;
  let text = $derived(TEXT[role]);
  let setup = $derived(seatSetup(role));
  let waiting = $derived(evaluations().waiting.length);
  let composer: Composer;
  const send = (t: string, images: any[] = []) => startChat(setup, t, images, role);
</script>

{#if !app.writing}<StatusLine {setup} change={(s) => chooseSeat(role, s)} state="Idle" />{/if}
<section class="seat" data-role={role}>
  <h2>{text.title}</h2>
  <p>{text.about}</p>
  {#if role === "evaluator" && waiting}<button class="pill solid" onclick={() => (app.evaluating = true)}>{waiting} waiting to evaluate</button>{/if}
  {#each text.starters as [label, words, now] (label)}
    <button class="pill" onclick={() => (now ? send(words).catch(showError) : composer.begin(words))}>{label}&nbsp; →</button>
  {/each}
</section>
<Composer bind:this={composer} id="new:{role}:{root().toLowerCase()}" placeholder="Message {role}…" {send} focus />

<style>
  .seat {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    padding: 34px 22px;
    text-align: center;
  }
  h2 {
    font-size: 15px;
    margin: 0;
  }
  p {
    margin: 0 0 8px;
    font-size: 12.5px;
    color: var(--muted);
  }
</style>
