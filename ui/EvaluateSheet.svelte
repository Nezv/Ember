<script lang="ts">
  // The Evaluate pop-up, only when it is asked for: the Evaluator page's list over what is open, with the
  // model that judges under it.
  import Icon from "@shell/Icon.svelte";
  import Controls from "./Controls.svelte";
  import Evaluations from "./Evaluations.svelte";
  import { chooseSeat, goSeat, seatSetup } from "./store.svelte";

  let { close }: { close: () => void } = $props();
</script>

<!-- First of all listeners: an open menu takes Esc for itself, and is gone after it. -->
<svelte:window onkeydowncapture={(e) => e.key === "Escape" && !document.querySelector(".menu") && close()} />
<div class="over" role="presentation" onclick={close}>
  <div class="ember sheet" role="dialog" aria-label="Evaluate" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header>
      <b>Evaluate</b>
      <button class="tool" title="Close" onclick={close}><Icon name="close" size={16} /></button>
    </header>
    <div class="list"><Evaluations leave={close} /></div>
    <footer>
      <Controls setup={seatSetup("evaluator")} change={(s) => chooseSeat("evaluator", s)} />
      <button class="pill" onclick={() => (close(), goSeat("evaluator"))}>Open Evaluator</button>
    </footer>
  </div>
</div>

<style>
  .over {
    position: fixed;
    inset: 0;
    z-index: 48;
    background: rgba(0, 0, 0, 0.4);
    display: grid;
    place-items: center;
    font-family: var(--sans);
  }
  .sheet {
    width: min(600px, 94vw);
    max-height: 82vh;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 22px;
    box-shadow: var(--shadow);
  }
  header,
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  header {
    padding: 12px 12px 6px 20px;
    font-size: var(--f16);
  }
  footer {
    padding: 8px 14px 14px 12px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 16px 8px;
  }
  @media (max-width: 760px) {
    .over {
      place-items: end center;
    }
    .sheet {
      width: 100%;
      max-height: 88vh;
      border-radius: 26px 26px 0 0;
      border-bottom: none;
    }
    footer {
      padding-bottom: calc(16px + env(safe-area-inset-bottom));
    }
  }
</style>
