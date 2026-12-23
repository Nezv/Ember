<script module lang="ts">
  import type { Attached } from "./pictures";
  /** Pictures waiting in each box; what is typed is kept on this device too (localStorage). */
  const waiting: Record<string, Attached[]> = {};
</script>

<script lang="ts">
  // The message box, the same for every chat: the words, and under them what the chat runs on, how full its
  // context is, and the arrow. Pictures are pasted, dropped or shared into it; "/" offers the session's
  // own commands. While the chat works the arrow is Stop; with something written it is the arrow again, and
  // the message is taken in after the step it is on.
  import { tick } from "svelte";
  import Icon from "@shell/Icon.svelte";
  import type { Setup } from "./catalog";
  import type { Command } from "./chat.svelte";
  import Controls from "./Controls.svelte";
  import type { Picture } from "./ipc";
  import { prepare } from "./pictures";
  import { app, shell, showError } from "./store.svelte";
  import { nextItem } from "./words";

  let {
    id,
    placeholder,
    send,
    stop,
    working = false,
    commands = [],
    focus = false,
    setup,
    change,
    open = false,
    context = { used: 0, of: null },
  }: {
    /** Whose draft it is. */
    id: string;
    placeholder: string;
    send: (text: string, images: Picture[]) => Promise<unknown>;
    stop?: () => void;
    working?: boolean;
    commands?: Command[];
    focus?: boolean;
    /** What the chat runs on, and what changes it. */
    setup: Setup;
    change: (s: Setup) => void;
    /** The chat is open already. */
    open?: boolean;
    context?: { used: number; of: number | null; see?: () => void };
  } = $props();

  const touch = window.matchMedia("(pointer: coarse)").matches;
  const draftKey = (id: string) => `draft:${id}`;
  let text = $state("");
  let attached = $state<Attached[]>([]);
  let preparing = $state(0);
  let sending = $state(false);
  let box: HTMLTextAreaElement | undefined = $state();
  let tall = $state(false);
  let at = $state(0);

  /** Begins a message with these words. */
  export function begin(words: string) {
    text = words;
    typed();
    box?.focus();
  }

  // On a phone the keyboard takes half the screen: the header and the bars make room while it is up.
  let whole = innerHeight;
  function room() {
    whole = Math.max(whole, innerHeight);
    app.writing = shell.narrow && document.activeElement === box && innerHeight < whole - 120;
  }
  $effect(() => () => (app.writing = false));

  // Another chat: its own draft, and the focus. Only then: `id` is read anew at every step a thread takes.
  let whose = $derived(id);
  $effect(() => {
    const mine = whose;
    text = localStorage.getItem(draftKey(mine)) ?? "";
    attached = waiting[mine] ?? [];
    void tick().then(() => {
      grow();
      if (focus && !touch) box?.focus();
    });
    return () => {
      waiting[mine] = attached;
    };
  });

  let ready = $derived(!preparing && !sending && (!!text.trim() || attached.length > 0));
  /** The commands that match what is typed after "/". */
  let offered = $derived.by(() => {
    const m = /^\/(\S*)$/.exec(text);
    if (!m) return [];
    const q = m[1].toLowerCase();
    const list = commands.filter((c) => c.name.toLowerCase().includes(q));
    return list.sort((a, b) => Number(b.name.startsWith(q)) - Number(a.name.startsWith(q))).slice(0, 8);
  });

  /** A new line in a list goes on with it. */
  function listed(e: Event) {
    if ((e as InputEvent).inputType !== "insertLineBreak" || !box) return;
    const pos = box.selectionStart;
    const before = text.slice(0, pos - 1);
    const line = before.slice(before.lastIndexOf("\n") + 1);
    const next = nextItem(line);
    if (next === null) return;
    const head = next ? text.slice(0, pos) + next : text.slice(0, pos - 1 - line.length);
    text = head + text.slice(pos);
    void tick().then(() => box?.setSelectionRange(head.length, head.length));
  }

  function typed() {
    at = 0;
    if (text) localStorage.setItem(draftKey(id), text);
    else localStorage.removeItem(draftKey(id));
    grow();
  }

  function grow() {
    if (!box) return;
    box.style.height = "auto";
    box.style.height = Math.min(box.scrollHeight, tall ? innerHeight * 0.5 : 136) + "px";
  }

  async function go() {
    if (!ready) return;
    const mine = id;
    const said = text.trim();
    const pictures = attached;
    sending = true;
    try {
      await send(said, pictures.map(({ mediaType, data }) => ({ mediaType, data })));
      localStorage.removeItem(draftKey(mine));
      delete waiting[mine];
      if (id === mine) {
        text = "";
        attached = [];
        await tick();
        grow();
      }
    } catch (e) {
      showError(e);
    } finally {
      sending = false;
    }
  }

  async function take(list: Iterable<File>) {
    const pictures = [...list].filter((f) => f.type.startsWith("image/"));
    if (!pictures.length) return;
    preparing++;
    try {
      for (const f of pictures) attached = [...attached, await prepare(f)];
    } catch (e) {
      showError(e);
    } finally {
      preparing--;
    }
  }

  function onPaste(e: ClipboardEvent) {
    const pictures = [...(e.clipboardData?.items ?? [])].filter((i) => i.kind === "file" && i.type.startsWith("image/")).map((i) => i.getAsFile()).filter((f) => f !== null);
    if (!pictures.length) return;
    e.preventDefault();
    void take(pictures);
  }

  function put(c: Command) {
    text = `/${c.name} `;
    typed();
    box?.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (offered.length && ["ArrowDown", "ArrowUp", "Tab"].includes(e.key)) {
      e.preventDefault();
      if (e.key === "Tab") put(offered[at]);
      else at = (at + (e.key === "ArrowDown" ? 1 : -1) + offered.length) % offered.length;
    } else if (e.key === "Enter" && !e.shiftKey && !e.isComposing && !touch) {
      e.preventDefault();
      if (offered.length && offered[at].name !== text.slice(1)) put(offered[at]);
      else void go();
    } else if (e.key === "Escape" && working) stop?.();
  }

  // Pictures from the phone's keyboard or its share menu (the Android frame hands them over).
  $effect(() => {
    const got = (e: Event) => {
      const d = (e as CustomEvent<{ text?: string; files?: File[] }>).detail;
      if (d.text) {
        text = text ? `${text}\n${d.text}` : d.text;
        typed();
      }
      if (d.files) void take(d.files);
    };
    window.addEventListener("workstation-share", got);
    return () => window.removeEventListener("workstation-share", got);
  });
