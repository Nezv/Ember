<script lang="ts">
  // One division of the project's reports: its sections, each closed to its first words until pressed,
  // which also marks it read. Numbers and what is left open inside it on a second press.
  import Icon from "@shell/Icon.svelte";
  import { untrack } from "svelte";
  import { day, folds, type Division, type Section } from "./divisions";
  import { api } from "./ipc";
  import Logo from "./Logo.svelte";
  import Markdown from "./Markdown.svelte";
  import { isWorking, nameOf } from "./projects";
  import { app, mine, openThread, root, showError } from "./store.svelte";

  let { tag, at = "" }: { tag: string; /** The section to open at once. */ at?: string } = $props();
  const dir = root();
  let whole = $state<Division | null>(null);
  let open = $state<Record<string, boolean>>(untrack(() => (at ? { [at]: true } : {})));
  let inner = $state<Record<string, boolean>>({});
  let left = $derived(whole?.sections.filter((s) => s.unread).length ?? 0);
  let all = $derived(!!whole?.sections.length && whole.sections.every((s) => open[s.tag]));
  /** What the list knows of it: another text, another read. */
  let known = $derived(JSON.stringify(app.reports.divisions.find((d) => d.tag === tag)));
  $effect(() => {
    void known;
    api.division(dir, tag).then((d) => (whole = d)).catch(showError);
  });
  // Come from a chat: its section in sight.
  let shown = false;
  $effect(() => {
    if (!whole || shown || !at) return;
    shown = true;
    const s = whole.sections.find((x) => x.tag === at);
    if (s?.unread) seen([at]);
    requestAnimationFrame(() => document.querySelector(`[data-section="${at}"]`)?.scrollIntoView({ block: "start" }));
  });
  const seen = (tags: string[]) => void api.divisionRead(dir, tag, tags).catch(showError);
  function press(s: Section) {
    open[s.tag] = !open[s.tag];
    if (open[s.tag] && s.unread) seen([s.tag]);
  }
  const writer = (s: Section) => (s.by === null ? undefined : app.threads.find((t) => t.number === s.by));
  const busy = (s: Section) => mine().filter((t) => t.section === `${tag} ${s.tag}` && isWorking(t));
</script>

<div class="scroll">
  <div class="column">
    {#if whole}
      <div class="bar">
        <span>{whole.sections.length} section{whole.sections.length === 1 ? "" : "s"}{left ? ` · ${left} unread` : ""}</span>
        {#if left}<button class="pill" onclick={() => seen([])}>Mark all read</button>{/if}
        {#if whole.sections.length > 1}<button class="pill" onclick={() => (open = all ? {} : Object.fromEntries(whole!.sections.map((s) => [s.tag, true])))}>{all ? "Close all" : "Open all"}</button>{/if}
      </div>
      {#each whole.sections as s (s.tag)}
        {@const w = writer(s)}
        <section class="card" class:unread={s.unread} class:open={open[s.tag]} data-section={s.tag}>
          <button class="head" aria-expanded={!!open[s.tag]} onclick={() => press(s)}>
            <span class="title">
              {#if s.unread}<i class="dot" title="Unread"></i>{/if}<b>{s.name}</b>
              {#if w}<Logo provider={w.provider} account={w.account} size={14} />{/if}
              <small>{day(s.date, app.now)}</small><span class="tag">{s.tag}</span>
              <span class="chev"><Icon name="chevron" size={16} /></span>
            </span>
            {#if !open[s.tag] && s.about}<span class="about">{s.about}</span>{/if}
          </button>
          {#each busy(s) as t (t.id)}
            <button class="pill at" title="Works on this section" onclick={() => openThread(t.id)}><i></i>{nameOf(t)}</button>
          {/each}
          {#if open[s.tag]}
            {@const f = folds(s.text ?? "")}
            <div class="text">
              {#if f.body}<Markdown text={f.body} folder={whole.folder} report />{:else}<p class="none">Nothing written yet.</p>{/if}
              {#each f.folds as x (x.name)}
                {@const key = `${s.tag} ${x.name}`}
                <button class="fold" aria-expanded={!!inner[key]} onclick={() => (inner[key] = !inner[key])}><span class="chev"><Icon name="chevron" size={14} /></span>{x.name}{#if x.points}<small>{x.points}</small>{/if}</button>
                {#if inner[key]}<Markdown text={x.text} folder={whole.folder} report />{/if}
              {/each}
            </div>
          {/if}
        </section>
      {:else}<p class="none">No sections yet. The first agent that works on it writes one.</p>{/each}
    {/if}
  </div>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 2px 12px 4px;
    font: var(--f13) var(--sans);
    color: var(--muted);
  }
  .bar span {
    flex: 1;
  }
  .card {
    border-radius: 18px;
    margin-bottom: 10px;
    font: var(--f14-5)/1.5 var(--sans);
    scroll-margin-top: 6px;
  }
  .head {
    display: block;
    width: 100%;
    border: none;
    background: none;
    padding: 13px 14px;
    text-align: left;
    font: inherit;
    cursor: pointer;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  b {
    flex: 1;
    min-width: 0;
    font-weight: 600;
  }
  .unread b {
    font-weight: 700;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ink);
    flex: none;
  }
  small,
  .tag {
    font-size: var(--f12-5);
    color: var(--muted);
    white-space: nowrap;
  }
  .chev {
    display: inline-grid;
    color: var(--muted);
    transition: transform 0.12s;
    transform: rotate(-90deg);
  }
  [aria-expanded="true"] .chev {
    transform: none;
  }
  .about {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    margin-top: 5px;
    font-size: var(--f13-5);
    color: var(--muted);
  }
  .at {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin: 0 0 12px 14px;
  }
  .at i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--muted);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .text {
    padding: 0 14px 10px;
  }
  .fold {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    border: none;
    border-top: 1px solid var(--line);
    margin-top: 12px;
    background: none;
    padding: 11px 0 0;
    font: 600 var(--f13-5)/1.3 var(--sans);
    color: var(--ink-2);
    cursor: pointer;
  }
  .fold + :global(.md) {
    margin-top: 10px;
  }
  .none {
    color: var(--muted);
    margin: 4px 0;
  }
</style>
