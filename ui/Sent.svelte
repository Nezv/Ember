<script lang="ts">
  // What goes to the model besides the person's own words: Workstation's part word for word, what
  // the session loaded, and Claude Code's own count of what fills the context.
  import Icon from "@shell/Icon.svelte";
  import { api, type Sent } from "./ipc";
  import { showError, tokens } from "./store.svelte";

  let { id, close }: { id: number; close: () => void } = $props();
  let sent = $state<Sent | null>(null);
  $effect(() => {
    api.sent(id).then((s) => (sent = s)).catch((e) => (showError(e), close()));
  });
  const names = (l: unknown[] | null | undefined) => (l ?? []).map((x) => (typeof x === "string" ? x : ((x as { name?: string }).name ?? ""))).filter(Boolean);
  let parts = $derived((sent?.context?.categories ?? []).filter((c) => c.tokens > 0 && !/free|buffer/i.test(c.name)));
  let most = $derived(Math.max(1, ...parts.map((p) => p.tokens)));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />
<div class="over" role="presentation" onclick={close}>
  <div class="box" role="dialog" aria-label="What was sent" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header>
      <h2>What was sent</h2>
      <button class="tool" title="Close" onclick={close}><Icon name="close" size={16} /></button>
    </header>
    <div class="body selectable">
      {#if !sent}<p>Asking the session…</p>
      {:else}
        <h3>Added by Workstation</h3>
        {#if sent.added}<pre>{sent.added}</pre>
        {:else}<p>Nothing. Your words go as you wrote them.</p>{/if}
        {#if sent.provider === "claude"}
          <h3>From Claude Code itself</h3>
          <p>Its own instructions, this folder's CLAUDE.md files and your memory, as in the terminal{sent.version ? ` (version ${sent.version})` : ""}.</p>
          {#if parts.length}
            <div class="parts">
              {#each parts as p (p.name)}
                <span>{p.name}</span><span class="track"><span style="width:{(p.tokens / most) * 100}%"></span></span><span class="n">{tokens(p.tokens)}</span>
              {/each}
            </div>
            {#each sent.context?.memoryFiles ?? [] as f (f.path)}<div class="file"><span>{f.path}</span><span class="n">{tokens(f.tokens)}</span></div>{/each}
          {:else}<p>The count of each part shows while the session is open.</p>{/if}
          {#each [["Tools", names(sent.tools)], ["Skills", names(sent.skills)], ["Tool servers", names(sent.servers)], ["Subagents", names(sent.agents)]] as [title, list] (title)}
            {#if list.length}<details><summary>{title} · {list.length}</summary><p>{(list as string[]).join(", ")}</p></details>{/if}
          {/each}
        {:else}
          <h3>From the CLI itself</h3>
          <p>Its own instructions and this folder's AGENTS.md, as in the terminal. It does not say how much of the context each part takes.</p>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .over {
    position: fixed;
    inset: 0;
    z-index: 70;
    background: rgba(0, 0, 0, 0.35);
    display: grid;
    place-items: center;
  }
  .box {
    width: min(620px, 94vw);
    max-height: 84vh;
    display: flex;
    flex-direction: column;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 16px;
    box-shadow: var(--shadow);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px 6px 18px;
  }
  h2 {
    font-family: var(--display);
    font-size: var(--f18);
    margin: 0;
  }
  h3 {
    font-size: var(--f13);
    margin: 16px 0 4px;
  }
  .body {
    overflow-y: auto;
    padding: 0 18px 18px;
    font-size: var(--f13);
  }
  p {
    margin: 0;
    color: var(--ink-2);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  pre {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-family: var(--mono);
    font-size: var(--f12);
    line-height: 1.5;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 10px 12px;
  }
  .parts {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 5px 12px;
    margin: 10px 0;
  }
  .track {
    height: 5px;
    border-radius: 3px;
    background: var(--sunken);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    background: var(--ink);
  }
  .n {
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .file {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    color: var(--muted);
    font-size: var(--f12);
    overflow-wrap: anywhere;
  }
  details {
    margin-top: 8px;
  }
  summary {
    cursor: pointer;
  }
</style>
