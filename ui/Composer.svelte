<script module lang="ts">
  import type { Attached } from "./pictures";
  /** Pictures waiting in each box; what is typed is kept on this device too (localStorage). */
  const waiting: Record<string, Attached[]> = {};
</script>

<script lang="ts">
  // The message box, the same for every chat: words, pictures (pasted, dropped, picked), the
  // session's own commands after "/", what it runs on, send and stop. While the chat works a
  // message is taken in after the step it is on.
  import { tick, type Snippet } from "svelte";
  import Icon from "@shell/Icon.svelte";
  import type { Setup } from "./catalog";
  import type { Command } from "./chat.svelte";
  import Controls from "./Controls.svelte";
  import type { Picture } from "./ipc";
  import { nextItem, prepare } from "./pictures";
  import { showError } from "./store.svelte";

  let {
    id,
    placeholder,
    setup,
    change,
    send,
    stop,
    working = false,
    open = false,
    commands = [],
    focus = false,
    extra,
  }: {
    /** Whose draft it is. */
    id: string;
    placeholder: string;
    setup: Setup;
    change: (s: Setup) => void;
    send: (text: string, images: Picture[]) => Promise<unknown>;
    stop?: () => void;
    working?: boolean;
    open?: boolean;
    commands?: Command[];
    focus?: boolean;
    /** Beside the controls (the context's meter). */
    extra?: Snippet;
  } = $props();

  const touch = window.matchMedia("(pointer: coarse)").matches;
  const draftKey = (id: string) => `draft:${id}`;
  let text = $state("");
  let attached = $state<Attached[]>([]);
  let preparing = $state(0);
  let sending = $state(false);
  let box: HTMLTextAreaElement | undefined = $state();
  let files: HTMLInputElement | undefined = $state();
  let at = $state(0);

  // Another chat: its own draft.
  $effect(() => {
    const mine = id;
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
    box.style.height = Math.min(box.scrollHeight, 260) + "px";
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

<div
  class="box"
  role="group"
  aria-label="Message"
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => {
    e.preventDefault();
    void take(e.dataTransfer?.files ?? []);
  }}
>
  {#if offered.length}
    <div class="commands" role="listbox">
      {#each offered as c, i (c.name)}
        <button role="option" aria-selected={i === at} class:on={i === at} onclick={() => put(c)}><b>/{c.name}</b> <span>{c.about}</span></button>
      {/each}
    </div>
  {/if}
  {#if attached.length || preparing}
    <div class="attached">
      {#each attached as a, i (a)}
        <span>
          <img src={a.url} alt="To send" />
          <button class="remove" title="Take this picture out" onclick={() => (attached = attached.filter((_, k) => k !== i))}>✕</button>
        </span>
      {/each}
      {#if preparing}<span class="wait">…</span>{/if}
    </div>
  {/if}
  <textarea bind:this={box} bind:value={text} rows="1" {placeholder} onkeydown={onKey} onpaste={onPaste} oninput={(e) => (listed(e), typed())} enterkeyhint={touch ? "enter" : "send"}></textarea>
  <div class="row">
    <button class="tool add" title="Add pictures" onclick={() => files?.click()}><Icon name="plus" size={17} /></button>
    <input bind:this={files} type="file" accept="image/*" multiple hidden onchange={(e) => (void take([...(e.currentTarget.files ?? [])]), (e.currentTarget.value = ""))} />
    <Controls {setup} {change} locked={working} {open} />
    <span class="grow"></span>
    {@render extra?.()}
    {#if working && stop}
      <button class="round stop" title="Stop this turn (Esc)" onclick={stop}><Icon name="stop" size={14} /></button>
    {/if}
    <button class="round send" title={working ? "Send: it takes it in after this step" : "Send"} disabled={!ready} onclick={go}><Icon name="send" size={16} /></button>
  </div>
</div>

<style>
  .box {
    position: relative;
    max-width: 760px;
    margin: 0 auto;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 16px;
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
    gap: 4px;
    padding: 2px 8px 8px 8px;
  }
  .grow {
    flex: 1;
  }
  .add {
    color: var(--muted);
    align-self: flex-start;
  }
  .round {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    border: none;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
    cursor: pointer;
    flex: none;
    align-self: flex-end;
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
  .commands {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(100% + 6px);
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: var(--shadow);
    padding: 4px;
    z-index: 5;
  }
  .commands button {
    display: block;
    width: 100%;
    text-align: left;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 6px 10px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12.5px;
  }
  .commands .on,
  .commands button:hover {
    background: var(--sunken);
  }
  .commands span {
    color: var(--muted);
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
    width: 20px;
    height: 20px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 50%;
    background: var(--paper);
    color: var(--ink-2);
    font-size: 10px;
    cursor: pointer;
  }
  .wait {
    align-self: center;
    color: var(--muted);
  }
  @media (max-width: 760px) {
    textarea {
      font-size: 16px;
      max-height: 38vh;
    }
    .round {
      width: 38px;
      height: 38px;
      border-radius: 12px;
    }
  }
</style>
