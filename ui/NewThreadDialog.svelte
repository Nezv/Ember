<script lang="ts">
  // New thread: the account it runs on, the item of the plan or the fix it works under (the Now
  // ones and the started on top; a new fix takes the next F###), and a short name, all before it
  // starts. A folder with no plan needs no item. Enter starts it; Esc closes.
  import { settings } from "./ipc";
  import { pickerFixes, pickerItems, shortNameError, suggestName, typedId } from "./projects";
  import { accountLabel, app, ember, keep, projectName, showError, startThread } from "./store.svelte";

  const asked = ember.picking!;
  const accounts = settings()?.accounts ?? [];
  const hasPlan = asked.items.length > 0;
  /** The folder is in a project: it keeps fixes, and a new one can be listed. */
  const canFix = asked.nextFix !== null;
  let account = $state(asked.account);
  let query = $state("");
  let items = $derived(pickerItems(asked.items, query));
  let fixes = $derived(canFix ? pickerFixes(asked.fixes, query) : []);
  /** The id a new fix takes: the next free one, or one typed at the start of the name. */
  let newFix = $state(asked.nextFix);
  const first = hasPlan ? pickerItems(asked.items, "")[0] : null;
  /** The item or fix picked; null: none (only in a folder with no plan). */
  let item = $state<string | null>(first?.id ?? null);
  let name = $state(first ? suggestName(first.name) : "");
  /** The name was typed by hand: picking another item leaves it. */
  let typed = $state(false);
  let wrong = $derived(shortNameError(name) || (hasPlan && !item ? "Pick the item the thread works under" : ""));
  let starting = $state(false);
  /** The new fix's row: shown unless a search for something else hides it. */
  let showNewFix = $derived(!!newFix && !asked.fixes.some((f) => f.id === newFix) && (item === newFix || `${newFix} new fix`.toLowerCase().includes(query.trim().toLowerCase())));
  let isNewFix = $derived(item !== null && item === newFix && !asked.fixes.some((f) => f.id === item));

  const STATE: Record<string, string> = { x: "done", "~": "started", " ": "open" };
  const FIX_STATE: Record<string, string> = { x: "merged", "~": "started", " ": "open" };

  function known(id: string) {
    return asked.items.find((i) => i.id === id) ?? asked.fixes.find((f) => f.id === id);
  }

  function pick(id: string | null) {
    item = id;
    const k = id ? known(id) : undefined;
    if (!typed) name = k ? suggestName(k.name) : "";
  }

  function chooseAccount(id: string) {
    account = id;
    app.newOn = id;
    keep("newOn", id);
  }

  function search() {
    const shown = [...items, ...fixes].map((i) => i.id);
    if (shown.length && (!item || !shown.includes(item))) pick(shown[0]);
  }

  /** An id typed at the start of the name moves to the id's place and is picked. */
  function takeId(whole = false) {
    const t = typedId(name);
    if (!t || (!whole && !/^\s*[SF]\d{3}[^\p{L}\p{N}]/u.test(name))) return;
    if (known(t.id)) item = t.id;
    else if (canFix && t.id.startsWith("F")) item = newFix = t.id;
    else return;
    name = t.rest;
    typed = true;
  }

  function close() {
    ember.picking = null;
  }

  async function start() {
    takeId(true);
    if (wrong || starting) return;
    starting = true;
    try {
      await startThread(account, asked.dir, item, name.trim());
      close();
    } catch (e) {
      showError(e);
      starting = false;
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Enter") start();
  }

  // The dialog takes the keys as it opens: the search, else the name. Esc closes it wherever the
  // focus is, even if something behind it kept the focus.
  let searchField = $state<HTMLInputElement>();
  let nameField = $state<HTMLInputElement>();
  $effect(() => {
    (searchField ?? nameField)?.focus();
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />

<div class="backdrop" role="presentation" onkeydown={key} onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="card" role="dialog" aria-label="New thread">
    <h2>New thread in {projectName(asked.dir)}</h2>
    <div class="accounts" role="radiogroup" aria-label="Account">
      {#each accounts as a (a.id)}
        <button role="radio" aria-checked={a.id === account} class:on={a.id === account} data-account={a.id} onclick={() => chooseAccount(a.id)}>{a.label}</button>
      {/each}
    </div>
    {#if hasPlan || canFix}
      <input class="field" placeholder={hasPlan ? "Find an item or a fix…" : "Find a fix…"} bind:value={query} bind:this={searchField} oninput={search} />
      <div class="items" role="listbox">
        {#if !hasPlan}
          <button role="option" data-id="" aria-selected={item === null} class:on={item === null} onclick={() => pick(null)}>
            <span class="id">—</span><span class="what">No item<small>This folder has no plan</small></span>
          </button>
        {/if}
        {#each items as i (i.id)}
          <button role="option" data-id={i.id} aria-selected={i.id === item} class:on={i.id === item} class:done={i.status === "x"} onclick={() => pick(i.id)}>
            <span class="id">{i.id}</span>
            <span class="what">{i.name}<small>{i.area}</small></span>
            <span class="tag" class:now={i.now && i.status !== "x"}>{i.now && i.status !== "x" ? "now" : STATE[i.status]}</span>
          </button>
        {/each}
        {#if canFix}
          <div class="section">Fixes</div>
          {#each fixes as f (f.id)}
            <button role="option" data-id={f.id} aria-selected={f.id === item} class:on={f.id === item} class:done={f.status === "x"} onclick={() => pick(f.id)}>
              <span class="id">{f.id}</span>
              <span class="what">{f.name}</span>
              <span class="tag">{FIX_STATE[f.status]}</span>
            </button>
          {/each}
          {#if showNewFix && newFix}
            <button role="option" data-id={newFix} aria-selected={item === newFix} class:on={item === newFix} onclick={() => pick(newFix)}>
              <span class="id">{newFix}</span>
              <span class="what">New fix<small>Listed in FIXES.md when it starts</small></span>
              <span class="tag">new</span>
            </button>
          {/if}
        {/if}
        {#if hasPlan && !items.length && !fixes.length && !showNewFix}
          <p class="note">No item by that name. Work with no item yet gets one in PROGRESS.md first.</p>
        {/if}
      </div>
    {/if}
    <label>
      Short name
      <span class="title">
        {#if item}<span class="id">{item}</span>{/if}
        <input class="field name" bind:value={name} bind:this={nameField} oninput={() => ((typed = true), takeId())} />
      </span>
    </label>
    <p class="note" class:wrong={!!wrong}>{wrong || (isNewFix ? `Starts on ${accountLabel(account)}; ${item} is added to FIXES.md.` : `Starts on ${accountLabel(account)}.`)}</p>
    <div class="buttons">
      <button class="btn" onclick={close}>Cancel</button>
      <button class="btn primary start" onclick={start} disabled={!!wrong || starting}>Start thread</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.28);
    z-index: 40;
  }
  .card {
    width: min(540px, 92vw);
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: var(--shadow);
    padding: 20px 22px;
  }
  h2 {
    font-family: var(--display);
    font-weight: 400;
    margin: 0;
    font-size: 19px;
  }
  .items {
    max-height: 42vh;
    overflow-y: auto;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 4px;
  }
  .accounts {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--sunken);
    border-radius: 8px;
    align-self: flex-start;
  }
  .accounts button {
    border: none;
    background: none;
    color: var(--ink-2);
    padding: 4px 14px;
    border-radius: 6px;
    cursor: default;
  }
  .accounts button.on {
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 0 0 1px var(--line);
  }
  .section {
    font-size: 11.5px;
    color: var(--muted);
    padding: 8px 8px 2px;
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
    color: #fff;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--ink-2);
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title input {
    flex: 1;
  }
  .note {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
  .note.wrong {
    color: var(--critical);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
