<script lang="ts">
  // The right pane: each Claude account's usage, then the other providers' limits. Two thin bars (the 5-hour and the weekly limit), the
  // tokens and their API price for the current 5-hour window and the month, and a heatmap of
  // the last 16 weeks. Numbers come from the core (`usage` events); the refresh button makes
  // one tiny call on that account, never by itself.
  import { onMount } from "svelte";
  import Icon from "@shell/Icon.svelte";
  import { api, onUsage, settings, type AccountUsage, type LimitWindow, type Totals, type UsageView } from "./ipc";
  import { app, keep, loadQuotas, showError, tokens } from "./store.svelte";

  /** `bare`: only what the tokens came to; the Usage page has the limits as cards. */
  let { bare = false }: { bare?: boolean } = $props();
  let view = $state<UsageView | null>(null);
  let who = $state<string>(JSON.parse(localStorage.getItem("usageWho") ?? '"both"'));

  onMount(() => {
    const off = onUsage((v) => (view = v));
    loadQuotas();
    const again = setInterval(() => loadQuotas(), 300_000);
    api.usageView().then((v) => (view = v)).catch(() => {});
    return () => {
      clearInterval(again);
      void off.then((f) => f());
    };
  });

  function pick(id: string) {
    who = id;
    keep("usageWho", id);
  }

  let shown = $derived((view?.accounts ?? []).filter((a) => who === "both" || a.id === who));

  const zero = (): Totals => ({ input: 0, output: 0, cacheWrite: 0, cacheRead: 0, cost: 0 });
  function sum(list: Totals[]): Totals {
    const t = zero();
    for (const x of list) {
      t.input += x.input;
      t.output += x.output;
      t.cacheWrite += x.cacheWrite;
      t.cacheRead += x.cacheRead;
      t.cost += x.cost;
    }
    return t;
  }
  let session = $derived(sum(shown.map((a) => a.session)));
  let month = $derived(sum(shown.map((a) => a.month)));

  function money(n: number): string {
    if (n >= 1000) return `$${(n / 1000).toFixed(n >= 1e4 ? 0 : 1)}k`;
    if (n >= 100) return `$${Math.round(n)}`;
    return `$${n.toFixed(2)}`;
  }

  const DAY = 86400e3;
  function clock(ms: number): string {
    const d = new Date(ms);
    const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return ms - app.now < DAY && d.getDate() === new Date(app.now).getDate() ? hm : `${d.toLocaleDateString([], { weekday: "short" })} ${hm}`;
  }

  function age(ms: number): string {
    const m = Math.round((app.now - ms) / 60e3);
    if (m < 1) return "now";
    if (m < 60) return `${m} min ago`;
    const h = Math.round(m / 60);
    return h < 48 ? `${h} h ago` : `${Math.round(h / 24)} d ago`;
  }

  function bar(w: LimitWindow | null | undefined) {
    if (!w) return { pct: null as number | null, note: "" };
    const passed = w.resetsAt <= app.now;
    const pct = passed ? 0 : Math.round(w.utilization * 100);
    return { pct, note: passed ? "reset" : `resets ${clock(w.resetsAt)}` };
  }

  // The heatmap: 16 columns of weeks (Monday on top), today's column last.
  const WEEKS = 16;
  function iso(d: Date): string {
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  }
  let grid = $derived.by(() => {
    const by = new Map<string, { tokens: number; cost: number }>();
    for (const a of shown)
      for (const d of a.days) {
        const x = by.get(d.date) ?? { tokens: 0, cost: 0 };
        x.tokens += d.tokens;
        x.cost += d.cost;
        by.set(d.date, x);
      }
    const today = new Date(app.now);
    today.setHours(12, 0, 0, 0);
    const back = (today.getDay() + 6) % 7; // days since Monday
    const start = new Date(today.getTime() - ((WEEKS - 1) * 7 + back) * DAY);
    const cells: { date: string; label: string; tokens: number; cost: number; future: boolean }[] = [];
    for (let i = 0; i < WEEKS * 7; i++) {
      const d = new Date(start.getTime() + i * DAY);
      const key = iso(d);
      const x = by.get(key) ?? { tokens: 0, cost: 0 };
      cells.push({ date: key, label: d.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" }), ...x, future: d > today });
    }
    const max = Math.max(0, ...cells.map((c) => c.cost));
    const total = cells.reduce((s, c) => s + c.cost, 0);
    return { cells, max, total };
  });

  function shade(cost: number, max: number): string {
    if (cost <= 0 || max <= 0) return "var(--sunken)";
    // Square root, so a quiet day still shows next to a busy one.
    const k = Math.sqrt(cost / max);
    const pct = Math.round(18 + 82 * k);
    return `color-mix(in srgb, var(--accent) ${pct}%, var(--sunken))`;
  }

  function refresh(a: AccountUsage) {
    api.usageRefresh(a.id).catch(showError);
  }

  const rows = (t: Totals) => [
    { v: tokens(t.input + t.cacheWrite), tip: `${t.input.toLocaleString()} new + ${t.cacheWrite.toLocaleString()} written to the cache` },
    { v: tokens(t.cacheRead), tip: `${t.cacheRead.toLocaleString()} read from the cache` },
    { v: tokens(t.output), tip: `${t.output.toLocaleString()} out` },
    { v: money(t.cost), tip: "What these tokens would cost at the API's prices" },
  ];
</script>

<div class="usage" style="font-family: var(--sans)">
  <div class="switch" role="group" aria-label="Accounts">
    {#each [{ id: "both", label: "Both" }, ...(settings()?.accounts ?? []).map((a) => ({ id: a.id, label: a.label }))] as o (o.id)}
      <button class:on={who === o.id} onclick={() => pick(o.id)}>{o.label}</button>
    {/each}
  </div>

  {#if !view}
    <div class="quiet">…</div>
  {:else}
    {#each bare ? [] : shown as a (a.id)}
      {@const five = bar(a.limits?.fiveHour)}
      {@const week = bar(a.limits?.sevenDay)}
      {@const busy = view.refreshing.includes(a.id)}
      <section class="limits">
        <div class="who">
          <span>{a.label}</span>
          <span class="age" title={a.limits ? `As the CLI said ${age(a.limits.seenAt)}` : "Not known yet"}>
            {a.limits ? (app.now - a.limits.seenAt > 10 * 60e3 ? age(a.limits.seenAt) : "") : "not known yet"}
          </span>
          <button class="tool" class:spin={busy} disabled={busy} title="Ask now (one tiny Haiku call on this account)" onclick={() => refresh(a)}><Icon name="refresh" size={13} /></button>
        </div>
        {#each [{ k: "5 h", b: five }, { k: "week", b: week }] as r (r.k)}
          <div class="bar" title={r.b.note}>
            <span class="k">{r.k}</span>
            <span class="track"><span class="fill" style="width:{r.b.pct ?? 0}%"></span></span>
            <span class="pct">{r.b.pct === null ? "–" : `${r.b.pct}%`}</span>
          </div>
          {#if r.b.note}<div class="note">{r.b.note}</div>{/if}
        {/each}
      </section>
    {/each}

    {#each bare ? [] : ["codex", "gemini", "deepseek"].flatMap((id) => app.quotas.filter((q) => q.id === id)) as q, i (q.id)}
      <section class="limits" data-quota={q.id}>
        <div class="who">
          <span>{q.label}</span>
          <span class="age">{app.now - q.seenAt > 10 * 60e3 ? age(q.seenAt) : ""}</span>
          {#if q.balance}<span class="pct">{q.balance}</span>
          {:else if i === 0}<button class="tool" title="Ask the other providers now" onclick={() => loadQuotas(true)}><Icon name="refresh" size={13} /></button>{/if}
        </div>
        {#each [{ k: "5 h", w: q.fiveHour }, { k: "week", w: q.sevenDay }].filter((r) => r.w) as r (r.k)}
          {@const pct = Math.round(r.w!.utilization * 100)}
          <div class="bar" title={r.w!.resetsAt ? `resets ${clock(r.w!.resetsAt)}` : ""}>
            <span class="k">{r.k}</span>
            <span class="track"><span class="fill" style="width:{pct}%"></span></span>
            <span class="pct">{pct}%</span>
          </div>
        {/each}
      </section>
    {/each}

    <section class="tokens">
      <div class="row head"><span></span><span>in</span><span>cache</span><span>out</span><span>$</span></div>
      {#each [{ k: "session", t: session, tip: "This 5-hour window" }, { k: "month", t: month, tip: "This calendar month" }] as r (r.k)}
        <div class="row">
          <span class="k" title={r.tip}>{r.k}</span>
          {#each rows(r.t) as c, i (i)}<span title={c.tip}>{c.v}</span>{/each}
        </div>
      {/each}
    </section>

    <section class="heat">
      <div class="cells">
        {#each grid.cells as c (c.date)}
          <span
            class="cell"
            class:future={c.future}
            style="background:{shade(c.cost, grid.max)}"
            title={c.future ? "" : `${c.label} · ${tokens(c.tokens)} tokens · ${money(c.cost)}`}
          ></span>
        {/each}
      </div>
      <div class="foot"><span>16 weeks</span><span>{money(grid.total)}</span></div>
    </section>
    {#if view.scanning}<div class="quiet">reading transcripts…</div>{/if}
  {/if}
</div>

<style>
  .usage {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 6px 16px 40px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    font-size: 12px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }
  .switch {
    display: flex;
    align-self: flex-start;
    background: var(--sunken);
    border-radius: 6px;
    padding: 2px;
    gap: 2px;
  }
  .switch button {
    border: none;
    background: none;
    font: inherit;
    font-size: 12px;
    color: var(--muted);
    padding: 2px 10px;
    border-radius: 4px;
    cursor: pointer;
  }
  .switch button.on {
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
  }
  .limits {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink);
    font-size: 13px;
    margin-bottom: 2px;
  }
  .who .age {
    flex: 1;
    color: var(--muted);
    font-size: 11px;
  }
  .who .tool {
    border: none;
    background: none;
    color: var(--muted);
    padding: 2px;
    display: grid;
    place-items: center;
    border-radius: 4px;
    cursor: pointer;
  }
  .who .tool:hover {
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
  .bar {
    display: grid;
    grid-template-columns: 34px 1fr 34px;
    align-items: center;
    gap: 8px;
  }
  .k {
    color: var(--muted);
  }
  .track {
    height: 4px;
    border-radius: 2px;
    background: var(--sunken);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 2px;
  }
  .pct {
    text-align: right;
    color: var(--ink);
  }
  .note {
    margin: -3px 0 2px 42px;
    color: var(--muted);
    font-size: 10.5px;
  }
  .tokens {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .row {
    display: grid;
    grid-template-columns: 52px repeat(4, 1fr);
    gap: 4px;
  }
  .row span:not(.k) {
    text-align: right;
    color: var(--ink);
  }
  .row.head span {
    color: var(--muted);
    font-size: 10.5px;
  }
  .cells {
    display: grid;
    width: 100%;
    aspect-ratio: 16 / 7;
    grid-template-rows: repeat(7, 1fr);
    grid-auto-flow: column;
    /* The cells grow and shrink with the pane (16 weeks across, always square-ish);
       the pane never scrolls sideways. */
    grid-auto-columns: 1fr;
    gap: 3px;
  }
  .cell {
    border-radius: 2px;
  }
  .cell.future {
    visibility: hidden;
  }
  .foot {
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    width: 100%;
    color: var(--muted);
    font-size: 10.5px;
  }
  .quiet {
    color: var(--muted);
    font-size: 11px;
  }
</style>
