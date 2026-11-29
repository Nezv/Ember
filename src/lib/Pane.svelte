<script lang="ts">
  // One account: its sidebar and its threads' terminals ([sidebar | terminal], mirrored for the
  // right-hand account). Hidden panes stay mounted so their terminals keep running.
  import type { Account } from "./ipc";
  import Sidebar from "./Sidebar.svelte";
  import TerminalView from "./TerminalView.svelte";
  import { app, STATUS_TEXT, threadsOf } from "./store.svelte";

  let { account, mirrored, visible }: { account: Account; mirrored: boolean; visible: boolean } = $props();

  let threads = $derived(threadsOf(account.id));
  let current = $derived(threads.find((t) => t.id === app.selected[account.id]));
</script>

<section class="pane" class:mirrored class:hidden={!visible}>
  <Sidebar {account} {mirrored} />
  <div class="main">
    <div class="strip">
      {#if current}
        <span class="what">
          {#if current.role === "master"}Master{:else}Thread #{current.number} · {current.title}{/if}
        </span>
        <span class="status {current.status}">{STATUS_TEXT[current.status]}</span>
        {#if current.report}
          <span class="report" title={current.report.details ?? current.report.summary}>
            {current.report.status}: {current.report.summary}
          </span>
        {/if}
        <span class="cwd" title={current.cwd}>{current.cwd}</span>
      {:else}
        <span class="what muted">No thread</span>
      {/if}
    </div>
    <div class="terms">
      {#each threads as t (t.id)}
        <TerminalView thread={t} visible={visible && t.id === app.selected[account.id]} />
      {/each}
    </div>
  </div>
</section>

<style>
  .pane {
    display: flex;
    min-width: 0;
    min-height: 0;
    flex: 1;
  }
  .pane.mirrored {
    flex-direction: row-reverse;
  }
  .pane.hidden {
    display: none;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--term-bg);
  }
  .strip {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 28px;
    padding: 0 12px;
    font-size: 12px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
  }
  .what {
    color: var(--text);
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .muted {
    color: var(--muted);
  }
  .status {
    border-radius: 4px;
    padding: 1px 6px;
    background: var(--hover);
  }
  .status.attention,
  .status.limited,
  .status.failed,
  .status.blocked {
    color: var(--st-attention);
  }
  .status.done {
    color: var(--st-done);
  }
  .report {
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 0 1 auto;
  }
  .cwd {
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
    direction: rtl;
    min-width: 60px;
  }
  .terms {
    position: relative;
    flex: 1;
    min-height: 0;
  }
</style>
