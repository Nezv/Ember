<script lang="ts">
  // The shown thread's model and effort, under the message box. A change applies at once, mid-conversation
  // (from Claude's next request), and becomes what new threads start with. With no thread shown,
  // it sets only that.
  import Icon from "../../shell/Icon.svelte";
  import { api, EFFORTS, MODELS, type ThreadInfo } from "./ipc";
  import { app, bench, modelLabel, showError } from "./store.svelte";

  let { thread }: { thread: ThreadInfo | undefined } = $props();

  let model = $derived(thread ? thread.model : (bench.settings?.defaultModel ?? null));
  let effort = $derived(thread ? thread.effort : (bench.settings?.defaultEffort ?? null));
  let level = $derived(Math.max(0, EFFORTS.indexOf((effort ?? "medium") as (typeof EFFORTS)[number])));
  let ended = $derived(thread?.status === "exited");

  let menu = $state<{ x: number; y: number } | null>(null);
  let custom = $state("");

  async function apply(m: string | null, e: string | null) {
    try {
      await api.setConfig(thread?.id ?? null, m, e);
      if (bench.settings) {
        if (m) bench.settings.defaultModel = m;
        if (e) bench.settings.defaultEffort = e;
      }
    } catch (err) {
      showError(err);
    }
  }

  function pick(id: string) {
    menu = null;
    if (id && id !== model) apply(id, null);
  }

  function slide(e: Event) {
    const v = EFFORTS[Number((e.currentTarget as HTMLInputElement).value)];
    if (v !== effort) apply(null, v);
  }

  const help: Record<string, string> = {
    low: "Low: quick answers, little thinking",
    medium: "Medium: the usual balance",
    high: "High: thinks longer, for harder work",
    xhigh: "Extra high: for hard problems",
    max: "Max: the most thinking, slowest",
  };
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(e) => e.key === "Escape" && (menu = null)} />

<div class="config" title={ended ? "Applies when the thread is resumed" : thread ? "Applies from Claude's next step" : "For new threads"}>
  <button
    class="model"
    onclick={(e) => {
      e.stopPropagation();
      const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
      menu = menu ? null : { x: r.left, y: r.top - 6 };
    }}
  >
    {modelLabel(model)}
    <Icon name="chevron" size={14} />
  </button>

  <label class="effort" title={help[EFFORTS[level]]}>
    <span class="lbl">Effort</span>
    <input type="range" min="0" max={EFFORTS.length - 1} step="1" value={level} onchange={slide} aria-label="Effort" style="--p:{(level / (EFFORTS.length - 1)) * 100}%" />
    <span class="val">{EFFORTS[level] === "xhigh" ? "x-high" : EFFORTS[level]}</span>
  </label>
</div>

{#if menu}
  <div class="menu" style="left:{menu.x}px; top:{menu.y}px; transform: translateY(-100%)" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <div class="label">{thread ? `Model for Thread #${thread.number}` : "Model for new threads"}</div>
    {#each MODELS as m (m.id)}
      <button onclick={() => pick(m.id)}>
        <span class="check">{#if modelLabel(model) === m.label}<Icon name="check" size={14} />{/if}</span>
        <span class="two"><span>{m.label}</span><span class="note">{m.note}</span></span>
      </button>
    {/each}
    <hr />
    <form
      class="custom"
      onsubmit={(e) => {
        e.preventDefault();
        if (custom.trim()) pick(custom.trim());
        custom = "";
      }}
    >
      <input class="field" bind:value={custom} placeholder="Other: a full model name" />
    </form>
  </div>
{/if}

<style>
  .config {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .model {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    border: none;
    background: none;
    border-radius: 8px;
    padding: 3px 4px 3px 8px;
    cursor: pointer;
    color: var(--ink-2);
    font-size: 13px;
  }
  .model:hover {
    background: var(--panel);
    color: var(--ink);
  }
  .effort {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 3px 10px;
    border-radius: 8px;
    color: var(--ink-2);
    font-size: 12.5px;
  }
  .effort:hover {
    background: var(--panel);
  }
  .lbl {
    color: var(--muted);
  }
  .val {
    min-width: 46px;
    color: var(--ink);
  }
  input[type="range"] {
    -webkit-appearance: none;
    appearance: none;
    width: 84px;
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, var(--accent) var(--p), var(--rule) var(--p));
    cursor: pointer;
    margin: 0;
  }
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--paper);
    border: 2px solid var(--accent);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  }
  .two {
    display: flex;
    flex-direction: column;
  }
  .note {
    color: var(--muted);
    font-size: 11.5px;
  }
  .custom {
    padding: 4px 6px;
  }
  .custom input {
    width: 100%;
  }
</style>
