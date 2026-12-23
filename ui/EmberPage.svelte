<script lang="ts">
  // The page. On a phone: the header, a page of the bottom bar, or what is open on top of it. On the desktop
  // the left pane has the project and the chats, the right one Quotas and Reports.
  import BottomBar from "./BottomBar.svelte";
  import ChatView from "./ChatView.svelte";
  import EvaluateSheet from "./EvaluateSheet.svelte";
  import Division from "./Division.svelte";
  import Evaluator from "./Evaluator.svelte";
  import Header from "./Header.svelte";
  import MapView from "./MapView.svelte";
  import { top, widen } from "./nav";
  import NewThread from "./NewThread.svelte";
  import Quotas from "./Quotas.svelte";
  import Report from "./Report.svelte";
  import Reports from "./Reports.svelte";
  import SeatEmpty from "./SeatEmpty.svelte";
  import Sent from "./Sent.svelte";
  import { app, current, keep, loadReports, root, shell } from "./store.svelte";
  import ThreadList from "./ThreadList.svelte";

  let over = $derived(top(app.nav));
  let thread = $derived(current());
  // A window made wide has no phone's pages: they are in its panes.
  $effect(() => {
    if (shell.narrow) return;
    const side = widen(app.nav);
    if (side) (app.side = side), keep("side", side);
  });
  // The reports are files: looked at again while the window is in sight, and at once in another project.
  $effect(() => {
    void root();
    loadReports();
    const again = setInterval(() => document.hidden || loadReports(), 5000);
    return () => clearInterval(again);
  });
</script>

<div class="ember page" class:wide={!shell.narrow}>
  <Header />
  {#if app.ready}
    {#if over?.kind === "new"}<NewThread />
    {:else if over?.kind === "map"}<MapView />
    {:else if over?.kind === "division"}{#key over.id}<Division tag={over.id} at={over.at} />{/key}
    {:else if over?.kind === "report"}{#key over.id}<Report id={over.id} />{/key}
    {:else if thread}<ChatView {thread} />
    {:else if over?.kind === "thread"}<p class="gone">This thread is not in the list any more.</p>
    {:else if !over && app.nav.page === "evaluator"}{#key root()}<Evaluator />{/key}
    {:else if !over && app.nav.page === "reports"}{#key root()}<Reports />{/key}
    {:else if !over && app.nav.page === "usage"}<div class="scroll"><div class="column fill"><Quotas fill /></div></div>
    {:else if !over && shell.narrow}<div class="scroll"><div class="column"><ThreadList /></div></div>
    {:else}{#key root()}<SeatEmpty />{/key}{/if}
  {/if}
  {#if shell.narrow && !over && !app.writing}<BottomBar />{/if}
</div>
{#if app.evaluating}<EvaluateSheet close={() => (app.evaluating = false)} />{/if}
{#if app.sent !== null}<Sent id={app.sent} close={() => (app.sent = null)} />{/if}

<style>
  /* The text sizes, named by what they are on a phone. On the desktop they are smaller, so that the page
     does not look zoomed in (D39). */
  :global(:root) {
    --f11-5: 11px;
    --f12: 11.5px;
    --f12-5: 11.5px;
    --f13: 12px;
    --f13-5: 12.5px;
    --f14: 12.5px;
    --f14-5: 13px;
    --f15: 13.5px;
    --f15-5: 13.5px;
    --f16: 14px;
    --f17: 14.5px;
    --f18: 15.5px;
    --f23: 19px;
    --f32: 26px;
  }
  @media (max-width: 760px) {
    :global(:root) {
      --f11-5: 11.5px;
      --f12: 12px;
      --f12-5: 12.5px;
      --f13: 13px;
      --f13-5: 13.5px;
      --f14: 14px;
      --f14-5: 14.5px;
      --f15: 15px;
      --f15-5: 15.5px;
      --f16: 16px;
      --f17: 17px;
      --f18: 18px;
      --f23: 23px;
      --f32: 32px;
    }
  }
  .page {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    color: var(--ink);
    font-family: var(--sans);
  }
  .wide {
    --col: 680px;
  }
  .gone {
    flex: 1;
    text-align: center;
    color: var(--muted);
    padding: 40px 20px;
  }
  /* An empty chat on the desktop: its message box in the middle. */
  .page :global(.centre) {
    --col: 640px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    justify-content: safe center;
    padding: 20px 0 12vh;
  }
  /* What the pages share: Android's columns, cards, small labels and pills. */
  :global(.ember .scroll) {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  :global(.ember .column) {
    width: 100%;
    max-width: var(--col, 788px);
    margin: 0 auto;
    padding: 8px 18px 16px;
  }
  /* A page that takes the whole height, and scrolls when that is not enough. */
  .fill {
    min-height: 100%;
    display: flex;
  }
  :global(.ember .section) {
    font-size: var(--f13);
    font-weight: 700;
    color: var(--muted);
  }
  :global(.ember .pill) {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    border-radius: 16px;
    padding: 6px 13px;
    font: 700 var(--f12)/1.2 var(--sans);
    cursor: pointer;
    white-space: nowrap;
  }
  :global(.ember .pill.strong) {
    border-color: var(--ink);
  }
  :global(.ember .pill.solid) {
    background: var(--ink);
    color: var(--paper);
    border-color: var(--ink);
  }
  :global(.ember .pill:disabled) {
    opacity: 0.45;
    cursor: default;
  }
  :global(.ember .card) {
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 16px;
  }
  :global(.ember .line) {
    border: none;
    border-top: 1px solid var(--line);
    margin: 0;
  }
</style>
