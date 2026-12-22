<script lang="ts">
  // What a chat runs on, laid open the way Android's Configuration does: provider, model, effort, Claude's
  // account, reach. Each row is there only when the provider has it.
  import * as cat from "./catalog";
  import type { Setup } from "./catalog";
  import Segments from "./Segments.svelte";
  import { app } from "./store.svelte";

  let { setup, change, access = true }: { setup: Setup; change: (s: Setup) => void; access?: boolean } = $props();
  const SHORT: Record<string, string> = { medium: "Med", xhigh: "XHigh", persistent: "Persist" };
  let shows = $derived(cat.controls(app.catalog, setup));
  let mine = $derived(cat.provider(app.catalog, setup.provider));
  let few = $derived((mine?.models ?? []).filter((m) => !m.older));
  const segment = $derived(few.length <= 4);
</script>

<div class="pickers">
  <span>Provider</span>
  <Segments label="Provider" name="provider" options={cat.groups(app.catalog).map((g) => ({ id: g.provider.id, label: g.provider.label }))} value={setup.provider} pick={(id) => id !== setup.provider && change(cat.setupFor(app.catalog, app.choices, id))} />
  <span>Model</span>
  {#if segment && few.some((m) => m.id === setup.model)}
    <Segments label="Model" name="model" options={few.map((m) => ({ id: m.id, label: m.label }))} value={setup.model} pick={(id) => change(cat.pickModel(app.catalog, app.choices, setup, id))} />
  {:else}
    <select class="field" aria-label="Model" value={setup.model} onchange={(e) => change(cat.pickModel(app.catalog, app.choices, setup, e.currentTarget.value))}>
      {#each mine?.models ?? [] as m (m.id)}<option value={m.id}>{m.label}</option>{/each}
      {#if setup.model && !mine?.models.some((m) => m.id === setup.model)}<option value={setup.model}>{setup.model}</option>{/if}
    </select>
  {/if}
  {#if shows.effort}
    <span>Effort</span>
    <Segments label="Effort" name="effort" options={cat.efforts(app.catalog, setup.model).map((e) => ({ id: e, label: SHORT[e] ?? cat.EFFORT_LABEL[e] ?? e }))} value={setup.effort} pick={(effort) => change({ ...setup, effort })} />
  {/if}
  {#if shows.account}
    <span>Account</span>
    <Segments label="Account" name="account" options={[{ id: "", label: "Auto" }, ...mine!.accounts]} value={setup.account ?? ""} pick={(a) => change({ ...setup, account: a || null })} />
  {/if}
  {#if access}
    <span>Access</span>
    <Segments label="Access" name="access" options={shows.access.map((a) => ({ id: a, label: cat.ACCESS_LABEL[a] }))} value={setup.access} pick={(a) => change({ ...setup, access: a })} />
  {/if}
</div>

<style>
  .pickers {
    display: flex;
    flex-direction: column;
  }
  span {
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
    padding: 10px 2px 6px;
  }
  select {
    font: 500 14px var(--sans);
    background: var(--surface);
    border-radius: 14px;
    padding: 11px 12px;
  }
</style>
