<script lang="ts">
  // What a chat runs on, under its message box: the model (of any provider), its effort, Claude's
  // account, how far it may reach. Only what fits the provider is there. In an open chat a change
  // counts from the next step; before one is open it is what the next starts with, on every device.
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import type { Setup } from "./catalog";
  import { onUsage, api, type UsageView } from "./ipc";
  import { app, shell } from "./store.svelte";

  let { setup, change, locked = false, open = false }: { setup: Setup; change: (s: Setup) => void; /** Mid-turn: the provider stays. */ locked?: boolean; /** The chat is open already. */ open?: boolean } = $props();

  type Kind = "model" | "effort" | "account" | "access";
  let menu = $state<{ kind: Kind; x: number; y: number } | null>(null);
  let older = $state(false);
  /** Whose models the menu shows. */
  let tab = $state("");
  let custom = $state("");
  let usage = $state<UsageView | null>(null);

  let shows = $derived(cat.controls(app.catalog, setup));
  let mine = $derived(cat.provider(app.catalog, setup.provider));
  let model = $derived(cat.modelLabel(app.catalog, setup.model));

  $effect(() => {
    if (!shows.account) return;
    const off = onUsage((v) => (usage = v));
    api.usageView().then((v) => (usage = v)).catch(() => {});
    return () => void off.then((f) => f());
  });

  /** "5 h 12% · week 45%" */
  function room(id: string): string {
    const l = usage?.accounts.find((a) => a.id === id)?.limits;
    const part = (name: string, w: { utilization: number; resetsAt: number } | null | undefined) => (w ? `${name} ${w.resetsAt <= app.now ? 0 : Math.round(w.utilization * 100)}%` : "");
    return [part("5 h", l?.fiveHour), part("week", l?.sevenDay)].filter(Boolean).join(" · ");
  }

  function show(kind: Kind, e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    older = false;
    tab = setup.provider;
    menu = menu?.kind === kind ? null : { kind, x: Math.min(r.left, window.innerWidth - 270), y: window.innerHeight - r.top + 6 };
  }
  function pick(s: Partial<Setup>) {
    menu = null;
    change({ ...setup, ...s });
  }
  function pickModel(id: string) {
    menu = null;
    if (id !== setup.model) change(cat.pickModel(app.catalog, app.choices, setup, id));
  }
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(e) => e.key === "Escape" && (menu = null)} />

