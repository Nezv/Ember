<script lang="ts">
  // One thread's conversation, drawn from the CLI's events, and the box to write in.
  // Built for long agentic sessions: events are drawn once per frame, only the last part of a
  // long conversation is in the page (earlier parts on request), and a thread that is no
  // longer shown stops streaming to the window.
  import { tick } from "svelte";
  import BurstIcon from "./BurstIcon.svelte";
  import { Chat, toolSummary, type Item } from "./chat.svelte";
  import ConfigBar from "./ConfigBar.svelte";
  import Icon from "@shell/Icon.svelte";
  import { api, attach, type ThreadInfo } from "./ipc";
  import Gallery from "./Gallery.svelte";
  import Markdown from "./Markdown.svelte";
  import { prepare, type Attached, type Shot } from "./pictures";
  import Thumbs from "./Thumbs.svelte";
  import Viewer from "./Viewer.svelte";
  import { accountLabel, showError, shown, tokens } from "./store.svelte";

  let { thread }: { thread: ThreadInfo } = $props();

  /** Items in the page at first; "Show earlier" adds as many again. */
  const PAGE = 160;

  let chat = $state(new Chat());
  let scroller: HTMLDivElement;
  let input: HTMLTextAreaElement | undefined = $state();
  let stick = true;
  let open = $state<Record<string, boolean>>({});
  let limit = $state(PAGE);
  /** What was typed in each thread and not sent yet. */
  let drafts = $state<Record<number, string>>({});
  /** The pictures pasted into each thread's box and not sent yet. */
  let attachments = $state<Record<number, Attached[]>>({});
  /** Pasted pictures still being made ready: nothing is sent without them. */
  let preparing = $state(0);
  /** The pictures open over the window, and the one shown first. */
  let viewing = $state<{ pictures: Shot[]; at: number } | null>(null);
  const look = (pictures: Shot[], at: number) => (viewing = { pictures, at });

  let ended = $derived(thread.status === "exited");
  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting");
  let hidden = $derived(Math.max(0, chat.items.length - limit));
  let visible = $derived(hidden > 0 ? chat.items.slice(hidden) : chat.items);
  let usage = $derived(thread.usage);
  let fill = $derived(usage?.window ? Math.min(1, usage.context / usage.window) : null);
  let attached = $derived(attachments[thread.id] ?? []);
  let sendable = $derived(!preparing && (!!(drafts[thread.id] ?? "").trim() || attached.length > 0));

  // Only these restart the view: the thread object itself is new at every status change.
  let tid = $derived(thread.id);
  let tlaunch = $derived(thread.launch);

  // A new launch (resume, move) or another thread: start over and attach again. Events wait in
  // a queue and are drawn once per frame, however many arrive.
  $effect(() => {
    const id = tid;
    void tlaunch;
    const c = new Chat();
    chat = c;
    shown.chat = c;
    open = {};
    viewing = null;
    limit = PAGE;
    stick = true;
    let queue: any[] = [];
    let frame = 0;
    let gone = false;
    const flush = () => {
      frame = 0;
      const batch = queue;
      queue = [];
      for (const v of batch) c.feed(v);
      follow();
    };
    attach(id, (batch) => {
      if (gone) return;
      for (const v of batch) queue.push(v);
      if (!frame) frame = requestAnimationFrame(flush);
    }).catch(() => {
      // Nothing to show yet.
    });
    return () => {
      gone = true;
      if (frame) cancelAnimationFrame(frame);
      api.detach(id).catch(() => {});
      if (shown.chat === c) shown.chat = null;
    };
  });

  async function follow() {
    if (!stick) return;
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight });
  }

  function onScroll() {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 40;
  }

  async function showEarlier() {
    const before = scroller.scrollHeight;
    limit += PAGE;
    await tick();
    scroller.scrollTop += scroller.scrollHeight - before;
  }

  async function send() {
    const id = thread.id;
    const text = (drafts[id] ?? "").trim();
    const pictures = attachments[id] ?? [];
    if (preparing || (!text && !pictures.length)) return;
    try {
      await api.send(id, text, pictures.map(({ mediaType, data }) => ({ mediaType, data })));
      drafts[id] = "";
      attachments[id] = [];
      stick = true;
      await tick();
      grow();
      follow();
    } catch (e) {
      showError(e);
    }
  }

  /** Pictures on the clipboard go to the box; words are pasted by the box itself. */
  async function onPaste(e: ClipboardEvent) {
    const files = [...(e.clipboardData?.items ?? [])].filter((i) => i.kind === "file" && i.type.startsWith("image/")).map((i) => i.getAsFile()).filter((f) => f !== null);
    if (!files.length) return;
    e.preventDefault();
    const id = thread.id;
    preparing++;
    try {
      for (const f of files) {
        const ready = await prepare(f);
        attachments[id] = [...(attachments[id] ?? []), ready];
      }
    } catch (err) {
      showError(err);
    } finally {
      preparing--;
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

  /** A tool's input, without what is already on its line. */
  function inputText(input: any): string {
    const s = JSON.stringify(input, null, 2);
    return s.length > 20000 ? s.slice(0, 20000) + "\n…" : s;
  }
</script>

<section class="chat">
  <div class="scroll" bind:this={scroller} onscroll={onScroll}>
    <div class="column">
      <h1 class="title selectable">{thread.title}</h1>
      {#if hidden > 0}
        <button class="earlier" onclick={showEarlier}>Show earlier ({hidden} more)</button>
      {/if}
      {#if thread.task && !chat.items.some((i) => i.kind === "user")}
        <div class="user"><div class="bubble selectable">{thread.task}</div></div>
      {/if}
      {#if !chat.items.length && !thread.task}
        <div class="bare"><BurstIcon size={48} /></div>
      {/if}
      {#each visible as it (it.key)}
        {#if it.kind === "user"}
          <div class="user">
            {#if it.pictures.length}<Thumbs pictures={it.pictures} open={look} />{/if}
            {#if it.text}<div class="bubble selectable">{it.text}</div>{/if}
          </div>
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
        {:else if it.kind === "tool" && it.gallery}
          <Gallery gallery={it.gallery} open={look} />
        {:else if it.kind === "tool"}
          <div class="tool-call" class:err={it.error}>
            <button class="fold" onclick={() => toggle(it)}>
              <span class="mark" class:pending={it.result === undefined}></span>
              <span class="what"><b>{it.name}</b> <span class="arg">{toolSummary(it.name, it.input)}</span></span>
              {#if it.steps.length}<span class="steps">{it.steps.length} step{it.steps.length === 1 ? "" : "s"}</span>{/if}
              <span class="chev" class:down={open[it.key]}><Icon name="chevron" size={14} /></span>
            </button>
            {#if it.steps.length && (it.result === undefined || open[it.key])}
              <div class="sub">
                {#each open[it.key] ? it.steps : it.steps.slice(-3) as s, i (i)}
                  <div class="step"><b>{s.name}</b> <span class="arg">{s.summary}</span></div>
                {/each}
              </div>
            {/if}
            {#if it.pictures?.length}
              <div class="read"><Thumbs pictures={it.pictures} open={look} /></div>
            {/if}
            {#if open[it.key]}
              <div class="detail selectable">
                <pre>{inputText(it.input)}</pre>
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
            <div class="turn">{seconds(it.ms)}</div>
          {/if}
        {:else if it.kind === "note"}
          <div class="note selectable">{it.text}</div>
        {/if}
      {/each}
      {#if working && !ended}
        <div class="working"><span class="dot running"></span>{thread.status === "starting" ? "Starting…" : "Working…"}</div>
      {/if}
    </div>
  </div>

  <div class="composer">
    {#if ended}
      <div class="ended">
        <span>{thread.archived ? "Archived." : "This session has ended."} Resuming starts it again{thread.archived ? " and takes it out of the archive" : ""}.</span>
        <button class="btn primary" onclick={() => api.resume(thread.id).catch(showError)}>Resume</button>
      </div>
      <div class="under"><ConfigBar {thread} /></div>
    {:else}
      <div class="box">
        {#if attached.length}
          <div class="attached">
            {#each attached as a, i (a)}
              <span>
                <img src={a.url} alt="Pasted, to send" />
                <button class="remove" title="Take this picture out" onclick={() => (attachments[thread.id] = attached.filter((_, k) => k !== i))}>✕</button>
              </span>
            {/each}
          </div>
        {/if}
        <textarea
          bind:this={input}
          bind:value={drafts[thread.id]}
          rows="1"
          placeholder={working ? "Write while it works: sent after this step" : `Message Thread #${thread.number} on ${accountLabel(thread.account)}`}
          onkeydown={onKey}
          onpaste={onPaste}
          oninput={grow}
        ></textarea>
        <div class="row">
          <ConfigBar {thread} />
          <span class="grow"></span>
          {#if usage && usage.context > 0}
            <span
              class="ctx"
              class:warn={fill !== null && fill > 0.8}
              title="Context: {usage.context.toLocaleString()} tokens{usage.window ? ` of ${usage.window.toLocaleString()}` : ''}. Claude Code compacts it on its own when it is nearly full.{usage.cost ? ` This session so far: $${usage.cost.toFixed(2)}.` : ''}"
            >
              {#if fill !== null}<span class="meter"><span style:width="{fill * 100}%"></span></span>{/if}
              {tokens(usage.context)}{#if usage.window}{" / "}{tokens(usage.window)}{/if}
            </span>
          {/if}
          {#if working}
            <button class="round stop" title="Stop this turn (Esc)" onclick={() => api.interrupt(thread.id).catch(showError)}>
              <Icon name="stop" size={14} />
            </button>
          {/if}
          <button class="round" title="Send (Enter)" disabled={!sendable} onclick={send}><Icon name="send" size={16} /></button>
        </div>
      </div>
    {/if}
  </div>
</section>

{#if viewing}
  <Viewer pictures={viewing.pictures} start={viewing.at} close={() => (viewing = null)} />
{/if}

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
    max-width: 760px;
    margin: 0 auto;
    padding: 12px 28px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .user {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
    margin: 6px 0;
  }
  .read {
    margin: 2px 0 8px 21px;
  }
  .attached {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 10px 12px 0;
  }
  .attached span {
    position: relative;
  }
  .attached img {
    display: block;
    height: 64px;
    max-width: 140px;
    object-fit: contain;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--panel);
  }
  .remove {
    position: absolute;
    top: -6px;
    right: -6px;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 50%;
    background: var(--paper);
    color: var(--ink-2);
    font-size: 10px;
    cursor: pointer;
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
    max-width: 760px;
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
    padding: 2px 8px 8px 6px;
  }
  .grow {
    flex: 1;
  }
  .under {
    max-width: 760px;
    margin: 4px auto 0;
  }
  .title {
    font-family: var(--display);
    font-weight: 700;
    font-size: 26px;
    text-align: center;
    margin: 18px 0 14px;
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  .bare {
    display: flex;
    justify-content: center;
    padding: 48px 0 8px;
    opacity: 0.85;
  }
  .round {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: none;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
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
  .earlier {
    align-self: center;
    border: 1px solid var(--line);
    background: var(--paper);
    color: var(--ink-2);
    border-radius: 8px;
    padding: 4px 12px;
    cursor: pointer;
    font-size: 12.5px;
  }
  .earlier:hover {
    background: var(--panel);
  }
  .steps {
    font-size: 11.5px;
    color: var(--muted);
    flex: none;
  }
  .sub {
    margin: 0 0 4px 24px;
    padding-left: 10px;
    border-left: 2px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .step {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .step b {
    font-weight: 600;
  }
  .ctx {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    flex: none;
    margin-right: 4px;
  }
  .ctx.warn {
    color: var(--warning);
  }
  .meter {
    width: 44px;
    height: 4px;
    border-radius: 2px;
    background: var(--sunken);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--muted);
  }
  .ctx.warn .meter span {
    background: var(--warning);
  }
</style>

