<script lang="ts">
  // Android's bottom bar: Chat, Projects, Reports, Quotas, with the shapes it draws.
  import { top, type Page } from "./nav";
  import { app, goPage } from "./store.svelte";

  const PAGES: { id: Page; label: string; d: string; w: number }[] = [
    { id: "chat", label: "Chat", w: 1.8, d: "M-5,-8 H1 A5,5 0 0 1 6,-3 V-1 A5,5 0 0 1 1,4 H-2 L-8,7 L-7,3 A5,5 0 0 1 -10,-1 V-3 A5,5 0 0 1 -5,-8 Z M8.4,-2 A6,5.5 0 0 1 8.8,6 L9.5,9.5 L6,8 A6,5.5 0 0 1 0.5,7" },
    { id: "projects", label: "Projects", w: 1.8, d: "M-10,5 V-8 H-3 L0,-5 H7 A3,3 0 0 1 10,-2 V5 A3,3 0 0 1 7,8 H-7 A3,3 0 0 1 -10,5 Z" },
    { id: "reports", label: "Reports", w: 1.8, d: "M-5,-10 H5 A3,3 0 0 1 8,-7 V7 A3,3 0 0 1 5,10 H-5 A3,3 0 0 1 -8,7 V-7 A3,3 0 0 1 -5,-10 Z M-4,-4 H4 M-4,0 H4 M-4,4 H1" },
    { id: "usage", label: "Quotas", w: 3.2, d: "M-7,7 V1 M0,7 V-8 M7,7 V-3" },
  ];
</script>

<nav class="bottom" aria-label="Pages">
  {#each PAGES as p (p.id)}
    <button data-page={p.id} aria-label={p.label} title={p.label} aria-current={app.nav.page === p.id} class:on={app.nav.page === p.id && top(app.nav)?.kind !== "config"} onclick={() => goPage(p.id)}>
      <span><svg viewBox="-13 -13 26 26" width="26" height="26" fill="none" stroke="currentColor" stroke-width={p.w} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={p.d} /></svg></span>
    </button>
  {/each}
</nav>

<style>
  .bottom {
    display: flex;
    width: 100%;
    max-width: 760px;
    margin: 0 auto;
    padding: 2px 12px calc(2px + env(safe-area-inset-bottom));
    flex: none;
  }
  button {
    flex: 1;
    height: 46px;
    border: none;
    background: none;
    display: grid;
    place-items: center;
    color: var(--muted);
    cursor: pointer;
  }
  span {
    width: 56px;
    height: 36px;
    border-radius: 18px;
    display: grid;
    place-items: center;
  }
  .on {
    color: var(--ink);
  }
  .on span,
  button:active span {
    background: var(--panel);
  }
  button:hover {
    color: var(--ink);
  }
</style>
