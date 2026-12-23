<script lang="ts">
  // Whose model it is: the company's mark in its own colour, the second Claude account's a paler one.
  import { LOGOS, MARKS } from "./logos";
  import { placeName, secondAccount } from "./store.svelte";

  let { provider, account = "", size = 15 }: { provider: string; account?: string | null; size?: number } = $props();
  let mark = $derived(MARKS[provider] ?? "");
</script>

{#if mark}
  <span class="logo {mark}" class:second={provider === "claude" && secondAccount(account)} role="img" aria-label={placeName(provider, account)} title={placeName(provider, account)}>
    <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true"><path d={LOGOS[mark]} /></svg>
  </span>
{/if}

<style>
  .logo {
    --c: #c6613f;
    --c2: #dba48f;
    --g: #3f7de0;
    --d: #4d6bfe;
    display: inline-grid;
    place-items: center;
    flex: none;
    color: var(--ink);
  }
  :global(:root[data-theme="dark"]) .logo {
    --c: #d97a58;
    --c2: #9a5c47;
    --g: #6fa0f0;
    --d: #7d93ff;
  }
  .anthropic {
    color: var(--c);
  }
  .anthropic.second {
    color: var(--c2);
  }
  .google {
    color: var(--g);
  }
  .deepseek {
    color: var(--d);
  }
</style>
