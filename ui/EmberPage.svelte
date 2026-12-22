<script lang="ts">
  // Workstation as it is on Android, on every device: the header, the three chat tabs, the page, the bottom
  // bar. The desktop has its side panes beside this (Sidebar, EmberRight).
  import BottomBar from "./BottomBar.svelte";
  import ChatView from "./ChatView.svelte";
  import Configuration from "./Configuration.svelte";
  import EvaluateSheet from "./EvaluateSheet.svelte";
  import Header from "./Header.svelte";
  import MapView from "./MapView.svelte";
  import { top, type Tab } from "./nav";
  import NewThread from "./NewThread.svelte";
  import Projects from "./Projects.svelte";
  import Report from "./Report.svelte";
  import Reports from "./Reports.svelte";
  import SeatEmpty from "./SeatEmpty.svelte";
  import Segments from "./Segments.svelte";
  import Sent from "./Sent.svelte";
  import ThreadList from "./ThreadList.svelte";
  import Quotas from "./Quotas.svelte";
  import { app, current, evaluations, goTab, root } from "./store.svelte";

  let over = $derived(top(app.nav));
  let thread = $derived(current());
  let tabs = $derived(!over && app.nav.page === "chat");
  let bar = $derived(!app.writing && !(over && ["thread", "report", "config", "new"].includes(over.kind)));
  let ready = $derived(evaluations().ready);
  const TABS = $derived<{ id: Tab; label: string; badge?: number }[]>([
    { id: "orchestrator", label: "Orchestrator" },
    { id: "evaluator", label: "Evaluator", badge: ready || undefined },
    { id: "threads", label: "Threads" },
  ]);
</script>

<div class="ember">
  {#if !(app.writing && tabs)}<Header />{/if}
  {#if tabs}<div class="tabs-row"><Segments label="Chat" name="tab" options={TABS} value={app.nav.tab} pick={goTab} /></div>{/if}
  {#if app.ready}
    {#if over?.kind === "config"}<Configuration />
    {:else if over?.kind === "new"}<NewThread />
    {:else if over?.kind === "map"}<MapView />
    {:else if over?.kind === "report"}{#key over.id}<Report id={over.id} />{/key}
    {:else if thread}<ChatView {thread} />
    {:else if over}<p class="gone">This thread is not in the list any more.</p>
    {:else if app.nav.page === "projects"}<Projects />
    {:else if app.nav.page === "reports"}{#key root()}<Reports />{/key}
    {:else if app.nav.page === "usage"}<div class="scroll"><div class="column"><Quotas /></div></div>
    {:else if app.nav.tab === "threads"}<div class="scroll"><div class="column"><ThreadList /></div></div>
    {:else}{#key app.nav.tab + root()}<SeatEmpty role={app.nav.tab} />{/key}{/if}
  {/if}
  {#if bar}<BottomBar />{/if}
</div>
{#if app.evaluating}<EvaluateSheet close={() => (app.evaluating = false)} />{/if}
{#if app.sent !== null}<Sent id={app.sent} close={() => (app.sent = null)} />{/if}

<style>
  .ember {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    color: var(--ink);
    font-family: var(--sans);
  }
  .tabs-row {
    width: 100%;
    max-width: 788px;
    margin: 0 auto;
    padding: 2px 14px;
    flex: none;
  }
  .gone {
    flex: 1;
    text-align: center;
    color: var(--muted);
    padding: 40px 20px;
  }
  /* What the pages share: Android's columns, cards, small labels and pills. */
  .ember :global(.scroll) {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .ember :global(.column) {
    width: 100%;
    max-width: 788px;
    margin: 0 auto;
    padding: 8px 14px 16px;
  }
  .ember :global(.section) {
    font-size: 13px;
    font-weight: 700;
    color: var(--muted);
  }
  .ember :global(.pill) {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    border-radius: 16px;
    padding: 6px 13px;
    font: 700 12px/1.2 var(--sans);
    cursor: pointer;
    white-space: nowrap;
  }
  .ember :global(.pill.strong) {
    border-color: var(--ink);
  }
  .ember :global(.pill.solid) {
    background: var(--ink);
    color: var(--paper);
    border-color: var(--ink);
  }
  .ember :global(.pill:disabled) {
    opacity: 0.45;
    cursor: default;
  }
  .ember :global(.card) {
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 16px;
  }
  .ember :global(.line) {
    border: none;
    border-top: 1px solid var(--line);
    margin: 0;
  }
</style>
