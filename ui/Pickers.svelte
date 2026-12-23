<script lang="ts">
  // What a chat runs on, all of it laid open: the models with their marks, the effort, Claude's account, the
  // reach. What the message box shows where there is no room for a menu each (a phone, a narrow page).
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import type { Setup } from "./catalog";
  import Logo from "./Logo.svelte";
  import Segments from "./Segments.svelte";
  import { app } from "./store.svelte";

  let { setup, change, locked = false, open = false }: { setup: Setup; change: (s: Setup) => void; locked?: boolean; open?: boolean } = $props();
  const SHORT: Record<string, string> = { medium: "Med", xhigh: "XHigh", persistent: "Persist" };
  let shows = $derived(cat.controls(app.catalog, setup));
  let mine = $derived(cat.provider(app.catalog, setup.provider));
  let models = $derived(cat.picks(app.catalog, setup));
</script>

<div class="pickers">
  <div class="models" role="radiogroup" aria-label="Model">
    {#each models as m (m.id)}
      <button role="radio" aria-checked={m.on} class:on={m.on} data-model={m.id} disabled={locked && m.provider !== setup.provider} onclick={() => !m.on && change(cat.pickModel(app.catalog, app.choices, setup, m.id))}>
        <Logo provider={m.provider} size={19} /><span class="name">{m.label}</span>{#if m.on}<Icon name="check" size={18} />{/if}
      </button>
    {/each}
  </div>
  {#if locked && models.some((m) => m.provider !== setup.provider)}<small>The others when this turn is over.</small>{/if}
  {#if shows.effort}
    <h5>Effort</h5>
    <Segments label="Effort" name="effort" options={cat.efforts(app.catalog, setup.model).map((e) => ({ id: e, label: SHORT[e] ?? cat.EFFORT_LABEL[e] ?? e }))} value={setup.effort} pick={(effort) => change({ ...setup, effort })} />
  {/if}
  {#if shows.account}
    <h5>Claude account</h5>
    <Segments label="Claude account" name="account" options={[...(open ? [] : [{ id: "auto", label: "Auto" }]), ...mine!.accounts]} value={setup.account ?? "auto"} pick={(a) => change({ ...setup, account: a === "auto" ? null : a })} />
  {/if}
  <h5>Access</h5>
  <Segments label="Access" name="access" options={shows.access.map((a) => ({ id: a, label: cat.ACCESS_LABEL[a] }))} value={setup.access} pick={(a) => change({ ...setup, access: a })} />
</div>

<style>
  .pickers {
    display: flex;
    flex-direction: column;
  }
  h5,
  small {
    font-size: var(--f12-5);
    font-weight: 500;
    color: var(--muted);
    margin: 0;
    padding: 14px 4px 7px;
  }
  small {
    padding: 4px 12px 0;
  }
  .models {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .models button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
    padding: 8px 12px;
    border: none;
    background: none;
    border-radius: 12px;
    font: 700 var(--f15)/1.2 var(--sans);
    text-align: left;
  }
  .name {
    flex: 1;
  }
  .models .on,
  .models button:hover:not(:disabled) {
    background: var(--panel);
  }
  .models button:disabled {
    opacity: 0.4;
  }
</style>
