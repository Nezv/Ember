<script lang="ts">
  // The Orchestrator's Decision card (Android `buildChoiceCard`): 2–4 options; a click sends that
  // option's prompt as the next message (the bridge's `/choice/select` does the sending).
  import * as d from "./dispatch";

  let { choices, disabled = false, act }: {
    choices: d.Choices;
    disabled?: boolean;
    act: (path: string, body: Record<string, unknown>) => Promise<unknown>;
  } = $props();
  const pending = $derived(choices.status === "pending");
</script>

<div class="card" class:live={pending} data-choices={choices.id}>
  <div class="head">
    <b>DECISION</b>
    {#if pending}<button class="link" {disabled} onclick={() => act("/choice/dismiss", { id: choices.id })}>Dismiss</button>
    {:else}<span class="status">{choices.status.toUpperCase()}</span>{/if}
  </div>
  {#if choices.question}<div class="q">{choices.question}</div>{/if}
  {#each choices.options as o, i}
    {@const chosen = choices.status === "answered" && choices.selected_index === i}
    <button class="opt" class:chosen disabled={disabled || !pending} title={o.prompt || o.label} onclick={() => act("/choice/select", d.selectPayload(choices, i))}>
      <span class="label">{chosen ? "✓  " : ""}{o.label}</span>
      {#if pending}<span class="go">Select →</span>{/if}
      {#if o.description}<span class="desc">{o.description}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .card{border:1px solid var(--line);border-radius:16px;padding:12px 14px;margin:8px 0 4px;background:var(--panel);font:13px/1.45 system-ui}
  .card.live{border-color:var(--ink)}
  .head{display:flex;align-items:center}
  .head b{font-size:10.5px;letter-spacing:.1em;color:var(--muted);flex:1}
  .status{color:var(--muted);font-size:10.5px;font-weight:600}
  .q{font-weight:600;font-size:13.5px;margin:4px 0}
  .opt{display:flex;flex-wrap:wrap;align-items:center;width:100%;text-align:left;margin-top:7px;padding:9px 12px;border-radius:13px;border:1px solid var(--line);background:var(--sunken);color:var(--ink);font:600 13px system-ui;cursor:pointer}
  .opt:disabled{cursor:default;color:var(--muted)}
  .opt.chosen{border-color:var(--ink);color:var(--ink)}
  .label{flex:1}
  .go{font-size:11px}
  .desc{flex-basis:100%;font-weight:400;font-size:11.5px;color:var(--muted);margin-top:2px}
  .link{border:0;background:none;color:var(--muted);font:600 11px system-ui;cursor:pointer}
</style>
