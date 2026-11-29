<script lang="ts">
  // [ Main | Split | Sub ] (Ctrl+1 / 2 / 3).
  import { app, keep } from "./store.svelte";

  let accounts = $derived(app.settings?.accounts ?? []);
  let options = $derived(
    accounts.length >= 2
      ? [
          { id: accounts[0].id, label: accounts[0].label, key: 1 },
          { id: "split", label: "Split", key: 2 },
          { id: accounts[1].id, label: accounts[1].label, key: 3 },
        ]
      : accounts.map((a, i) => ({ id: a.id, label: a.label, key: i + 1 })),
  );

  export function setMode(id: string) {
    app.mode = id;
    keep("mode", id);
  }

  function onKey(e: KeyboardEvent) {
    if (!e.ctrlKey || e.shiftKey || e.altKey) return;
    const o = options.find((o) => String(o.key) === e.key);
    if (o) {
      e.preventDefault();
      setMode(o.id);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="switch" role="tablist">
  {#each options as o (o.id)}
    <button role="tab" aria-selected={app.mode === o.id} class:on={app.mode === o.id} title="Ctrl+{o.key}" onclick={() => setMode(o.id)}>
      {o.label}
    </button>
  {/each}
</div>

<style>
  .switch {
    display: inline-flex;
    background: var(--hover);
    border-radius: 8px;
    padding: 3px;
    gap: 2px;
  }
  button {
    border: none;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 13px;
    padding: 4px 18px;
    border-radius: 6px;
    cursor: pointer;
    min-width: 72px;
  }
  button:hover {
    color: var(--text);
  }
  button.on {
    background: var(--panel);
    color: var(--text);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2);
    font-weight: 500;
  }
</style>
