<script lang="ts">
  // The one line under the tabs: how the chat stands and what it runs on. Each part opens its choices, and
  // only the parts that fit the provider are there (the account is Claude's alone).
  import type { Setup } from "./catalog";
  import Controls from "./Controls.svelte";
  import { tokens } from "./store.svelte";

  let { setup, change, state, busy = false, locked = false, open = false, context, onContext }: { setup: Setup; change: (s: Setup) => void; state: string; busy?: boolean; locked?: boolean; open?: boolean; context?: { used: number; of: number | null }; onContext?: () => void } = $props();
</script>

<div class="status" class:busy>
  <span class="state">● {state}</span>
  <Controls {setup} {change} {locked} {open} />
  {#if context?.used}<button class="ctx" title="What was sent, and what fills the context" onclick={onContext}>{tokens(context.used)}{#if context.of}/{tokens(context.of)}{/if}</button>{/if}
</div>

<style>
  .status {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 2px;
    padding: 3px 10px;
    font-size: 11.5px;
    color: var(--muted);
    flex: none;
    white-space: nowrap;
  }
  .busy .state {
    color: var(--ink);
  }
  .state {
    padding: 0 4px;
  }
  .ctx {
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    padding: 5px 4px;
    cursor: pointer;
  }
</style>
