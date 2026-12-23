<script lang="ts">
  // What a chat runs on, in its message box: the model, its effort, Claude's account, how far it may reach,
  // and how full its context is. Only what fits the provider is there. In an open chat a change counts from
  // the next step; before one is open it is what the next starts with, on every device. With little room
  // (a phone, a narrow page) the model and the effort show, and either opens all of it.
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import type { Setup } from "./catalog";
  import { parts, shade } from "./context";
  import Glyph from "./Glyph.svelte";
  import { onUsage, api, type Sent, type UsageView } from "./ipc";
  import Logo from "./Logo.svelte";
  import Pickers from "./Pickers.svelte";
  import Segments from "./Segments.svelte";
  import { app, setContext, shell, showError, tokens } from "./store.svelte";

  let {
    setup,
    change,
    locked = false,
    open = false,
    context,
  }: {
    setup: Setup;
    change: (s: Setup) => void;
    /** Mid-turn: the provider stays. */
    locked?: boolean;
    /** The chat is open already. */
    open?: boolean;
    /** Its context, when this is a chat's: what it holds, what it can hold, and the chat, when one is open. */
    context?: { used: number; of: number | null; thread?: number };
  } = $props();

  type Kind = "model" | "effort" | "account" | "access" | "context" | "all";
  let menu = $state<{ kind: Kind; style: string } | null>(null);
  let usage = $state<UsageView | null>(null);
  let width = $state(1000);

  let tight = $derived(shell.narrow || width < 450);
  let shows = $derived(cat.controls(app.catalog, setup));
  let mine = $derived(cat.provider(app.catalog, setup.provider));
  let claude = $derived(setup.provider === "claude");
  let limit = $derived(app.choices.context ?? 256000);
  /** What it can grow to: Claude's chats are compacted at the chosen size. */
  let of = $derived(claude ? limit : (context?.of ?? null));
  let full = $derived(context?.used && of ? Math.min(100, Math.round((context.used / of) * 100)) : null);
  const SIZES = [["128000", "128k"], ["256000", "256k"], ["480000", "480k"], ["1000000", "1M"]].map(([id, label]) => ({ id, label }));

  /** Claude Code's own count of what fills it, asked for as the pop-up opens. */
  let count = $state<Sent["context"]>(null);
  let sure = $state(false);
  let filled = $derived(parts(count?.categories));
  let used = $derived(filled.length ? filled.reduce((n, p) => n + p.tokens, 0) : (context?.used ?? 0));
  const share = (n: number) => (of ? Math.min(100, (n / of) * 100) : 0);
  const ink = (i: number) => `background:color-mix(in srgb, var(--ink) ${shade(i)}%, var(--surface))`;
  $effect(() => {
    if (menu?.kind !== "context") return void ((count = null), (sure = false));
    const id = context?.thread;
    if (!claude || id === undefined) return;
    api.sent(id).then((s) => menu?.kind === "context" && (count = s.context)).catch(() => {});
  });
  function reset() {
    menu = null;
    api.reset(context!.thread!).catch(showError);
  }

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

  function show(chip: Kind, e: MouseEvent) {
    e.stopPropagation();
    const kind = tight && chip !== "context" ? "all" : chip;
    if (menu?.kind === kind) return void (menu = null);
    if (shell.narrow) return void (menu = { kind, style: "" });
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const w = kind === "all" ? 340 : kind === "context" ? 348 : 270;
    menu = { kind, style: `width:${w}px; left:${Math.max(6, Math.min(r.left, innerWidth - w - 8))}px; ${r.top > innerHeight / 2 ? `bottom:${innerHeight - r.top + 8}px; max-height:${r.top - 16}px` : `top:${r.bottom + 4}px; max-height:${innerHeight - r.bottom - 12}px`}` };
  }
  function pick(s: Partial<Setup>) {
    menu = null;
    change({ ...setup, ...s });
  }
  function pickModel(id: string) {
    menu = null;
    if (!cat.picks(app.catalog, setup).find((m) => m.id === id)?.on) change(cat.pickModel(app.catalog, app.choices, setup, id));
  }
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(e) => e.key === "Escape" && (menu = null)} />

