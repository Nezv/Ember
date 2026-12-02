<script lang="ts">
  // One thread's conversation, drawn from the CLI's events, and the box to write in.
  import { tick } from "svelte";
  import { Chat, toolSummary, type Item } from "./chat.svelte";
  import Icon from "./Icon.svelte";
  import { api, attach, type ThreadInfo } from "./ipc";
  import Markdown from "./Markdown.svelte";
  import { accountLabel, showError, STATUS_TEXT } from "./store.svelte";

  let { thread }: { thread: ThreadInfo } = $props();

  let chat = $state(new Chat());
  let scroller: HTMLDivElement;
  let input: HTMLTextAreaElement | undefined = $state();
  let draft = $state("");
  let stick = true;
  let open = $state<Record<string, boolean>>({});

  let ended = $derived(thread.status === "exited");
  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting");

  // Only these restart the view: the thread object itself is new at every status change.
  let tid = $derived(thread.id);
  let tlaunch = $derived(thread.launch);

  // A new launch (resume, move) or another thread: start over and attach again.
  $effect(() => {
    const id = tid;
    void tlaunch;
    const c = new Chat();
    chat = c;
    open = {};
    stick = true;
    attach(id, (batch) => {
      for (const v of batch) c.feed(v);
      follow();
    }).catch(() => {
      // Not running and never shown here: nothing to replay.
    });
  });

  async function follow() {
    if (!stick) return;
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight });
  }

  function onScroll() {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 40;
  }

  async function send() {
    const text = draft.trim();
    if (!text) return;
    try {
      await api.send(thread.id, text);
      draft = "";
      stick = true;
      await tick();
      grow();
      follow();
    } catch (e) {
      showError(e);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    } else if (e.key === "Escape" && working) {
      api.interrupt(thread.id).catch(showError);
    }
  }

  function grow() {
    if (!input) return;
    input.style.height = "auto";
    input.style.height = Math.min(input.scrollHeight, 260) + "px";
  }

  function seconds(ms?: number) {
    if (!ms) return "";
    const s = ms / 1000;
    return s < 60 ? `${s.toFixed(s < 10 ? 1 : 0)} s` : `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
  }

  function toggle(it: Item) {
    open[it.key] = !open[it.key];
  }

  export function focus() {
    input?.focus();
  }
</script>

<section class="chat">
  <div class="scroll" bind:this={scroller} onscroll={onScroll}>
    <div class="column">
      {#if thread.task && !chat.items.some((i) => i.kind === "user")}
        <div class="user"><div class="bubble selectable">{thread.task}</div></div>
      {/if}
      {#each chat.items as it (it.key)}
        {#if it.kind === "user"}
          <div class="user"><div class="bubble selectable">{it.text}</div></div>
        {:else if it.kind === "text"}
          <div class="claude" class:live={it.live}><Markdown text={it.text} /></div>
        {:else if it.kind === "thinking"}
          <button class="fold" onclick={() => toggle(it)}>
            <span class="what muted">Thinking</span>
            <span class="chev" class:down={open[it.key]}><Icon name="chevron" size={14} /></span>
          </button>
          {#if open[it.key]}
            <div class="thinking selectable">{it.text}</div>
          {/if}
        {:else if it.kind === "tool"}
          <div class="tool-call" class:err={it.error}>
            <button class="fold" onclick={() => toggle(it)}>
              <span class="mark" class:pending={it.result === undefined}></span>
              <span class="what"><b>{it.name}</b> <span class="arg">{toolSummary(it.name, it.input)}</span></span>
              <span class="chev" class:down={open[it.key]}><Icon name="chevron" size={14} /></span>
            </button>
            {#if open[it.key]}
              <div class="detail selectable">
                <pre>{JSON.stringify(it.input, null, 2)}</pre>
                {#if it.result !== undefined}
                  <pre class="out">{it.result || "(no output)"}</pre>
                {/if}
              </div>
            {/if}
          </div>
        {:else if it.kind === "turn"}
          {#if it.error}
            <div class="note err selectable">{it.text}</div>
          {:else}
            <div class="turn">{seconds(it.ms)}{#if it.cost}{" · "}${it.cost.toFixed(2)}{/if}</div>
          {/if}
        {:else if it.kind === "note"}
          <div class="note selectable">{it.text}</div>
        {/if}
      {/each}
      {#if working && !ended}
        <div class="working"><span class="dot running"></span>{STATUS_TEXT[thread.status] === "starting" ? "Starting…" : "Working…"}</div>
      {/if}
    </div>
  </div>

  <div class="composer">
    {#if ended}
      <div class="ended">
        <span>This session has ended.</span>
        <button class="btn primary" onclick={() => api.resume(thread.id).catch(showError)}>Resume</button>
      </div>
    {:else}
      <div class="box">
        <textarea
          bind:this={input}
          bind:value={draft}
          rows="1"
          placeholder="Message Thread #{thread.number} on {accountLabel(thread.account)}"
          onkeydown={onKey}
          oninput={grow}
        ></textarea>
        <div class="row">
          <span class="hint">{thread.cwd}</span>
          {#if working}
            <button class="round stop" title="Stop this turn (Esc)" onclick={() => api.interrupt(thread.id).catch(showError)}>
              <Icon name="stop" size={14} />
            </button>
          {/if}
          <button class="round" title="Send (Enter)" disabled={!draft.trim()} onclick={send}><Icon name="send" size={16} /></button>
        </div>
      </div>
    {/if}
  </div>
</section>

<style>
  .chat {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .column {
    max-width: 780px;
    margin: 0 auto;
    padding: 24px 28px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .user {
    display: flex;
    justify-content: flex-end;
    margin: 6px 0;
  }
  .bubble {
    max-width: 85%;
    background: var(--sunken);
    border-radius: 14px;
    padding: 8px 14px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.55;
  }
  .claude {
    padding: 0 2px;
  }
  .claude.live :global(.md > :last-child)::after {
    content: "";
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-left: 4px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1s ease-in-out infinite;
  }
  .fold {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    background: none;
    border: none;
    padding: 4px 6px;
    border-radius: 6px;
    cursor: pointer;
    text-align: left;
    color: var(--ink-2);
    font-size: 12.5px;
  }
  .fold:hover {
    background: var(--panel);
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
    color: var(--ink);
  }
  .arg {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--muted);
  }
  .muted {
    color: var(--muted);
  }
  .chev {
    color: var(--muted);
    display: inline-flex;
    transform: rotate(-90deg);
    transition: transform 0.1s;
  }
  .chev.down {
    transform: none;
  }
  .mark {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--good);
    flex: none;
  }
  .mark.pending {
    background: var(--accent);
    animation: pulse 1s ease-in-out infinite;
  }
  .err .mark {
    background: var(--critical);
  }
  .tool-call {
    margin: -4px 0;
  }
  .detail {
    margin: 4px 0 6px 21px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  pre {
    margin: 0;
    font-family: var(--mono);
    font-size: 12px;
    line-height: 1.45;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 8px 10px;
    max-height: 320px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  pre.out {
    color: var(--ink-2);
  }
  .thinking {
    margin: 0 0 4px 6px;
    padding-left: 12px;
    border-left: 2px solid var(--line);
    color: var(--muted);
    white-space: pre-wrap;
    font-size: 12.5px;
  }
  .turn {
    align-self: flex-end;
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .note {
    align-self: center;
    font-size: 12px;
    color: var(--muted);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 5px 12px;
    max-width: 100%;
    white-space: pre-wrap;
  }
  .note.err {
    color: var(--critical);
    align-self: stretch;
  }
  .working {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12.5px;
    padding: 4px 2px;
  }

  .composer {
    padding: 8px 28px 16px;
  }
  .box,
  .ended {
    max-width: 780px;
    margin: 0 auto;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 14px;
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.05);
  }
  .box:focus-within {
    border-color: var(--rule);
  }
  textarea {
    display: block;
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 14px;
    line-height: 1.5;
    padding: 12px 14px 4px;
    max-height: 260px;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px 8px 14px;
  }
  .hint {
    flex: 1;
    min-width: 0;
    font-size: 11.5px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .round {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: none;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: #fff;
    cursor: pointer;
  }
  .round:hover {
    background: var(--accent-ink);
  }
  .round:disabled {
    background: var(--sunken);
    color: var(--muted);
    cursor: default;
  }
  .round.stop {
    background: var(--sunken);
    color: var(--ink);
  }
  .round.stop:hover {
    background: var(--line);
  }
  .ended {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 10px 10px 16px;
    color: var(--muted);
  }
</style>
