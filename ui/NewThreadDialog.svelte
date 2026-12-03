<script lang="ts">
  // New thread: which item of the project's plan it works under (the Now ones and the started on
  // top), and a short name. Enter starts it; Esc closes.
  import { pickerItems, shortNameError, suggestName } from "./projects";
  import { accountLabel, ember, projectName, showError, startThread } from "./store.svelte";

  const asked = ember.picking!;
  let query = $state("");
  let list = $derived(pickerItems(asked.items, query));
  const first = pickerItems(asked.items, "")[0];
  let item = $state(first.id);
  let name = $state(suggestName(first.name));
  /** The name was typed by hand: picking another item leaves it. */
  let typed = $state(false);
  let wrong = $derived(shortNameError(name));
  let starting = $state(false);

  const STATE: Record<string, string> = { x: "done", "~": "started", " ": "open" };

  function pick(id: string) {
    item = id;
    if (!typed) name = suggestName(asked.items.find((i) => i.id === id)!.name);
  }

  function search() {
    if (list.length && !list.some((i) => i.id === item)) pick(list[0].id);
  }

  function close() {
    ember.picking = null;
  }

  async function start() {
    if (wrong || starting) return;
    starting = true;
    try {
      await startThread(asked.account, asked.dir, item, name.trim());
      close();
    } catch (e) {
      showError(e);
      starting = false;
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") close();
    if (e.key === "Enter") start();
  }
</script>

<div class="backdrop" role="presentation" onkeydown={key} onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="card" role="dialog" aria-label="New thread">
    <h2>New thread in {projectName(asked.dir)}</h2>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="field" placeholder="Find an item…" bind:value={query} oninput={search} autofocus />
    <div class="items" role="listbox">
      {#each list as i (i.id)}
        <button role="option" aria-selected={i.id === item} class:on={i.id === item} class:done={i.status === "x"} onclick={() => pick(i.id)}>
          <span class="id">{i.id}</span>
          <span class="what">{i.name}<small>{i.area}</small></span>
          <span class="tag" class:now={i.now && i.status !== "x"}>{i.now && i.status !== "x" ? "now" : STATE[i.status]}</span>
        </button>
      {:else}
        <p class="note">No item by that name. Work with no item yet gets one in PROGRESS.md first.</p>
      {/each}
    </div>
    <label>
      Short name
      <span class="title"><span class="id">{item}</span><input class="field" bind:value={name} oninput={() => (typed = true)} /></span>
    </label>
    <p class="note" class:wrong={!!wrong}>{wrong || `On ${accountLabel(asked.account)}.`}</p>
    <div class="buttons">
      <button class="btn" onclick={close}>Cancel</button>
      <button class="btn primary" onclick={start} disabled={!!wrong || starting || !list.length}>Start thread</button>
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