<div class="controls" bind:clientWidth={width}>
  <button class="chip" class:on={menu?.kind === "model" || menu?.kind === "all"} data-control="model" title="Model" onclick={(e) => show("model", e)}><Logo provider={setup.provider} account={setup.account} />{cat.modelLabel(app.catalog, setup.model)}<Icon name="chevron" size={13} /></button>
  {#if shows.effort}
    <button class="chip" class:on={menu?.kind === "effort"} data-control="effort" title="Effort: how hard it thinks" onclick={(e) => show("effort", e)}>{cat.EFFORT_LABEL[setup.effort ?? ""] ?? "Effort"}<Icon name="chevron" size={13} /></button>
  {/if}
  {#if !tight}
    {#if shows.account}
      <button class="chip" class:on={menu?.kind === "account"} data-control="account" title="Claude account" onclick={(e) => show("account", e)}>{mine?.accounts.find((a) => a.id === setup.account)?.label ?? "Auto"}<Icon name="chevron" size={13} /></button>
    {/if}
    <button class="chip" class:on={menu?.kind === "access"} data-control="access" title={cat.ACCESS_NOTE[setup.access]} onclick={(e) => show("access", e)}><Glyph name="shield" size={16} />{cat.ACCESS_LABEL[setup.access]}<Icon name="chevron" size={13} /></button>
  {/if}
  {#if context && (claude || full !== null)}
    <button class="chip ctx" class:on={menu?.kind === "context"} data-control="context" title={full === null ? "Context: when it is compacted" : `Context: ${tokens(context.used)} of ${tokens(of!)}`} onclick={(e) => show("context", e)}>
      <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke-width="3" aria-hidden="true"><circle cx="10" cy="10" r="8" stroke="var(--rule)" /><circle cx="10" cy="10" r="8" stroke="currentColor" pathLength="100" stroke-dasharray="{full ?? 0} 100" transform="rotate(-90 10 10)" /></svg>
      {full === null ? tokens(of!) : `${full}%`}
    </button>
  {/if}
</div>

{#if menu}
  {#if shell.narrow}<div class="dim" role="presentation"></div>{/if}
  <div class="menu" class:sheet={shell.narrow} class:roomy={menu.kind === "all" || menu.kind === "context"} style={menu.style} role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    {#if menu.kind === "all"}
      <Pickers {setup} {change} {locked} {open} />
    {:else if menu.kind === "model"}
      {@const list = cat.picks(app.catalog, setup)}
      {#each list as m (m.id)}
        <button class="model" class:on={m.on} data-model={m.id} disabled={locked && m.provider !== setup.provider} onclick={() => pickModel(m.id)}>
          <Logo provider={m.provider} size={16} /><b>{m.label}</b>{#if m.on}<Icon name="check" size={15} />{/if}
        </button>
      {/each}
      {#if locked && list.some((m) => m.provider !== setup.provider)}<div class="label">The others when this turn is over.</div>{/if}
    {:else if menu.kind === "effort"}
      {#each cat.efforts(app.catalog, setup.model) as e (e)}
        <button data-effort={e} onclick={() => pick({ effort: e })}>
          <span class="check">{#if e === setup.effort}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{cat.EFFORT_LABEL[e] ?? e}</span>{#if cat.EFFORT_NOTE[e]}<span class="note">{cat.EFFORT_NOTE[e]}</span>{/if}</span>
        </button>
      {/each}
    {:else if menu.kind === "account"}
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
    {:else if menu.kind === "access"}
      {#each shows.access as a (a)}
        <button data-access={a} onclick={() => pick({ access: a })}>
          <span class="check">{#if a === setup.access}<Icon name="check" size={14} />{/if}</span>
          <span class="two"><span>{cat.ACCESS_LABEL[a]}</span><span class="note">{cat.ACCESS_NOTE[a]}</span></span>
        </button>
      {/each}
    {:else}
      <div class="pair"><b>Context</b><span class="note">{used ? `${tokens(used)}${of ? ` of ${tokens(of)} · ${Math.round(share(used))}%` : ""}` : of ? `up to ${tokens(of)}` : "empty"}</span></div>
      {#if of}<div class="track whole">{#if filled.length}{#each filled as p, i (p.name)}<span style="width:{share(p.tokens)}%; {ink(i)}"></span>{/each}{:else}<span style="width:{share(used)}%"></span>{/if}</div>{/if}
      {#if filled.length}
        <div class="parts">
          {#each filled as p, i (p.name)}
            <div class="part" data-part={p.name}><i style={ink(i)}></i><span>{p.name}</span><span class="track"><span style="width:{(p.tokens / filled[0].tokens) * 100}%; {ink(i)}"></span></span><span class="note">{tokens(p.tokens)}</span></div>
          {/each}
        </div>
      {/if}
      {#if claude || context?.thread !== undefined}
        <div class="sizes" class:locked title={locked ? "When this turn is over" : undefined}>
          {#if claude}<div class="grow" title="How large it grows before it is compacted, for every Claude chat"><Segments small label="Compact at" name="context" options={SIZES} value={String(limit)} pick={(t) => setContext(Number(t))} /></div>{/if}
          {#if context?.thread !== undefined}<button class="reset" class:on={sure} disabled={locked || !context.used} onclick={() => (sure = !sure)}><Icon name="history" size={14} />Reset</button>{/if}
        </div>
      {/if}
      {#if sure}
        <p class="ask">Start with an empty context? What was said stays in the chat, but the model forgets it.</p>
        <div class="answers"><button class="reset solid" onclick={reset}>Reset</button><button class="reset" onclick={() => (sure = false)}>Keep</button></div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .controls {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    overflow: hidden;
    font: var(--f13)/1.2 var(--sans);
    color: var(--ink-2);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex: none;
    border: none;
    background: none;
    border-radius: 10px;
    padding: 7px 7px;
    cursor: pointer;
    color: inherit;
    font: inherit;
    white-space: nowrap;
  }
  .chip:hover,
  .chip.on {
    background: var(--sunken);
    color: var(--ink);
  }
  :global(:root[data-theme="dark"]) .chip:hover,
  :global(:root[data-theme="dark"]) .chip.on {
    background: var(--line);
  }
  .ctx {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  .menu {
    font: var(--f13-5)/1.35 var(--sans);
    color: var(--ink);
    white-space: normal;
    overflow-y: auto;
    border-radius: 16px;
    padding: 6px;
    background: var(--surface);
  }
  .menu button {
    border-radius: 11px;
    padding: 7px 10px;
  }
  .menu .model {
    gap: 11px;
    min-height: 36px;
  }
  .model b {
    flex: 1;
  }
  .menu .model.on {
    background: var(--panel);
  }
  .roomy {
    padding: 14px;
    display: block;
  }
  .check {
    flex: none;
  }
  .two {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .note {
    color: var(--muted);
    font-size: var(--f12);
  }
  .pair {
    display: flex;
    justify-content: space-between;
    padding: 0 2px 8px;
  }
  .track {
    height: 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--ink) 11%, var(--surface));
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ink);
  }
  .whole {
    display: flex;
    gap: 1.5px;
    height: 8px;
    border-radius: 4px;
  }
  .whole span {
    border-radius: 0;
  }
  .parts {
    padding: 10px 2px 0;
    font-size: var(--f13);
  }
  .part {
    display: flex;
    align-items: center;
    height: 25px;
  }
  .part i {
    width: 8px;
    height: 8px;
    border-radius: 3px;
    margin-right: 9px;
  }
  .part > span:nth-child(2) {
    width: 128px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .part .track {
    flex: 1;
    height: 4px;
  }
  .part .note {
    width: 52px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .sizes {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 13px;
  }
  .grow {
    flex: 1;
  }
  .locked .grow {
    opacity: 0.45;
    pointer-events: none;
  }
  .menu .reset {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid color-mix(in srgb, var(--ink) 18%, var(--surface));
    border-radius: 16px;
    font: 700 var(--f12-5)/1.2 var(--sans);
  }
  .menu .reset.on {
    background: var(--sunken);
  }
  .menu .reset.solid {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--paper);
  }
  .menu .reset:disabled {
    opacity: 0.45;
  }
  .ask {
    margin: 12px 2px 9px;
    font-size: var(--f13);
  }
  .answers {
    display: flex;
    gap: 7px;
  }
  .dim {
    position: fixed;
    inset: 0;
    z-index: 49;
    background: rgba(0, 0, 0, 0.45);
  }
  /* A phone: from the bottom, as wide as it is. */
  .sheet {
    left: 0;
    right: 0;
    bottom: 0;
    max-width: none;
    max-height: 88dvh;
    border: none;
    border-radius: 26px 26px 0 0;
    padding: 10px 16px calc(22px + env(safe-area-inset-bottom));
  }
  .sheet::before {
    content: "";
    display: block;
    width: 38px;
    height: 4px;
    border-radius: 2px;
    background: var(--rule);
    margin: 0 auto 12px;
  }
</style>
