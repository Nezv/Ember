<script lang="ts">
  // Quotas, a page on a phone and the desktop's right pane: every account with its mark, its name, the 5-hour
  // and the 7-day window, then one heatmap of what all of them used. It takes the room it is given: on a
  // phone the accounts spread over the height (`fill`), and where a line is wide enough each window says
  // when it resets (elsewhere hovering does).
  import Icon from "@shell/Icon.svelte";
  import { api, onUsage, type LimitWindow, type UsageView } from "./ipc";
  import Logo from "./Logo.svelte";
  import { app, clock, elapsed, loadQuotas, placeName, showError, tokens } from "./store.svelte";

  let { fill = false }: { fill?: boolean } = $props();
  let view = $state<UsageView | null>(null);
  $effect(() => {
    const off = onUsage((v) => (view = v));
    api.usageView().then((v) => (view = v)).catch(() => {});
    loadQuotas();
    const again = setInterval(() => loadQuotas(), 300_000);
    return () => (clearInterval(again), void off.then((f) => f()));
  });

  type Row = { key: string; provider: string; account?: string; seen: number; five?: LimitWindow | null; week?: LimitWindow | null; balance?: string };
  let rows = $derived.by<Row[]>(() => {
    const claude = (view?.accounts ?? []).map((a) => ({ key: a.id, provider: "claude", account: a.id, seen: a.limits?.seenAt ?? 0, five: a.limits?.fiveHour, week: a.limits?.sevenDay }));
    const other = (id: string): Row => {
      const q = app.quotas.find((x) => x.id === id);
      return { key: id, provider: id, seen: q?.seenAt ?? 0, five: q?.fiveHour, week: q?.sevenDay, balance: q?.balance };
    };
    return [...claude, other("codex"), other("gemini"), other("deepseek")];
  });
  let busy = $derived(!!view?.refreshing.length);

  const HOUR = 3600e3;
  const about = (r: Row) => (r.seen ? `Asked ${elapsed(r.seen)} ago` : "Not known yet");
  function meter(name: string, w?: LimitWindow | null) {
    const pct = !w ? null : w.resetsAt && w.resetsAt <= app.now ? 0 : Math.min(100, Math.round(w.utilization * 100));
    const back = w?.resetsAt && w.resetsAt > app.now ? clock(w.resetsAt) : "";
    return { pct, text: pct === null ? "–" : `${pct}%`, back, tip: back ? `${name}: resets ${back}` : name };
  }
  function refresh() {
    loadQuotas(true);
    for (const a of view?.accounts ?? []) api.usageRefresh(a.id).catch(showError);
  }

  // The heatmap: 16 columns of weeks (Monday on top), this week last.
  const WEEKS = 16;
  const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  let cells = $derived.by(() => {
    const by = new Map((view?.days ?? []).map((d) => [d.date, d.tokens]));
    const today = new Date(app.now);
    today.setHours(12, 0, 0, 0);
    const back = (today.getDay() + 6) % 7; // days since Monday
    const list = Array.from({ length: WEEKS * 7 }, (_, i) => {
      const d = new Date(today);
      d.setDate(d.getDate() - (WEEKS - 1) * 7 - back + i);
      return { date: iso(d), label: d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }), used: by.get(iso(d)) ?? 0, future: d > today };
    });
    const max = Math.max(1, ...list.map((c) => c.used));
    // Square root, so a quiet day still shows next to a busy one.
    return list.map((c) => ({ ...c, shade: c.used ? `color-mix(in srgb, var(--accent) ${Math.round(18 + 82 * Math.sqrt(c.used / max))}%, var(--sunken))` : "var(--sunken)" }));
  });
</script>

<div class="quotas" class:fill>
  <div class="heads">
    <small>5 hours</small><small>7 days</small>
    <button class="tool" class:spin={busy} disabled={busy} title="Ask every provider now (one tiny Haiku call per Claude account)" onclick={refresh}><Icon name="refresh" size={15} /></button>
  </div>
  {#each rows as r (r.key)}
    <div class="row" class:old={!r.seen || app.now - r.seen > 6 * HOUR} data-quota={r.key}>
      <div class="who" title={about(r)}><Logo provider={r.provider} account={r.account} size={18} /><b>{placeName(r.provider, r.account)}</b>{#if r.key === "deepseek"}<b class="balance" title="Balance">{r.balance ?? "–"}</b>{/if}</div>
      {#if r.key !== "deepseek"}
        <div class="meters">
          {#each [meter("5 hours", r.five), meter("7 days", r.week)] as m, i (i)}
            <div class="meter" title={m.tip}><span class="track"><span style="width:{m.pct ?? 0}%"></span></span><b>{m.text}</b>{#if m.back}<small class="back" class:near={(m.pct ?? 0) >= 90}>resets {m.back}</small>{/if}</div>
          {/each}
        </div>
      {/if}
    </div>
  {/each}
  <div class="heat" role="img" aria-label="Tokens used each day of the last 16 weeks, all providers together">
    {#each cells as c (c.date)}
      <span class="cell" class:future={c.future} style="background:{c.shade}" title={c.future ? "" : `${c.label} · ${tokens(c.used)} tokens`}></span>
    {/each}
  </div>
</div>

<style>
  .quotas {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 18px;
    width: 100%;
    max-width: 480px;
    margin: 0 auto;
    font: var(--f13)/1.35 var(--sans);
    font-variant-numeric: tabular-nums;
  }
  .heads,
  .meters {
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: 18px;
  }
  .heads {
    position: relative;
    margin-bottom: -6px;
  }
  small {
    font-size: var(--f12);
    color: var(--muted);
  }
  .tool {
    position: absolute;
    top: -6px;
    right: 0;
    color: var(--muted);
  }
  .spin :global(svg) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .old {
    opacity: 0.5;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .who b:first-of-type {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meters {
    align-items: start;
    padding-top: 8px;
  }
  .meter {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    column-gap: 8px;
    min-width: 0;
  }
  .meter b {
    font-size: var(--f12-5);
    min-width: 30px;
    text-align: right;
  }
  .track {
    height: 6px;
    border-radius: 3px;
    background: var(--sunken);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ink);
  }
  .back {
    display: none;
    grid-column: 1 / -1;
    white-space: nowrap;
  }
  /* Nearly used up: said even where there is little room. */
  .back.near {
    display: block;
  }
  @container (min-width: 330px) {
    .back {
      display: block;
    }
  }
  .heat {
    display: grid;
    aspect-ratio: 16 / 7;
    grid-template-rows: repeat(7, 1fr);
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 3px;
  }
  .cell {
    border-radius: 3px;
  }
  .future {
    visibility: hidden;
  }
  /* A phone's page: all of its height, larger words and bars. */
  .fill {
    flex: 1;
    justify-content: space-between;
    font-size: var(--f15);
  }
  .fill .track {
    height: 8px;
    border-radius: 4px;
  }
  .fill .meter b {
    font-size: var(--f14);
  }
</style>
