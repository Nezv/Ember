<script lang="ts">
  // The side pane on the right: the shown thread's facts and its last report.
  import Icon from "./Icon.svelte";
  import { api, type ThreadInfo } from "./ipc";
  import { accountLabel, app, elapsed, showError, STATUS_TEXT } from "./store.svelte";

  let { thread, onHide }: { thread: ThreadInfo | undefined; onHide: () => void } = $props();

  let other = $derived(thread ? app.settings?.accounts.find((a) => a.id !== thread.account) : undefined);
</script>

<aside class="pane">
  <header>
    <span class="tab">Thread</span>
    <span class="grow"></span>
    <button class="tool" title="Hide the side pane" onclick={onHide}><Icon name="close" size={16} /></button>
  </header>
  {#if thread}
    <div class="body">
      <dl>
        <dt>Status</dt>
        <dd><span class="dot {thread.status}"></span>{STATUS_TEXT[thread.status]} · {elapsed(thread.statusAt)}</dd>
        <dt>Account</dt>
        <dd>
          {accountLabel(thread.account)}
          {#if thread.origin}<span class="muted">(from {accountLabel(thread.origin)})</span>{/if}
          {#if other}
            <button class="link" onclick={() => api.move(thread.id).catch(showError)}>Move to {other.label}</button>
          {/if}
        </dd>
        <dt>Kind</dt>
        <dd>{thread.role === "worker" ? "Worker (reports to a Master)" : "Opened here"}</dd>
        <dt>Folder</dt>
        <dd class="path selectable">{thread.cwd}</dd>
        <dt>Started</dt>
        <dd>{new Date(thread.startedAt).toLocaleString()}</dd>
        <dt>Session</dt>
        <dd class="path">
          <span class="selectable">{thread.sessionId}</span>
          <button class="tool small" title="Copy" onclick={() => navigator.clipboard.writeText(thread.sessionId)}><Icon name="copy" size={14} /></button>
        </dd>
      </dl>

      {#if thread.report}
        <h2>Report</h2>
        <div class="report {thread.report.status}">
          <div class="st">{thread.report.status}</div>
          <p class="selectable">{thread.report.summary}</p>
          {#if thread.report.details}
            <pre class="selectable">{thread.report.details}</pre>
          {/if}
        </div>
      {/if}

      {#if thread.task}
        <h2>Task</h2>
        <pre class="selectable task">{thread.task}</pre>
      {/if}
    </div>
  {:else}
    <p class="none">No thread shown.</p>
  {/if}
</aside>

<style>
  .pane {
    width: 320px;
    flex: none;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--line);
    background: var(--paper);
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    padding: 4px 6px 4px 8px;
    border-bottom: 1px solid var(--line);
    height: 44px;
  }
  .tab {
    background: var(--sunken);
    border-radius: 6px;
    padding: 5px 10px;
  }
  .grow {
    flex: 1;
  }
  .body {
    overflow-y: auto;
    padding: 14px 16px;
  }
  dl {
    display: grid;
    grid-template-columns: 74px 1fr;
    gap: 8px 10px;
    margin: 0;
    font-size: 12.5px;
  }
  dt {
    color: var(--ink-2);
  }
  dd {
    margin: 0;
    min-width: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .path {
    font-family: var(--mono);
    font-size: 11.5px;
    overflow-wrap: anywhere;
    flex-wrap: nowrap;
    align-items: flex-start;
  }
  .muted {
    color: var(--muted);
  }
  .link {
    border: none;
    background: none;
    color: var(--accent-ink);
    padding: 0;
    cursor: pointer;
    font-size: 12px;
  }
  .link:hover {
    text-decoration: underline;
  }
  .small {
    min-width: 22px;
    min-height: 22px;
    padding: 2px;
  }
  h2 {
    font-family: var(--display);
    font-weight: 400;
    font-size: 15px;
    margin: 20px 0 8px;
  }
  .report {
    border: 1px solid var(--line);
    border-left: 3px solid var(--muted);
    border-radius: 6px;
    padding: 8px 10px;
  }
  .report.done {
    border-left-color: var(--good);
  }
  .report.blocked {
    border-left-color: var(--warning);
  }
  .report.failed {
    border-left-color: var(--critical);
  }
  .st {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
  }
  .report p {
    margin: 4px 0 0;
    white-space: pre-wrap;
    line-height: 1.5;
  }
  pre {
    margin: 8px 0 0;
    font-family: var(--mono);
    font-size: 11.5px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 8px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 300px;
    overflow: auto;
  }
  .task {
    margin: 0;
  }
  .none {
    color: var(--muted);
    padding: 14px 16px;
  }
</style>
