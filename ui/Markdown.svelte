<script lang="ts">
  // What Claude wrote, as Markdown. Raw HTML in it is shown as text, never run; links open in
  // the browser.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { Marked } from "marked";

  import { api } from "./ipc";

  let { text, folder = "", report = false }: { text: string; /** Where the pictures it names are looked for. */ folder?: string; /** Pictures in the middle with their captions, wide tables scroll. */ report?: boolean } = $props();
  /** The picture open over the window. */
  let big = $state<{ src: string; alt: string } | null>(null);

  const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

  const md = new Marked({
    gfm: true,
    breaks: false,
    renderer: {
      html({ text }) {
        return escape(text);
      },
      // A picture of this PC is asked for from the core; one from the web is only named, never fetched.
      image({ href, text }) {
        const web = /^(https?|data):/i.test(href);
        const alt = escape(text || href).replace(/"/g, "&quot;");
        const img = `<img data-file="${escape(href).replace(/"/g, "&quot;")}" alt="${alt}">`;
        return web ? `<a href="${escape(href).replace(/"/g, "&quot;")}">${alt}</a>` : report ? `<span class="figure">${img}<span class="caption">${escape(text)}</span></span>` : img;
      },
    },
  });

  let html = $derived(md.parse(text, { async: false }) as string);

  let box: HTMLDivElement;
  $effect(() => {
    void html;
    if (!folder) return;
    for (const img of box.querySelectorAll<HTMLImageElement>("img[data-file]:not([src])"))
      api.filePicture(folder, decodeURI(img.dataset.file!)).then((url) => (img.src = url)).catch(() => img.replaceWith(img.alt));
  });

  function click(e: MouseEvent) {
    if (report && e.target instanceof HTMLImageElement && e.target.src) return void (big = { src: e.target.src, alt: e.target.alt });
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) openUrl(href).catch(() => {});
  }
  function esc(e: KeyboardEvent) {
    if (!big || e.key !== "Escape") return;
    e.stopPropagation();
    big = null;
  }
</script>

<svelte:window onkeydowncapture={esc} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="md selectable" class:report bind:this={box} onclick={click}>{@html html}</div>
{#if big}<!-- svelte-ignore a11y_click_events_have_key_events --><div class="big" role="dialog" aria-label="Picture" tabindex="-1" onclick={() => (big = null)}><img src={big.src} alt={big.alt} /></div>{/if}

<style>
  .report :global(.figure) {
    display: block;
    margin: 6px 0 10px;
    text-align: center;
  }
  .report :global(.figure img) {
    display: block;
    margin: 0 auto;
    cursor: zoom-in;
  }
  .report :global(.caption) {
    display: block;
    margin-top: 5px;
    font-size: var(--f12-5);
    line-height: 1.4;
    color: var(--muted);
  }
  .report :global(table) {
    display: block;
    width: fit-content;
    max-width: 100%;
    overflow-x: auto;
  }
  .big {
    position: fixed;
    inset: 0;
    z-index: 65;
    display: grid;
    place-items: center;
    padding: 12px;
    background: rgba(0, 0, 0, 0.88);
    cursor: zoom-out;
  }
  .big img {
    max-width: 100%;
    max-height: calc(100dvh - 24px);
    object-fit: contain;
  }
  .md :global(img) {
    max-width: 100%;
    max-height: min(46vh, 380px);
    border-radius: 8px;
  }
  .md {
    line-height: 1.6;
    overflow-wrap: anywhere;
  }
  .md :global(p) {
    margin: 0 0 0.7em;
  }
  .md :global(:last-child) {
    margin-bottom: 0;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3),
  .md :global(h4) {
    font-family: var(--display);
    font-weight: 600;
    margin: 1em 0 0.45em;
    line-height: 1.3;
  }
  .md :global(h1) {
    font-size: 1.35em;
  }
  .md :global(h2) {
    font-size: 1.2em;
  }
  .md :global(h3),
  .md :global(h4) {
    font-size: 1.05em;
  }
  .md :global(ul),
  .md :global(ol) {
    margin: 0 0 0.7em;
    padding-left: 1.5em;
  }
  .md :global(li) {
    margin: 0.15em 0;
  }
  .md :global(code) {
    font-family: var(--mono);
    font-size: 0.92em;
    background: var(--sunken);
    border-radius: 4px;
    padding: 0.1em 0.35em;
  }
  .md :global(pre) {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px 12px;
    overflow-x: auto;
    margin: 0 0 0.8em;
  }
  .md :global(pre code) {
    background: none;
    padding: 0;
    font-size: var(--f12-5);
    line-height: 1.5;
  }
  .md :global(a) {
    color: var(--accent-ink);
    text-decoration: underline;
    text-decoration-color: var(--accent-tint);
    cursor: pointer;
  }
  .md :global(blockquote) {
    margin: 0 0 0.7em;
    padding-left: 12px;
    border-left: 3px solid var(--line);
    color: var(--ink-2);
  }
  .md :global(table) {
    border-collapse: collapse;
    margin: 0 0 0.8em;
    font-size: 0.95em;
  }
  .md :global(th),
  .md :global(td) {
    border: 1px solid var(--line);
    padding: 4px 10px;
    text-align: left;
  }
  .md :global(th) {
    background: var(--panel);
    font-weight: 600;
  }
  .md :global(hr) {
    border: none;
    height: 1px;
    background: var(--line);
    margin: 1em 0;
  }
</style>
