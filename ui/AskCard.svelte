<script lang="ts">
  // Something the chat asks the person: a question with options, a plan to approve, a permission.
  // It waits here and on every other device; the first answer counts.
  import type { Ask } from "./chat.svelte";
  import { toolLine } from "./chat.svelte";
  import Icon from "@shell/Icon.svelte";
  import Markdown from "./Markdown.svelte";

  let { ask, answer }: { ask: Ask; answer: (said: { allow: boolean; answers?: Record<string, string>; message?: string }) => Promise<unknown> } = $props();

  type Option = { label: string; description?: string; preview?: string };
  type Question = { question: string; header?: string; options: Option[]; multiSelect?: boolean };
  let questions = $derived<Question[]>(ask.tool === "AskUserQuestion" ? (ask.input.questions ?? []) : []);
  let plan = $derived<string | null>(ask.tool === "ExitPlanMode" ? String(ask.input.plan ?? "") : null);
  let picked = $state<Record<string, string[]>>({});
  let other = $state<Record<string, string>>({});
  let why = $state("");
  let busy = $state(false);

  let waits = $derived(ask.said === undefined);
  /** One question with one answer: a tap is enough. */
  let single = $derived(questions.length === 1 && !questions[0].multiSelect);
  let full = $derived(questions.every((q) => (picked[q.question]?.length ?? 0) > 0 || (other[q.question] ?? "").trim()));

  async function say(said: Parameters<typeof answer>[0]) {
    if (busy) return;
    busy = true;
    try {
      await answer(said);
    } finally {
      busy = false;
    }
  }

  function tap(q: Question, o: Option) {
    if (single) {
      void say({ allow: true, answers: { [q.question]: o.label } });
      return;
    }
    const has = picked[q.question] ?? [];
    picked[q.question] = q.multiSelect ? (has.includes(o.label) ? has.filter((l) => l !== o.label) : [...has, o.label]) : [o.label];
  }

  function submit() {
    const answers: Record<string, string> = {};
    for (const q of questions) answers[q.question] = [...(picked[q.question] ?? []), (other[q.question] ?? "").trim()].filter(Boolean).join(", ");
    void say({ allow: true, answers });
  }

  const chosen = (q: Question, o: Option) => (waits ? picked[q.question]?.includes(o.label) : (ask.said?.answers?.[q.question] ?? "").split(", ").includes(o.label));
</script>

<div class="ask" class:waits data-ask={ask.ask}>
  {#if questions.length}
    {#each questions as q (q.question)}
      <div class="q">
        {#if q.header}<span class="tag">{q.header}</span>{/if}
        <div class="text selectable">{q.question}</div>
        {#each q.options as o (o.label)}
          <button class="option" class:on={chosen(q, o)} disabled={!waits || busy} onclick={() => tap(q, o)}>
            <span class="mark" class:round={!q.multiSelect}>{#if chosen(q, o)}<Icon name="check" size={12} stroke={2.4} />{/if}</span>
            <span class="two"><b>{o.label}</b>{#if o.description}<small>{o.description}</small>{/if}{#if o.preview}<pre>{o.preview}</pre>{/if}</span>
          </button>
        {/each}
        {#if waits}
          <input class="field" placeholder="Something else…" bind:value={other[q.question]} onkeydown={(e) => e.key === "Enter" && full && submit()} />
        {:else if ask.said?.answers?.[q.question] && !q.options.some((o) => chosen(q, o))}
          <div class="said">{ask.said.answers[q.question]}</div>
        {/if}
      </div>
    {/each}
    {#if waits}
      <div class="row">
        <button class="btn" disabled={busy} onclick={() => say({ allow: false, message: "The person skipped the question. Use your own judgement and go on." })}>Skip</button>
        <span class="grow"></span>
        {#if !single || (other[questions[0].question] ?? "").trim()}<button class="btn primary" disabled={!full || busy} onclick={submit}>Answer</button>{/if}
      </div>
    {/if}
  {:else}
    <span class="tag">{plan === null ? "Permission" : "Plan"}</span>
    {#if plan !== null}
      <div class="plan"><Markdown text={plan} /></div>
    {:else}
      {@const line = toolLine(ask.tool, ask.input)}
      <div class="text">{ask.title ?? `${line.verb} ${line.what}`}</div>
      {#if ask.why}<small>{ask.why}</small>{/if}
      <pre class="selectable">{ask.input.command ?? JSON.stringify(ask.input, null, 2)}</pre>
    {/if}
    {#if waits}
      <input class="field" placeholder={plan === null ? "If not, why (it reads this)" : "What to change in the plan"} bind:value={why} />
      <div class="row">
        <button class="btn" disabled={busy} onclick={() => say({ allow: false, message: why })}>{plan === null ? "Don't allow" : "Keep planning"}</button>
        <span class="grow"></span>
        <button class="btn primary" disabled={busy} onclick={() => say({ allow: true })}>{plan === null ? "Allow" : "Start the work"}</button>
      </div>
    {/if}
  {/if}
  {#if !waits}<div class="over">{ask.said === null ? "No longer asked" : ask.said?.allow ? "Answered" : "Turned down"}</div>{/if}
</div>

<style>
  .ask {
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 12px 14px;
    background: var(--surface);
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: var(--f13);
  }
  .ask.waits {
    border-color: var(--ink);
  }
  .q {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .tag {
    align-self: flex-start;
    font-size: 11px;
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 0 6px;
  }
  .text {
    font-weight: 600;
    font-size: var(--f14);
  }
  .option {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    text-align: left;
    border: 1px solid var(--line);
    background: var(--panel);
    border-radius: 13px;
    padding: 9px 12px;
    cursor: pointer;
  }
  .option:hover:not(:disabled) {
    border-color: var(--rule);
  }
  .option:disabled {
    cursor: default;
    color: var(--muted);
  }
  .option.on {
    border-color: var(--ink);
    color: var(--ink);
  }
  .mark {
    flex: none;
    width: 16px;
    height: 16px;
    margin-top: 1px;
    border-radius: 4px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.5px var(--rule);
  }
  .mark.round {
    border-radius: 50%;
  }
  .on .mark {
    background: var(--ink);
    color: var(--paper);
    box-shadow: none;
  }
  .two {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  small,
  .over {
    color: var(--muted);
    font-size: var(--f12);
  }
  .plan {
    max-height: 50vh;
    overflow-y: auto;
  }
  pre {
    margin: 0;
    font-family: var(--mono);
    font-size: var(--f12);
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px 10px;
    max-height: 220px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .field {
    width: 100%;
    padding: 7px 10px;
    border-radius: 10px;
  }
</style>
