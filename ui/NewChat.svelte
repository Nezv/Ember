<script lang="ts">
  // A new chat: the page when no thread is open. The symbol in the middle, and at the bottom
  // a message box like a thread's — with the account, the kind and item (or fix), a short
  // name, and the model/effort for new threads (ConfigBar with no thread). Sending the
  // first message starts the thread on it; sending with none starts an empty, waiting one.
  // Nothing is picked for the person: the kind first, then the id. A folder in no project
  // has no fixes: with no plan either, the name is all.
  import { onMount } from "svelte";
  import Icon from "@shell/Icon.svelte";
  import BurstIcon from "./BurstIcon.svelte";
  import ConfigBar from "./ConfigBar.svelte";
  import { api, settings, type PlanItem } from "./ipc";
  import { pickerFixes, pickerItems, startError, suggestName, takeTyped, type Kind } from "./projects";
  import { accountLabel, app, keep, newOn, projectName, root, showError, startThread } from "./store.svelte";

  let dir = $derived(root());
  let itemsAll = $state<PlanItem[]>([]);
  let fixesAll = $state<PlanItem[]>([]);
  let nextFix = $state<string | null>(null);
  let loaded = $state(false);

  let account = $state(newOn());
  let kind = $state<Kind | null>(null);
  let query = $state("");
  let item = $state<string | null>(null);
  let name = $state("");
  let nameTyped = $state(false);
  let draft = $state("");
  let starting = $state(false);
  let input = $state<HTMLTextAreaElement>();

  let hasPlan = $derived(itemsAll.length > 0);
  let canFix = $derived(nextFix !== null);
  let items = $derived(pickerItems(itemsAll, query));
  let fixes = $derived(pickerFixes(fixesAll, query));
  let wrong = $derived(startError({ kind, id: item, name, hasPlan, canFix }));
  const listed = (id: string) => fixesAll.some((f) => f.id === id);
  let showNewFix = $derived(!!nextFix && !listed(nextFix) && (item === nextFix || `${nextFix} new fix`.toLowerCase().includes(query.trim().toLowerCase())));
  let isNewFix = $derived(kind === "fix" && item !== null && !listed(item));
  let firstLine = $derived(draft.split("\n").find((l) => l.trim())?.trim() ?? "");

  const accounts = $derived(settings()?.accounts ?? []);
  const STATE: Record<string, string> = { x: "done", "~": "started", " ": "open" };
  const FIX_STATE: Record<string, string> = { x: "merged", "~": "started", " ": "open" };

  // A new project: its own choices, loaded afresh (the message too).
  $effect(() => {
    const d = dir;
    void (async () => {
      try {
        const [items, fx] = await Promise.all([api.planItems(d), api.fixes(d)]);
        if (d !== dir) return;
        itemsAll = items;
        fixesAll = fx.fixes;
        nextFix = fx.next;
      } catch (e) {
        if (d === dir) showError(e);
        itemsAll = [];
        fixesAll = [];
        nextFix = null;
      }
      if (d !== dir) return;
      account = newOn();
      kind = nextFix !== null ? null : "item";
      query = "";
      item = null;
      name = "";
      nameTyped = false;
      draft = "";
      loaded = true;
    })();
  });

  // The name offers itself: the picked item's name, else the first line typed.
  $effect(() => {
    if (nameTyped) return;
    const k = item ? (itemsAll.find((i) => i.id === item) ?? fixesAll.find((f) => f.id === item)) : undefined;
    name = k ? suggestName(k.name) : suggestName(firstLine);
  });

  function known(id: string) {
    return itemsAll.find((i) => i.id === id) ?? fixesAll.find((f) => f.id === id);
  }

  function pick(id: string | null) {
    item = id;
  }

  /** Switching the kind drops what was picked of the other one. */
  function chooseKind(k: Kind) {
    if (k === kind) return;
    kind = k;
    query = "";
    pick(null);
  }

  function chooseAccount(id: string) {
    account = id;
    app.newOn = id;
    keep("newOn", id);
  }

  /** An id typed at the start of the name moves to the id's place and picks it and its kind. */
  function takeId(whole = false) {
    const t = takeTyped(name, whole, { items: itemsAll.map((i) => i.id), fixes: fixesAll.map((f) => f.id), canFix });
    if (!t) return;
    if (t.kind !== kind) query = "";
    kind = t.kind;
    item = t.id;
    if (t.kind === "fix" && !listed(t.id)) nextFix = t.id;
    name = t.name;
    nameTyped = true;
  }

  async function send() {
    takeId(true);
    if (wrong || starting) return;
    starting = true;
    try {
      const id = await startThread(account, dir, item, name.trim());
      const text = draft.trim();
      if (text) await api.send(id, text).catch(showError);
    } catch (e) {
      showError(e);
      starting = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
  }

  function grow() {
    if (!input) return;
    input.style.height = "auto";
    input.style.height = Math.min(input.scrollHeight, 260) + "px";
  }

  // The message box takes the keys as the page opens.
  onMount(() => input?.focus());
</script>

<div class="newchat" data-loaded={loaded}>
  <div class="center">
    <BurstIcon size={48} />
    <h2>New chat in {projectName(dir)}</h2>
  </div>

  <div class="bottom">
    <div class="setup">
      <div class="segments accounts" role="radiogroup" aria-label="Account">
        {#each accounts as a (a.id)}
          <button role="radio" aria-checked={a.id === account} class:on={a.id === account} data-account={a.id} onclick={() => chooseAccount(a.id)}>{a.label}</button>
        {/each}
      </div>
      {#if canFix}
        <div class="segments kinds" role="tablist" aria-label="Kind">
          <button role="tab" data-kind="item" aria-selected={kind === "item"} class:on={kind === "item"} onclick={() => chooseKind("item")}>{hasPlan ? "Plan item" : "No item"}</button>
          <button role="tab" data-kind="fix" aria-selected={kind === "fix"} class:on={kind === "fix"} onclick={() => chooseKind("fix")}>Fix</button>
        </div>
      {/if}
      <label class="namelabel">
        <span class="lbl">Short name</span>
        <span class="title">
          {#if item}<span class="id">{item}</span>{/if}
          <input
            class="field name"
            bind:value={name}
            oninput={() => ((nameTyped = true), takeId())}
            onkeydown={onKey}
            disabled={!loaded}
          />
        </span>
      </label>
    </div>

    {#if kind === "fix" || (kind === "item" && hasPlan)}
      <input class="field search" placeholder={kind === "fix" ? "Find a fix…" : "Find an item…"} bind:value={query} />
    {/if}
    {#if kind === "item" && hasPlan}
      <div class="items" role="listbox">
        {#each items as i (i.id)}
          <button role="option" data-id={i.id} aria-selected={i.id === item} class:on={i.id === item} class:done={i.status === "x"} onclick={() => pick(i.id)}>
            <span class="id">{i.id}</span>
            <span class="what">{i.name}<small>{i.area}</small></span>
            <span class="tag" class:now={i.now && i.status !== "x"}>{i.now && i.status !== "x" ? "now" : STATE[i.status]}</span>
          </button>
        {/each}
        {#if !items.length}
          <p class="note">No item by that name. Work with no item yet gets one in PROGRESS.md first.</p>
        {/if}
      </div>
    {:else if kind === "item" && canFix}
      <div class="items" role="listbox">
        <button role="option" data-id="" aria-selected="true" class="on">
          <span class="id">—</span><span class="what">No item<small>This folder has no plan</small></span>
        </button>
      </div>
    {:else if kind === "fix"}
      <div class="items" role="listbox">
        {#each fixes as f (f.id)}
          <button role="option" data-id={f.id} aria-selected={f.id === item} class:on={f.id === item} class:done={f.status === "x"} onclick={() => pick(f.id)}>
            <span class="id">{f.id}</span>
            <span class="what">{f.name}</span>
            <span class="tag">{FIX_STATE[f.status]}</span>
          </button>
        {/each}
        {#if showNewFix && nextFix}
          <button role="option" data-id={nextFix} aria-selected={item === nextFix} class:on={item === nextFix} onclick={() => pick(nextFix)}>
            <span class="id">{nextFix}</span>
            <span class="what">New fix<small>Listed in FIXES.md when it starts</small></span>
            <span class="tag">new</span>
          </button>
        {/if}
        {#if !fixes.length && !showNewFix}
          <p class="note">No fix by that name.</p>
        {/if}
      </div>
    {/if}

    <p class="note" class:wrong={!!wrong}>{wrong || (isNewFix ? `Starts on ${accountLabel(account)}; ${item} is added to FIXES.md.` : `Starts on ${accountLabel(account)}.`)}</p>

    <div class="box">
      <textarea
        bind:this={input}
        bind:value={draft}
        rows="1"
        placeholder="Message for a new thread…"
        onkeydown={onKey}
        oninput={grow}
      ></textarea>
      <div class="row">
        <ConfigBar thread={undefined} />
        <span class="grow"></span>
        <button
          class="round send"
          title={draft.trim() ? "Send and start the thread (Enter)" : "Start the thread (Enter)"}
          disabled={!!wrong || starting || !loaded}
          onclick={send}><Icon name="send" size={16} /></button
        >
      </div>
    </div>
  </div>
</div>

<style>
  .newchat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .center {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    padding: 24px;
    text-align: center;
  }
  .center h2 {
    font-family: var(--display);
    font-weight: 400;
    font-size: 22px;
    color: var(--ink);
    margin: 8px 0 0;
  }
  .bottom {
    flex: none;
    max-width: 760px;
    width: 100%;
    margin: 0 auto;
    padding: 8px 28px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .setup {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 8px 12px;
  }
  .segments {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--sunken);
    border-radius: 8px;
    align-self: flex-start;
  }
  .segments button {
    border: none;
    background: none;
    color: var(--ink-2);
    padding: 4px 14px;
    border-radius: 6px;
    cursor: default;
    font: inherit;
  }
  .segments button.on {
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 0 0 1px var(--line);
  }
  .namelabel {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
    min-width: 180px;
  }
  .namelabel .lbl {
    font-size: 12px;
    color: var(--muted);
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title input {
    flex: 1;
  }
  .search {
    width: 100%;
  }
  .items {
    max-height: 180px;
    overflow-y: auto;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 4px;
    background: var(--paper);
  }
  .items button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    border: none;
    background: none;
    color: var(--ink);
    padding: 5px 8px;
    border-radius: 6px;
    cursor: default;
    font: inherit;
  }
  .items button:hover {
    background: var(--panel);
  }
  .items button.on {
    background: var(--accent-tint);
  }
  .items button.done .what {
    color: var(--muted);
  }
  .id {
    flex: none;
    font-family: var(--mono);
    font-size: 12px;
    color: var(--ink-2);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .tag {
    flex: none;
    font-size: 11px;
    border-radius: 4px;
    padding: 0 6px;
    background: var(--sunken);
    color: var(--ink-2);
  }
  .tag.now {
    background: var(--accent);
    color: var(--on-accent);
  }
  .note {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
  .note.wrong {
    color: var(--critical);
  }
  .box {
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
</style>