<div class="controls">
  <button class="chip model" data-control="model" title="Model" onclick={(e) => show("model", e)}>{model}<Icon name="chevron" size={13} /></button>
  {#if shows.effort}
    <button class="chip" data-control="effort" title="Effort: how hard it thinks" onclick={(e) => show("effort", e)}>{cat.EFFORT_LABEL[setup.effort ?? ""] ?? "Effort"}<Icon name="chevron" size={13} /></button>
  {/if}
  {#if shows.account}
    <button class="chip" data-control="account" title="Claude account" onclick={(e) => show("account", e)}>{mine?.accounts.find((a) => a.id === setup.account)?.label ?? "Auto"}<Icon name="chevron" size={13} /></button>
  {/if}
  <button class="chip" data-control="access" title={cat.ACCESS_NOTE[setup.access]} onclick={(e) => show("access", e)}>{(shell.narrow ? cat.ACCESS_SHORT : cat.ACCESS_LABEL)[setup.access]}<Icon name="chevron" size={13} /></button>
</div>

{#if menu}
  <div class="menu sheet" style="left:{menu.x}px; bottom:{menu.y}px" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    {#if menu.kind === "model"}
      {@const groups = cat.groups(app.catalog)}
      {@const g = groups.find((g) => g.provider.id === tab) ?? groups[0]}
      <div class="tabs" role="tablist">
        {#each groups as x (x.provider.id)}
          <button role="tab" data-provider={x.provider.id} aria-selected={x === g} class:on={x === g} onclick={() => ((tab = x.provider.id), (older = false))}>{x.provider.label}</button>
        {/each}
      </div>
      {#if locked && tab !== setup.provider}<div class="label">It can change provider when this turn is over.</div>{/if}
      {#each older ? [...g.models, ...g.older] : g.models as m (m.id)}
        <button data-model={m.id} disabled={locked && tab !== setup.provider} onclick={() => pickModel(m.id)}>
          <span class="check">{#if m.id === setup.model}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{m.label}</span>{#if m.note}<span class="note">{m.note}</span>{/if}</span>
        </button>
      {/each}
      {#if g.older.length && !older}<button class="more" onclick={() => (older = true)}><span class="check"></span>Earlier models…</button>{/if}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          if (custom.trim()) pickModel(custom.trim());
          custom = "";
        }}
      >
        <input class="field" bind:value={custom} placeholder="Another: its full name" />
      </form>
    {:else if menu.kind === "effort"}
      <div class="label">Effort</div>
      {#each cat.efforts(app.catalog, setup.model) as e (e)}
        <button data-effort={e} onclick={() => pick({ effort: e })}>
          <span class="check">{#if e === setup.effort}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{cat.EFFORT_LABEL[e] ?? e}</span>{#if cat.EFFORT_NOTE[e]}<span class="note">{cat.EFFORT_NOTE[e]}</span>{/if}</span>
        </button>
      {/each}
    {:else if menu.kind === "account"}
      <div class="label">{open ? "Run this chat on" : "Claude account"}</div>
      {#if !open}
        <button data-account="auto" onclick={() => pick({ account: null })}>
          <span class="check">{#if !setup.account}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>Auto</span><span class="note">The one with most room when it starts</span></span>
        </button>
      {/if}
      {#each mine?.accounts ?? [] as a (a.id)}
        <button data-account={a.id} onclick={() => pick({ account: a.id })}>
          <span class="check">{#if a.id === setup.account}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{a.label}</span><span class="note">{room(a.id) || "not known yet"}</span></span>
        </button>
      {/each}
    {:else}
      <div class="label">How far it may reach</div>
      {#each shows.access as a (a)}
        <button data-access={a} onclick={() => pick({ access: a })}>
          <span class="check">{#if a === setup.access}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{cat.ACCESS_LABEL[a]}</span><span class="note">{cat.ACCESS_NOTE[a]}</span></span>
        </button>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    min-width: 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 4px 4px 4px 8px;
    cursor: pointer;
    color: var(--ink-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .chip.model {
    color: var(--ink);
  }
  .chip:hover {
    background: var(--panel);
    color: var(--ink);
  }
  .menu {
    width: 262px;
    max-height: min(70vh, 560px);
    overflow-y: auto;
  }
  .menu button {
    padding-right: 12px;
  }
  .check {
    flex: none;
  }
  .tabs {
    display: flex;
    gap: 2px;
    background: var(--sunken);
    border-radius: 9px;
    padding: 2px;
    margin: 4px 4px 6px;
    position: sticky;
    top: 0;
    z-index: 1;
  }
  .tabs button {
    flex: 1;
    justify-content: center;
    padding: 4px 6px;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .tabs .on,
  .tabs .on:hover {
    background: var(--paper);
    color: var(--ink);
  }
  .two {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .note {
    color: var(--muted);
    font-size: 11.5px;
  }
  .menu .more {
    color: var(--muted);
  }
  form {
    padding: 4px 6px;
  }
  form input {
    width: 100%;
  }
  @media (max-width: 760px) {
    .controls {
      flex-wrap: nowrap;
      overflow: hidden;
      gap: 0;
    }
    .chip {
      padding: 7px 3px 7px 7px;
      font-size: 13px;
      min-width: 0;
      flex: 0 1 auto;
      overflow: hidden;
    }
    .chip.model {
      flex-shrink: 3;
    }
  }
</style>
