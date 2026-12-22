<script lang="ts">
  // Quotas, the page and the desktop's right pane: a line per provider (its mark, the 5-hour and the
  // 7-day window), then one heatmap of what all of them used. A mark stands for its name: hovering
  // says whose it is and when each window resets.
  import Icon from "@shell/Icon.svelte";
  import { api, onUsage, type LimitWindow, type UsageView } from "./ipc";
  import { LOGOS } from "./logos";
  import { app, clock, elapsed, loadQuotas, showError, tokens } from "./store.svelte";

  let view = $state<UsageView | null>(null);
  $effect(() => {
    const off = onUsage((v) => (view = v));
    api.usageView().then((v) => (view = v)).catch(() => {});
    loadQuotas();
    const again = setInterval(() => loadQuotas(), 300_000);
    return () => (clearInterval(again), void off.then((f) => f()));
  });

  type Row = { key: string; name: string; logo: string; seen: number; five?: LimitWindow | null; week?: LimitWindow | null; balance?: string };
  let rows = $derived.by<Row[]>(() => {
    const claude = (view?.accounts ?? []).map((a) => ({ key: a.id, name: `Claude, ${a.label}`, logo: "anthropic", seen: a.limits?.seenAt ?? 0, five: a.limits?.fiveHour, week: a.limits?.sevenDay }));
    const other = (id: string, name: string, logo: string): Row => {
      const q = app.quotas.find((x) => x.id === id);
      return { key: id, name, logo, seen: q?.seenAt ?? 0, five: q?.fiveHour, week: q?.sevenDay, balance: q?.balance };
    };
    return [...claude, other("codex", "Codex", "openai"), other("gemini", "Gemini", "google"), other("deepseek", "DeepSeek", "deepseek")];
  });
  let busy = $derived(!!view?.refreshing.length);

  const HOUR = 3600e3;
  const about = (r: Row) => `${r.name} · ${r.seen ? `${elapsed(r.seen)} ago` : "not known yet"}`;
  function meter(name: string, w?: LimitWindow | null) {
    const pct = !w ? null : w.resetsAt && w.resetsAt <= app.now ? 0 : Math.min(100, Math.round(w.utilization * 100));
    const back = w?.resetsAt && w.resetsAt > app.now ? clock(w.resetsAt) : "";
    // Full: when it comes back says more than 100% (the day, or the time when that is today).
    return { pct, text: pct === null ? "–" : pct >= 99 && back ? back.split(" ")[0] : `${pct}%`, tip: back ? `${name}: resets ${back}` : name };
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

<div class="quotas">
  <div class="rows">
    <span></span><small>5 h</small><small>7 d</small>
    <button class="tool" class:spin={busy} disabled={busy} title="Ask every provider now (one tiny Haiku call per Claude account)" onclick={refresh}><Icon name="refresh" size={14} /></button>
    {#each rows as r (r.key)}
      <div class="row" class:old={!r.seen || app.now - r.seen > 6 * HOUR} data-quota={r.key}>
        <span class="logo" role="img" aria-label={r.name} title={about(r)}><svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true"><path d={LOGOS[r.logo]} /></svg></span>
        {#if r.key === "deepseek"}
          <span class="balance" title="Balance">{r.balance ?? "–"}</span>
        {:else}
          {#each [meter("5 hours", r.five), meter("7 days", r.week)] as m, i (i)}
            <span class="meter" title={m.tip}><span class="track"><span style="width:{m.pct ?? 0}%"></span></span><b>{m.text}</b></span>
          {/each}
        {/if}
      </div>
    {/each}
  </div>
  <div class="heat" role="img" aria-label="Tokens used each day of the last 16 weeks, all providers together">
    {#each cells as c (c.date)}
      <span class="cell" class:future={c.future} style="background:{c.shade}" title={c.future ? "" : `${c.label} · ${tokens(c.used)} tokens`}></span>
    {/each}
  </div>
</div>

<style>
  .quotas {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 100%;
    max-width: 480px;
    margin: 0 auto;
    font-family: var(--sans);
    font-variant-numeric: tabular-nums;
  }
  .rows {
    display: grid;
    grid-template-columns: 28px 1fr 1fr;
    align-items: center;
    column-gap: 12px;
    row-gap: 12px;
    position: relative;
  }
  .row {
    display: contents;
  }
  .row.old > * {
    opacity: 0.5;
  }
  small {
    font-size: 11px;
    color: var(--muted);
  }
  .tool {
    position: absolute;
    top: -5px;
    right: 0;
    border: none;
    background: none;
    color: var(--muted);
    padding: 5px;
    display: grid;
    border-radius: 6px;
    cursor: pointer;
  }
  .tool:hover {
    color: var(--ink);
    background: var(--sunken);
  }
  .spin :global(svg) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .logo {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--panel);
    display: grid;
    place-items: center;
  }
  .meter {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .track {
    flex: 1;
    height: 5px;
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
  b,
  .balance {
    font-size: 12px;
    font-weight: 600;
  }
  b {
    min-width: 32px;
    text-align: right;
  }
  .balance {
    grid-column: 2 / -1;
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
</style>
