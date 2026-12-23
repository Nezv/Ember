<script lang="ts">
  // The Evaluator's page: what waits, what it said last, its own chat, and its message box, with the model
  // that judges. A message goes on in its last chat, or starts one.
  import Icon from "@shell/Icon.svelte";
  import Composer from "./Composer.svelte";
  import Evaluations from "./Evaluations.svelte";
  import { api } from "./ipc";
  import { isWorking, nameOf } from "./projects";
  import { chooseSeat, evaluations, openThread, root, seatOf, seatSetup, setupOf, showError, startChat } from "./store.svelte";

  const STARTERS: [string, string][] = [["Audit latest changes", "Audit the latest changes in this project and report findings in a compact table."], ["Verify test coverage", "Check what tests exist and flag any unverified behavior."]];
  let seat = $derived(seatOf("evaluator"));
  let shown = $derived(evaluations());
  /** Its last chat, when it isn't one of the verdicts above. */
  let own = $derived(seat && !shown.past.some((b) => b.evaluator === seat.id) ? seat : undefined);
  let setup = $derived(seat ? setupOf(seat) : seatSetup("evaluator"));

  async function send(text: string, images: any[] = []) {
    if (!seat) return startChat(setup, text, images, "evaluator");
    const id = seat.id;
    await api.send(id, text, images);
    openThread(id);
  }
</script>

<section class="evaluator">
  <div class="scroll">
    <div class="column">
      <Evaluations />
      {#if own}
        <div class="section">Chat</div>
        <button class="card chat-row" onclick={() => openThread(own!.id)}><b>{nameOf(own)}</b><small>{own.doing || (isWorking(own) ? "Working" : "Ready")}</small><Icon name="chevron-right" size={17} /></button>
      {/if}
      {#if !shown.waiting.length && !seat}
        <div class="starters">{#each STARTERS as [label, words] (label)}<button class="pill" onclick={() => send(words).catch(showError)}>{label}</button>{/each}</div>
      {/if}
    </div>
  </div>
  <Composer id="new:evaluator:{root().toLowerCase()}" placeholder="Message Evaluator…" {send} {setup} change={(s) => chooseSeat("evaluator", s)} open={!!seat} />
</section>

<style>
  .evaluator {
    --col: 680px;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .section {
    padding: 22px 4px 9px;
  }
  .chat-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    border-radius: 18px;
    padding: 12px 14px;
    text-align: left;
    font: var(--f14)/1.4 var(--sans);
    cursor: pointer;
  }
  .chat-row:hover {
    border-color: var(--rule);
  }
  b {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: var(--f12-5);
    color: var(--muted);
  }
  .starters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px 2px;
  }
</style>
