<script lang="ts">
  // What the chat is doing, right above the message box: the step it is on and for how long, its
  // task list with what is done, and the subagents and commands running beside it.
  import Icon from "@shell/Icon.svelte";
  import type { Chat } from "./chat.svelte";
  import type { ThreadInfo } from "./ipc";
  import { app, elapsed, keep, tokens } from "./store.svelte";

  let { chat, thread, working, stop }: { chat: Chat; thread: ThreadInfo; working: boolean; stop: () => void } = $props();

  let open = $state(JSON.parse(localStorage.getItem("activityOpen") ?? "true"));
  let done = $derived(chat.tasks.filter((t) => t.status === "completed").length);
  let left = $derived(chat.tasks.length > done);
  let going = $derived(chat.tasks.find((t) => t.status === "in_progress"));
  let asks = $derived(thread.status === "attention");
  let what = $derived(asks ? "Waiting for your answer" : (chat.now?.what ?? (thread.status === "starting" ? "Starting" : working ? "Working" : chat.background.length ? "Working in the background" : "")));
  let since = $derived(chat.now?.since ?? thread.promptAt);
  let listed = $derived(chat.tasks.length > 0 && (left || working));
  let shown = $derived(working || chat.background.length > 0 || listed);

  function flip() {
    open = !open;
    keep("activityOpen", open);
  }
</script>

{#if shown}
  <div class="dock">
  <div class="activity" data-working={working}>
    <button class="line" onclick={flip} aria-expanded={open} disabled={!listed && !chat.background.length}>
      <span class="dot {asks ? 'attention' : working || chat.background.length ? 'running' : 'exited'}"></span>
      <span class="what">
        {#if going && !open}<b>{going.active || going.subject}</b>{:else if what}<b>{what}</b>{:else}<b>{done} of {chat.tasks.length} tasks done</b>{/if}
      </span>
      {#if working && since}<span class="time">{elapsed(since)}{#if chat.thought > 500 && chat.now?.what === "Thinking"}{" · "}{tokens(chat.thought)} tokens{/if}</span>{/if}
      {#if chat.tasks.length}<span class="count">{done}/{chat.tasks.length}</span>{/if}
      {#if listed || chat.background.length}<span class="chev" class:down={open}><Icon name="chevron" size={14} /></span>{/if}
    </button>
    {#if open && listed}
      <ol>
        {#each chat.tasks as t (t.id)}
          <li class={t.status}>
            <span class="box">{#if t.status === "completed"}<Icon name="check" size={12} stroke={2.4} />{/if}</span>
            <span>{t.status === "in_progress" ? t.active || t.subject : t.subject}</span>
          </li>
        {/each}
      </ol>
    {/if}
    {#if open && chat.background.length}
      <ul>
        {#each chat.background as b (b.id)}
          <li>
            <span class="dot running"></span>
            <span class="who">{b.kind === "local_bash" || b.kind === "local_shell" ? "Command" : (b.kind ?? "Subagent")}</span>
            <span class="does">{b.summary || b.what}{#if b.last && !b.summary}{" · "}{b.last}{/if}</span>
            <span class="time">{elapsed(b.since, app.now)}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if working}<button class="stop" onclick={stop}>■&nbsp; Stop</button>{/if}
  </div>
{/if}

<style>
  .dock {
    width: 100%;
    max-width: 784px;
    margin: 0 auto;
    padding: 2px 14px 4px;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    flex: none;
  }
  .stop {
    border: 1px solid var(--ink);
    background: var(--surface);
    border-radius: 16px;
    padding: 8px 14px;
    font: 700 12px/1.2 var(--sans);
    cursor: pointer;
    white-space: nowrap;
  }
  .activity {
    flex: 1;
    min-width: 0;
    border-radius: 14px;
    background: var(--panel);
    font-size: 12.5px;
    overflow: hidden;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    border: none;
    background: none;
    padding: 8px 12px;
    text-align: left;
    cursor: pointer;
  }
  .line:disabled {
    color: inherit;
    cursor: default;
  }
  .what {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .what b {
    font-weight: 600;
  }
  .time,
  .count {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .chev {
    display: inline-flex;
    color: var(--muted);
    transform: rotate(-90deg);
    transition: transform 0.1s;
  }
  .chev.down {
    transform: none;
  }
  ol,
  ul {
    list-style: none;
    margin: 0;
    padding: 2px 12px 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    max-height: 32vh;
    overflow-y: auto;
  }
  li {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    color: var(--ink-2);
    line-height: 1.4;
  }
  ul li {
    align-items: center;
  }
  .box {
    flex: none;
    width: 14px;
    height: 14px;
    margin: 1px 0 0 -2px;
    border-radius: 4px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.5px var(--rule);
  }
  .completed .box {
    background: var(--ink);
    color: var(--paper);
    box-shadow: none;
  }
  .completed {
    color: var(--muted);
  }
  .in_progress {
    color: var(--ink);
    font-weight: 600;
  }
  .in_progress .box {
    box-shadow: inset 0 0 0 1.5px var(--ink);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .who {
    font-weight: 600;
    flex: none;
  }
  .does {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
  }
</style>
