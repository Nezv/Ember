<script lang="ts">
  // A run of steps (tool calls and thinking) as one line that opens: a long piece of work reads as
  // what was said, with how it was done one tap away. While it goes on, the last steps show.
  import Icon from "@shell/Icon.svelte";
  import { stepsLine, toolLine, type Item, type Tool } from "./chat.svelte";
  import type { Shot } from "./pictures";
  import Thumbs from "./Thumbs.svelte";

  let { items, going, look }: { items: Item[]; /** The last run, and the chat is at work. */ going: boolean; look: (pictures: Shot[], at: number) => void } = $props();

  let open = $state(false);
  let detail = $state<Record<string, boolean>>({});
  let tools = $derived(items.filter((i): i is Tool => i.kind === "tool"));
  let failed = $derived(tools.filter((t) => t.error).length);
  let shown = $derived(open ? items : going ? items.slice(-3) : []);
  let pictures = $derived(open ? [] : tools.flatMap((t) => t.pictures ?? []));

  /** An edit as lines taken out and put in. */
  function diff(t: Tool): { mark: string; text: string }[] | null {
    const i = t.input ?? {};
    const lines = (s: unknown, mark: string) => (typeof s === "string" && s ? s.split("\n").slice(0, 200).map((text) => ({ mark, text })) : []);
    if (t.name === "Edit" && typeof i.old_string === "string") return [...lines(i.old_string, "-"), ...lines(i.new_string, "+")];
    if (t.name === "Write" && typeof i.content === "string") return lines(i.content, "+");
    return null;
  }
  function input(t: Tool): string {
    if (typeof t.input?.command === "string") return t.input.command;
    const s = JSON.stringify(t.input, null, 2);
    return s.length > 20000 ? s.slice(0, 20000) + "\n…" : s;
  }
</script>

<div class="steps" class:open>
  {#if items.length > 1 || !going}
    <button class="fold" onclick={() => (open = !open)} aria-expanded={open}>
      <span class="sum">{tools.length ? stepsLine(tools) : "Thought about it"}{#if failed}<span class="bad">{" · "}{failed} failed</span>{/if}</span>
      <span class="chev" class:down={open}><Icon name="chevron" size={14} /></span>
    </button>
  {/if}
  {#if shown.length}
    <div class="list">
      {#each shown as it (it.key)}
        {#if it.kind === "thinking"}
          <button class="fold step" onclick={() => (detail[it.key] = !detail[it.key])}>
            <span class="mark" class:pending={it.live}></span>
            <span class="what muted">{detail[it.key] ? "Thinking" : it.text.trim().split("\n")[0].replace(/\*\*/g, "") || "Thinking"}</span>
          </button>
          {#if detail[it.key]}<div class="thinking selectable">{it.text}</div>{/if}
        {:else if it.kind === "tool"}
          {@const line = toolLine(it.name, it.input)}
          <div class="tool-call" class:err={it.error} data-tool={it.name}>
            <button class="fold step" onclick={() => (detail[it.key] = !detail[it.key])}>
              <span class="mark" class:pending={it.result === undefined && going}></span>
              <span class="what"><b>{line.verb}</b> {line.what}</span>
              {#if it.steps.length}<span class="n">{it.steps.length} step{it.steps.length === 1 ? "" : "s"}</span>{/if}
            </button>
            {#if it.steps.length && (it.result === undefined || detail[it.key])}
              <div class="sub">
                {#each detail[it.key] ? it.steps : it.steps.slice(-3) as s, i (i)}
                  <div class:said={!s.name}>{#if s.name}<b>{toolLine(s.name, {}).verb}</b>{/if} {s.summary}</div>
                {/each}
              </div>
            {/if}
            {#if it.pictures?.length}<div class="read"><Thumbs pictures={it.pictures} open={look} /></div>{/if}
            {#if detail[it.key]}
              {@const d = diff(it)}
              <div class="detail selectable">
                {#if d}
                  <pre class="diff">{#each d as l, i (i)}<span class:out={l.mark === "-"} class:in={l.mark === "+"}>{l.mark} {l.text}{"\n"}</span>{/each}</pre>
                {:else}
                  <pre>{input(it)}</pre>
                {/if}
                {#if it.result !== undefined && !(d && !it.error)}<pre class="result">{it.result || "(no output)"}</pre>{/if}
              </div>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  {/if}
  {#if pictures.length}<div class="read"><Thumbs {pictures} open={look} /></div>{/if}
</div>

<style>
  .steps {
    font-size: var(--f12-5);
    color: var(--ink-2);
    background: var(--panel);
    border-radius: 12px;
    padding: 4px 11px;
  }
  .fold {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    background: none;
    border: none;
    padding: 4px 6px;
    margin-left: -6px;
    border-radius: 8px;
    cursor: pointer;
    text-align: left;
  }
  .fold:hover {
    background: var(--panel);
  }
  .sum {
    color: var(--muted);
    font-weight: 700;
    font-size: var(--f11-5);
  }
  .bad {
    color: var(--ink);
  }
  .chev {
    color: var(--muted);
    display: inline-flex;
    transform: rotate(-90deg);
    transition: transform 0.1s;
  }
  .chev.down {
    transform: none;
  }
  .list {
    border-left: 2px solid var(--line);
    margin-left: 3px;
    padding-left: 12px;
  }
  .what {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink-2);
  }
  .what b {
    font-weight: 600;
    color: var(--ink);
  }
  .muted,
  .n {
    color: var(--muted);
  }
  .n {
    flex: none;
    font-size: var(--f11-5);
  }
  .mark {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--rule);
    flex: none;
  }
  .mark.pending {
    background: var(--ink);
    animation: pulse 1s ease-in-out infinite;
  }
  .err .mark {
    background: var(--critical);
  }
  .err .what::after {
    content: " · failed";
    color: var(--ink);
  }
  .sub {
    margin: 0 0 4px 15px;
    padding-left: 10px;
    border-left: 2px solid var(--line);
    font-size: var(--f12);
  }
  .sub div {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .said {
    color: var(--muted);
  }
  .read {
    margin: 4px 0 6px 15px;
  }
  .detail {
    margin: 4px 0 8px 15px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  pre {
    margin: 0;
    font-family: var(--mono);
    font-size: var(--f12);
    line-height: 1.45;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px 10px;
    max-height: 340px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .diff .out {
    color: var(--muted);
    text-decoration: line-through;
    text-decoration-color: var(--rule);
  }
  .diff .in {
    font-weight: 600;
  }
  .thinking {
    margin: 2px 0 6px 15px;
    color: var(--muted);
    white-space: pre-wrap;
  }
  @media (max-width: 760px) {
    .fold {
      padding: 7px 6px;
    }
  }
</style>