</script>

<svelte:window onresize={room} />

<div class="composer">
  {#if text.length >= 120 || text.split("\n").length > 2 || tall}
    <div class="above"><button class="pill" onclick={() => ((tall = !tall), void tick().then(grow))}>{tall ? "⤡ Compact" : "⤢ Expand"}</button></div>
  {/if}
  {#if attached.length || preparing}
    <div class="attached">
      {#each attached as a, i (a)}
        <button class="remove" title="Take this picture out" onclick={() => (attached = attached.filter((_, k) => k !== i))}><img src={a.url} alt="To send" /></button>
      {/each}
      {#if preparing}<span>…</span>{/if}
    </div>
  {/if}
  <div class="box" role="group" aria-label="Message" ondragover={(e) => e.preventDefault()} ondrop={(e) => (e.preventDefault(), void take(e.dataTransfer?.files ?? []))}>
    {#if offered.length}
      <div class="commands" role="listbox">
        {#each offered as c, i (c.name)}
          <button role="option" aria-selected={i === at} class:on={i === at} onclick={() => put(c)}><b>/{c.name}</b> <span>{c.about}</span></button>
        {/each}
      </div>
    {/if}
    <textarea bind:this={box} bind:value={text} rows="1" {placeholder} onkeydown={onKey} onpaste={onPaste} oninput={(e) => (listed(e), typed())} onfocus={() => setTimeout(room, 350)} onblur={() => (app.writing = false)} enterkeyhint={touch ? "enter" : "send"}></textarea>
    <div class="under">
      <Controls {setup} {change} {open} {context} locked={working} />
      {#if working && stop && !text.trim() && !attached.length}
        <button class="send stop" title="Stop" onclick={stop}><i></i></button>
      {:else}
        <!-- Pressed without taking the focus: the keyboard stays, and nothing moves under the finger. -->
        <button class="send" title={working ? "Send: it takes it in after this step" : "Send"} disabled={!ready} onpointerdown={(e) => e.preventDefault()} onclick={go}><Icon name="send" size={19} stroke={2.2} /></button>
      {/if}
    </div>
  </div>
</div>

<style>
  .composer {
    width: 100%;
    max-width: var(--col, 784px);
    margin: 0 auto;
    padding: 3px 14px 12px;
    flex: none;
  }
  .box {
    position: relative;
    background: var(--surface);
    border: 1px solid var(--rule);
    border-radius: 22px;
    padding: 8px 9px 8px 10px;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.06);
  }
  .box:focus-within {
    border-color: var(--muted);
  }
  .under {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-top: 4px;
  }
  .stop i {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: currentColor;
  }
  textarea {
    display: block;
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    color: var(--ink);
    font: var(--f15-5)/1.4 var(--sans);
    padding: 6px 8px;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  .send {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    border: none;
    display: grid;
    place-items: center;
    background: var(--ink);
    color: var(--paper);
    cursor: pointer;
    flex: none;
  }
  .send:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .above {
    display: flex;
    justify-content: flex-end;
    padding: 0 2px 5px;
  }
  .commands {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(100% + 6px);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
    box-shadow: var(--shadow);
    padding: 5px;
    z-index: 5;
  }
  .commands button {
    display: block;
    width: 100%;
    text-align: left;
    border: none;
    background: none;
    border-radius: 11px;
    padding: 8px 10px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font: var(--f12-5) var(--sans);
  }
  .commands .on,
  .commands button:hover {
    background: var(--panel);
  }
  .commands span {
    color: var(--muted);
  }
  .attached {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 0 4px 6px;
  }
  .remove {
    border: none;
    background: none;
    padding: 0;
    cursor: pointer;
  }
  .attached img {
    display: block;
    width: 76px;
    height: 68px;
    object-fit: cover;
    border-radius: 12px;
  }
  @media (max-width: 760px) {
    /* Smaller, and the page zooms in on the box. */
    textarea {
      font-size: var(--f16);
    }
  }
</style>
