<script lang="ts">
  // What an agent shows (D16): one picture large and centred, < and > to the others, a click opens
  // it over the window.
  import Picture from "./Picture.svelte";
  import type { Gallery, Shot } from "./pictures";

  let { gallery, open }: { gallery: Gallery; open: (pictures: Shot[], at: number) => void } = $props();

  let at = $state(0);
  let n = $derived(gallery.images.length);
  let now = $derived(gallery.images[Math.min(at, n - 1)]);
  const step = (by: number) => (at = (at + by + n) % n);
</script>

<figure class="gallery">
  {#if gallery.title}<div class="title selectable">{gallery.title}</div>{/if}
  <button class="frame" title="Look closer" onclick={() => open(gallery.images, at)}><Picture picture={now} /></button>
  <figcaption>
    {#if n > 1}<button class="arrow" title="Previous picture" onclick={() => step(-1)}>&lt;</button>{/if}
    <span class="caption selectable">{now.caption || now.name}</span>
    {#if n > 1}
      <span class="count">{at + 1} / {n}</span>
      <button class="arrow" title="Next picture" onclick={() => step(1)}>&gt;</button>
    {/if}
  </figcaption>
</figure>

<style>
  .gallery {
    margin: 4px 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: none;
  }
  .title {
    text-align: center;
    font-family: var(--display);
    font-weight: 600;
    color: var(--ink);
  }
  .frame {
    /* As big as the picture, up to a limit: never the whole column with a small picture in it. */
    align-self: center;
    max-width: 100%;
    min-height: 60px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    overflow: hidden;
    cursor: zoom-in;
  }
  .frame :global(img) {
    max-height: min(46vh, 380px);
  }
  figcaption {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: var(--f12-5);
    color: var(--ink-2);
  }
  .caption {
    min-width: 0;
    overflow-wrap: anywhere;
    text-align: center;
  }
  .count {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    flex: none;
  }
  .arrow {
    width: 30px;
    height: 26px;
    flex: none;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--paper);
    color: var(--ink);
    cursor: pointer;
  }
  .arrow:hover {
    background: var(--sunken);
  }
</style>
