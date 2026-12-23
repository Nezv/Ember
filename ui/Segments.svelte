<script lang="ts" generics="T extends string">
  // Android's switch: the choices in one rounded bar, the chosen one raised.
  let { options, value, pick, label, name, small = false }: { options: { id: T; label: string; badge?: number }[]; value: T | null; pick: (id: T) => void; label: string; /** For `data-<name>`. */ name?: string; small?: boolean } = $props();
</script>

<div class="segments" class:small role="radiogroup" aria-label={label}>
  {#each options as o (o.id)}
    <button role="radio" aria-checked={o.id === value} class:on={o.id === value} {...{ [`data-${name ?? "pick"}`]: o.id }} onclick={() => pick(o.id)}>{o.label}{#if o.badge}<i>{o.badge}</i>{/if}</button>
  {/each}
</div>

<style>
  .segments {
    display: flex;
    background: var(--panel);
    border-radius: 24px;
    padding: 4px;
  }
  /* In a menu too, whose own buttons are laid out otherwise. */
  .segments button {
    display: block;
    text-align: center;
    flex: 1;
    min-width: 0;
    min-height: 40px;
    padding: 7px 6px;
    border: none;
    background: none;
    border-radius: 20px;
    color: var(--muted);
    font: 700 var(--f13)/1.2 var(--sans);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .small {
    padding: 3px;
  }
  .segments.small button {
    min-height: 28px;
    padding: 4px 6px;
    font-size: var(--f12-5);
  }
  .segments .on {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
  }
  i {
    font-style: normal;
    font-size: 11px;
    background: var(--ink);
    color: var(--paper);
    border-radius: 9px;
    padding: 1px 6px;
    margin-left: 6px;
  }
</style>
