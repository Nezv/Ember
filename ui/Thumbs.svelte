<script lang="ts">
  // Small pictures in a row: what was pasted into a message, what a step read. A click opens one
  // over the window.
  import Picture from "./Picture.svelte";
  import type { Shot } from "./pictures";

  let { pictures, open }: { pictures: Shot[]; open: (pictures: Shot[], at: number) => void } = $props();
</script>

<div class="thumbs">
  {#each pictures as p, i (i)}
    <button title={p.name || "Look at the picture"} onclick={() => open(pictures, i)}><Picture picture={p} /></button>
  {/each}
</div>

<style>
  .thumbs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button {
    height: 80px;
    min-width: 56px;
    max-width: 160px;
    padding: 2px;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--panel);
    overflow: hidden;
    cursor: zoom-in;
  }
  button:hover {
    border-color: var(--accent);
  }
  button :global(img) {
    height: 74px;
  }
</style>
