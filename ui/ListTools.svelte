<script lang="ts">
  // What the thread list shows: whose threads (the filter), and the ended ones too (History).
  import Icon from "@shell/Icon.svelte";
  import * as cat from "./catalog";
  import { app, keep } from "./store.svelte";

  let pop = $state<{ x: number; y: number } | null>(null);
  let filters = $derived([
    { id: "all", label: "Everything" },
    ...(cat.provider(app.catalog, "claude")?.accounts ?? []).map((a) => ({ id: a.id, label: a.label })),
    ...app.catalog.providers.filter((p) => p.id !== "claude" && p.found).map((p) => ({ id: p.id, label: p.label })),
  ]);
  function show(e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    pop = pop ? null : { x: Math.min(r.left, innerWidth - 210), y: r.bottom + 4 };
  }
</script>

<svelte:window onclick={() => (pop = null)} onkeydown={(e) => e.key === "Escape" && (pop = null)} />
<button class="tool filter" class:on={app.filter !== "all"} title="Show: {filters.find((f) => f.id === app.filter)?.label ?? 'everything'}" onclick={show}><Icon name="filter" size={17} /></button>
<button class="tool history" class:on={app.history} aria-pressed={app.history} title={app.history ? "Hide the ended threads" : "History: show the ended threads"} onclick={() => ((app.history = !app.history), keep("history", app.history))}><Icon name="history" size={17} /></button>
{#if pop}
  <div class="menu" style="left:{pop.x}px; top:{pop.y}px" role="menu" tabindex="-1">
    {#each filters as f (f.id)}
      <button onclick={() => ((app.filter = f.id), keep("filter", f.id), (pop = null))}><span class="check">{#if app.filter === f.id}<Icon name="check" size={14} />{/if}</span>{f.label}</button>
    {/each}
  </div>
{/if}
