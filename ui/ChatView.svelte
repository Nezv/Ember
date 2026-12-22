<script lang="ts">
  // One chat, whatever it runs on: the conversation, what it is doing now, and the message box.
  // Built for long work: events are drawn once per frame, runs of steps fold into a line, only the
  // last part of a long conversation is in the page, and a chat no longer shown stops streaming.
  import { tick } from "svelte";
  import Activity from "./Activity.svelte";
  import AskCard from "./AskCard.svelte";
  import BurstIcon from "./BurstIcon.svelte";
  import { Chat, type Item } from "./chat.svelte";
  import Composer from "./Composer.svelte";
  import { pieces } from "./dispatch";
  import DispatchCard from "./DispatchCard.svelte";
  import Gallery from "./Gallery.svelte";
  import Icon from "@shell/Icon.svelte";
  import { api, attach, type ThreadInfo } from "./ipc";
  import Markdown from "./Markdown.svelte";
  import type { Shot } from "./pictures";
  import { isSeat, isWorking } from "./projects";
  import Steps from "./Steps.svelte";
  import { app, change, clock, openThread, setupOf, shell, showError, tokens } from "./store.svelte";
  import Thumbs from "./Thumbs.svelte";
  import Viewer from "./Viewer.svelte";

  let { thread }: { thread: ThreadInfo } = $props();

  /** Items in the page at first; "Show earlier" adds as many again. */
  const PAGE = 140;

  let chat = $state.raw(new Chat());
  let loaded = $state(false);
  let scroller: HTMLDivElement;
  let stick = $state(true);
  let limit = $state(PAGE);
  let earlier = $state(false);
  /** The pictures open over the window, and the one shown first. */
  let viewing = $state<{ pictures: Shot[]; at: number } | null>(null);
  const look = (pictures: Shot[], at: number) => (viewing = { pictures, at });

  let working = $derived(thread.busy || thread.status === "running" || thread.status === "starting" || thread.status === "attention");
  let hidden = $derived(Math.max(0, chat.items.length - limit));
  let more = $derived(hidden > 0 || chat.from > chat.first);
  let usage = $derived(thread.usage);
  let fill = $derived(usage?.window ? Math.min(1, usage.context / usage.window) : null);
  let wake = $derived(app.wakes.find((w) => w.thread === thread.id));

  type Row = { key: string; item: Item } | { key: string; steps: Item[] };
  /** The items, runs of plain steps put together. */
  let rows = $derived.by(() => {
    const out: Row[] = [];
    for (const it of hidden > 0 ? chat.items.slice(hidden) : chat.items) {
      const plain = it.kind === "thinking" || (it.kind === "tool" && !it.gallery && !it.card && it.name !== "AskUserQuestion" && it.name !== "ExitPlanMode");
      if (it.kind === "tool" && (it.name === "AskUserQuestion" || it.name === "ExitPlanMode")) continue;
      const last = out[out.length - 1];
      if (!plain) out.push({ key: it.key, item: it });
      else if (last && "steps" in last) last.steps.push(it);
      else out.push({ key: `s${it.key}`, steps: [it] });
    }
    return out;
  });

  // Only these restart the view: the thread object itself is new at every status change.
  let tid = $derived(thread.id);
  let tlaunch = $derived(thread.launch);

  // A new launch (resume, move, another provider) or another thread: start over and attach again.
  // Events wait in a queue and are drawn once per frame, however many arrive.
  $effect(() => {
    const id = tid;
    void tlaunch;
    chat = new Chat();
    loaded = false;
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
      for (const v of batch) chat.feed(v);
      loaded = true;
      void follow();
    };
    attach(id, (batch) => {
      if (gone) return;
      queue.push(...batch);
      if (!frame) frame = requestAnimationFrame(flush);
    }).catch((e) => !gone && showError(e));
    return () => {
      gone = true;
      if (frame) cancelAnimationFrame(frame);
      api.detach(id).catch(() => {});
    };
  });

  async function follow() {
    if (!stick) return;
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight });
  }

  function onScroll() {
    stick = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 60;
  }

  async function showEarlier() {
    if (earlier) return;
    earlier = true;
    const before = scroller.scrollHeight;
    try {
      if (hidden > 0) limit += PAGE;
      else {
        const r = await api.earlier(thread.id, chat.from, 400);
        chat = chat.withEarlier(r.from, r.events);
        limit += PAGE;
      }
      await tick();
      scroller.scrollTop += scroller.scrollHeight - before;
    } catch (e) {
      showError(e);
    } finally {
      earlier = false;
    }
  }

  // The dock and the box grow and shrink under the conversation: the end stays in sight.
  let column: HTMLDivElement;
  $effect(() => {
    const o = new ResizeObserver(() => void follow());
    o.observe(column);
    o.observe(scroller);
    return () => o.disconnect();
  });

  function seconds(ms?: number) {
    if (!ms) return "";
    const s = ms / 1000;
    return s < 60 ? `${s.toFixed(s < 10 ? 1 : 0)} s` : `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
  }

  /** The thread a notice is about ("Thread #12 …"), to open it. */
  const about = (head: string) => {
    const n = Number(/Thread #(\d+)/.exec(head)?.[1]);
    return app.threads.find((t) => t.number === n);
  };
  const cardByKey = (key: string) => Object.values(app.cards).find((c) => c.key === key);
</script>

<section class="chat" data-thread={thread.id} data-loaded={loaded}>
  <div class="scroll" bind:this={scroller} onscroll={onScroll}>
    <div class="column" bind:this={column}>
      {#if more}
        <button class="earlier" disabled={earlier} onclick={showEarlier}>{earlier ? "…" : "Show earlier"}</button>
      {:else if !isSeat(thread) && !shell.narrow}
        <h1 class="title selectable">{thread.title}</h1>
      {/if}
      {#if loaded && !chat.items.length}
        <div class="bare"><BurstIcon size={44} /></div>
      {/if}
      {#each rows as r, i (r.key)}
        {#if "steps" in r}
          <Steps items={r.steps} going={working && i === rows.length - 1} {look} />
        {:else if r.item.kind === "user"}
          <div class="user">
            {#if r.item.pictures.length}<Thumbs pictures={r.item.pictures} open={look} />{/if}
            {#if r.item.text}<div class="bubble selectable">{r.item.text}</div>{/if}
          </div>
        {:else if r.item.kind === "text"}
          <div class="said" class:live={r.item.live}>
            {#each pieces(thread.id, r.item.text) as p, k (k)}
              {#if "text" in p}<Markdown text={p.text} folder={thread.cwd} />
              {:else}
                {@const c = cardByKey(p.key)}
                {#if c}<DispatchCard card={c} />{/if}
              {/if}
            {/each}
          </div>
        {:else if r.item.kind === "tool" && r.item.gallery}
          <Gallery gallery={r.item.gallery} open={look} />
        {:else if r.item.kind === "tool" && r.item.card}
          {@const c = app.cards[r.item.card]}
          {#if c}<DispatchCard card={c} />{:else}<div class="note">Card {r.item.card} is no longer kept.</div>{/if}
        {:else if r.item.kind === "ask"}
          {@const ask = r.item}
          <AskCard {ask} answer={(said) => api.answer(thread.id, ask.ask, said).catch(showError)} />
        {:else if r.item.kind === "notice"}
          {@const n = r.item}
          {@const t = about(n.head)}
          <details class="notice">
            <summary><span class="dot {t?.status ?? ''}"></span>{n.head}</summary>
            {#if n.body}<div class="told"><Markdown text={n.body} folder={thread.cwd} /></div>{/if}
            {#if t}<button class="btn" onclick={() => openThread(t.id)}>Open #{t.number}</button>{/if}
          </details>
        {:else if r.item.kind === "turn"}
          {#if r.item.error}<div class="note err selectable">{r.item.text}</div>
          {:else if r.item.ms}<div class="turn">{seconds(r.item.ms)}</div>{/if}
        {:else if r.item.kind === "note"}
          <div class={r.item.mark ? "divider" : "note selectable"}>{r.item.text}</div>
        {/if}
      {/each}
    </div>
    {#if !stick}
      <button class="down" title="To the end" onclick={() => ((stick = true), void follow())}><Icon name="chevron" size={18} /></button>
    {/if}
  </div>

  <div class="composer">
    {#if wake}
      <div class="wake">
        <span>Goes on by itself at <b>{clock(wake.at)}</b>: {wake.why}.</span>
        <button class="btn" onclick={() => api.cancelWake(thread.id).catch(showError)}>Don't</button>
      </div>
    {/if}
    <Activity {chat} {thread} {working} />
    <Composer
      id="t{thread.id}"
      placeholder={working ? "Write while it works" : thread.status === "exited" ? "A message starts it again" : "Message"}
      setup={setupOf(thread)}
      change={(s) => void change(thread, s)}
      send={async (text, images) => {
        await api.send(thread.id, text, images);
        stick = true;
        void follow();
      }}
      stop={() => api.interrupt(thread.id).catch(showError)}
      {working}
      open
      commands={chat.commands}
      focus
    >
      {#snippet extra()}
        {#if usage && usage.context > 0 && (!shell.narrow || (fill ?? 0) > 0.6)}
          <button
            class="ctx"
            class:warn={fill !== null && fill > 0.8}
            title="Context: {usage.context.toLocaleString()} tokens{usage.window ? ` of ${usage.window.toLocaleString()}` : ''}. It is compacted by itself when nearly full.{usage.cost ? ` So far $${usage.cost.toFixed(2)} at the API's prices.` : ''} Click: what was sent"
            onclick={() => (app.sent = thread.id)}
          >
            {#if fill !== null}<span class="meter"><span style:width="{fill * 100}%"></span></span>{/if}
            {tokens(usage.context)}
          </button>
        {/if}
      {/snippet}
    </Composer>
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
    overscroll-behavior: contain;
    position: relative;
  }
  .column {
    max-width: 760px;
    margin: 0 auto;
    padding: 12px 28px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .down {
    position: sticky;
    bottom: 10px;
    left: 50%;
    transform: translateX(-50%);
    width: 34px;
    height: 34px;
    border-radius: 50%;
    border: 1px solid var(--line);
    background: var(--paper);
    box-shadow: var(--shadow);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .user {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
    margin: 8px 0 4px;
  }
  .bubble {
    max-width: 85%;
    background: var(--sunken);
    border-radius: 16px;
    padding: 8px 14px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.55;
  }
  .said {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .said.live :global(.md:last-child > :last-child)::after {
    content: "";
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-left: 4px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1s ease-in-out infinite;
  }
  .turn {
    align-self: flex-end;
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    margin-top: -6px;
  }
  .note {
    align-self: center;
    font-size: 12px;
    color: var(--muted);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 5px 12px;
    max-width: 100%;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .note.err {
    color: var(--critical);
    align-self: stretch;
  }
  .divider {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
    color: var(--muted);
    margin: 8px 0;
  }
  .divider::before,
  .divider::after {
    content: "";
    flex: 1;
    border-top: 1px solid var(--line);
  }
  .notice {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    padding: 8px 12px;
    font-size: 12.5px;
  }
  .notice summary {
    display: flex;
    align-items: center;
    gap: 9px;
    cursor: pointer;
    list-style: none;
    overflow-wrap: anywhere;
  }
  .notice .btn {
    margin-top: 8px;
    padding: 3px 10px;
  }
  .told {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  .composer {
    padding: 8px 28px 16px;
  }
  .wake {
    max-width: 760px;
    margin: 0 auto 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 12.5px;
    color: var(--ink-2);
    border: 1px solid var(--line);
    border-radius: 14px;
    padding: 6px 8px 6px 14px;
  }
  .title {
    font-family: var(--display);
    font-weight: 700;
    font-size: 24px;
    text-align: center;
    margin: 18px 0 12px;
    overflow-wrap: anywhere;
  }
  .bare {
    display: flex;
    justify-content: center;
    padding: 48px 0 8px;
    opacity: 0.85;
  }
  .earlier {
    align-self: center;
    border: 1px solid var(--line);
    background: var(--paper);
    color: var(--ink-2);
    border-radius: 10px;
    padding: 5px 14px;
    cursor: pointer;
    font-size: 12.5px;
  }
  .ctx {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 4px 6px;
    font-size: 11.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    flex: none;
  }
  .ctx:hover {
    background: var(--panel);
  }
  .ctx.warn {
    color: var(--ink);
  }
  .meter {
    width: 34px;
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
    background: var(--ink);
  }
  @media (max-width: 760px) {
    .column {
      padding: 10px 16px 14px;
    }
    .composer {
      padding: 6px 10px calc(10px + env(safe-area-inset-bottom));
    }
    .bubble {
      max-width: 90%;
      font-size: 15px;
    }
    .said {
      font-size: 15px;
    }
    .title {
      font-size: 20px;
      margin: 8px 0;
    }
    .meter {
      display: none;
    }
  }
</style>
