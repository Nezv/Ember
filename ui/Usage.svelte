<script lang="ts">
  // Android's Usage page: a card per provider with its mark and its 5-hour and 7-day windows; under them
  // what Claude's tokens came to.
  import { api, type LimitWindow, type UsageView, onUsage } from "./ipc";
  import { LOGOS } from "./logos";
  import { app, clock, elapsed, loadQuotas, showError } from "./store.svelte";
  import UsagePane from "./UsagePane.svelte";

  let view = $state<UsageView | null>(null);
  $effect(() => {
    const off = onUsage((v) => (view = v));
    api.usageView().then((v) => (view = v)).catch(() => {});
    loadQuotas();
    const again = setInterval(() => loadQuotas(), 300_000);
    return () => (clearInterval(again), void off.then((f) => f()));
  });

  type Card = { key: string; name: string; tag: string; logo: string; seen: number; five?: LimitWindow | null; week?: LimitWindow | null; balance?: string };
  let cards = $derived.by<Card[]>(() => {
    const claude = (view?.accounts ?? []).map((a) => ({ key: a.id, name: `Anthropic ${{ main: "X", sub: "Y" }[a.id] ?? a.label}`, tag: a.label.toUpperCase(), logo: "anthropic", seen: a.limits?.seenAt ?? 0, five: a.limits?.fiveHour, week: a.limits?.sevenDay }));
    const q = (id: string) => app.quotas.find((x) => x.id === id);
    const other = (id: string, name: string, tag: string, logo: string): Card => ({ key: id, name, tag, logo, seen: q(id)?.seenAt ?? 0, five: q(id)?.fiveHour, week: q(id)?.sevenDay, balance: q(id)?.balance });
    return [...claude, other("codex", "OpenAI", "CODEX", "openai"), other("gemini", "Google", "GEMINI", "google"), other("deepseek", "DeepSeek", "API", "deepseek")];
  });
  const pct = (w?: LimitWindow | null) => (!w ? null : w.resetsAt && w.resetsAt <= app.now ? 0 : Math.min(100, Math.round(w.utilization * 100)));
  const age = (c: Card) => ((pct(c.five) ?? 0) >= 99 && c.five!.resetsAt ? `Resets ${clock(c.five!.resetsAt)}` : !c.seen ? "—" : app.now - c.seen < 60_000 ? "Updated now" : `${elapsed(c.seen)} ago`);
  function refresh() {
    loadQuotas(true);
    for (const a of view?.accounts ?? []) api.usageRefresh(a.id).catch(showError);
  }
</script>

<div class="scroll">
  <div class="column">
    <div class="bar"><span class="section">Provider Quotas</span><button class="pill" title="Asks every provider now (one tiny Haiku call per Claude account)" onclick={refresh}>Refresh</button></div>
    <div class="cards">
      {#each cards as c (c.key)}
        <section class="card" data-quota={c.key}>
          <div class="head">
            <span class="logo"><svg viewBox="0 0 24 24" width="17" height="17" fill="currentColor" aria-hidden="true"><path d={LOGOS[c.logo]} /></svg></span>
            <b>{c.name}</b><small class="tag">{c.tag}</small><span class="grow"></span><small>{age(c)}</small>
          </div>
          {#if c.key === "deepseek"}
            <div class="balance"><small class="tag plain">BALANCE</small><b>{c.balance ?? "—"}</b></div>
          {:else}
            <div class="windows">
              {#each [["5-HOUR", c.five], ["7-DAY", c.week]] as [name, w] (name)}
                {@const p = pct(w as LimitWindow)}
                <div title={(w as LimitWindow)?.resetsAt ? `Resets ${clock((w as LimitWindow).resetsAt)}` : ""}>
                  <div class="metric"><small class="tag plain">{name}</small><b>{p === null ? "—" : `${p}%`}</b></div>
                  <span class="track"><span style="width:{p ?? 0}%"></span></span>
                </div>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>
    <div class="card tokens"><UsagePane bare /></div>
  </div>
</div>

<style>
  .bar,
  .head,
  .metric,
  .balance {
    display: flex;
    align-items: center;
  }
  .bar {
    padding: 4px 2px 10px;
  }
  .section,
  .grow {
    flex: 1;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 10px;
  }
  .card {
    padding: 12px 15px;
  }
  .head b {
    font-size: 16px;
  }
  .logo {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--panel);
    display: grid;
    place-items: center;
    margin-right: 10px;
  }
  small {
    font-size: 11px;
    color: var(--muted);
  }
  .tag {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: var(--panel);
    border-radius: 8px;
    padding: 3px 7px;
    margin-left: 8px;
  }
  .plain {
    padding: 0;
    margin: 0;
    background: none;
    flex: 1;
  }
  .balance {
    padding: 12px 0 4px;
  }
  .windows {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    padding: 10px 0 2px;
  }
  .windows > div {
    background: var(--panel);
    border-radius: 12px;
    padding: 9px 12px 11px;
  }
  .metric b,
  .balance b {
    font-size: 15px;
  }
  .track {
    display: block;
    height: 6px;
    margin-top: 7px;
    border-radius: 4px;
    background: var(--sunken);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--ink);
  }
  .tokens {
    margin-top: 10px;
    max-width: 420px;
  }
</style>
