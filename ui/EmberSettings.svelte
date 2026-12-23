<script lang="ts">
  // Ember's section in Settings: the accounts, what happens at a usage limit, and the programs behind
  // each provider. Models, effort and access are chosen where they are used, under the message box.
  import { untrack } from "svelte";
  import type { Settings } from "@shell/shell.svelte";
  import type { EmberSettings } from "./ipc";
  import { app } from "./store.svelte";

  let props: { draft: Settings } = $props();
  // The shared draft, read as Ember's fields (the same object: edits are saved with the rest).
  const draft = untrack(() => props.draft) as EmberSettings;
  let extra = $state(untrack(() => (draft.extraArgs ?? []).join(" ")));
  const found = (id: string) => (app.catalog.providers.find((p) => p.id === id)?.found ? "found where it is usually installed" : "not found: put its path here");
</script>

<h4>Claude accounts</h4>
{#each draft.accounts as acc (acc.id)}
  <div class="acc">
    <span class="id">{acc.id}</span>
    <label>Label <input class="field" bind:value={acc.label} /></label>
    <label>
      Config folder
      <input class="field" value={acc.configDir ?? ""} placeholder="Claude Code's own (~\\.claude)" oninput={(e) => (acc.configDir = e.currentTarget.value || null)} />
    </label>
  </div>
{/each}

<h4>At a usage limit</h4>
<label class="check"><input type="checkbox" checked={draft.resumeAfterLimit ?? true} onchange={(e) => (draft.resumeAfterLimit = e.currentTarget.checked)} /> A chat that was working goes on by itself when the limit resets</label>
<label class="check">
  <input type="checkbox" checked={draft.moveWhenLimited ?? true} disabled={!(draft.resumeAfterLimit ?? true)} onchange={(e) => (draft.moveWhenLimited = e.currentTarget.checked)} />
  A worker goes on at once on your other account, when that one has room
</label>

<h4>Programs</h4>
<label>Claude Code <input class="field" bind:value={draft.claudePath} /></label>
<label>Codex <input class="field" value={draft.codexPath ?? ""} placeholder={found("codex")} oninput={(e) => (draft.codexPath = e.currentTarget.value || null)} /></label>
<label>Gemini (agy) <input class="field" value={draft.agyPath ?? ""} placeholder={found("gemini")} oninput={(e) => (draft.agyPath = e.currentTarget.value || null)} /></label>
<label class="check"><input type="checkbox" bind:checked={draft.skipPermissions} /> Claude's full access never asks (--dangerously-skip-permissions); off, it asks you in the chat</label>
<label>More arguments for every Claude chat <input class="field" bind:value={extra} oninput={() => (draft.extraArgs = extra.split(/\s+/).filter(Boolean))} placeholder="--add-dir C:\\Shared" /></label>
<p class="note">Counts for chats started from now on.</p>

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--ink-2);
    font-size: var(--f12-5);
    margin-top: 6px;
  }
  .check {
    flex-direction: row;
    align-items: flex-start;
    gap: 8px;
    color: var(--ink);
    font-size: var(--f13);
  }
  h4 {
    margin: 16px 0 4px;
    font-size: var(--f13);
  }
  .acc {
    display: grid;
    grid-template-columns: 48px 1fr 2fr;
    gap: 10px;
    align-items: end;
  }
  .id {
    padding-bottom: 6px;
    color: var(--muted);
  }
  .note {
    color: var(--muted);
    font-size: var(--f12);
  }
  @media (max-width: 760px) {
    .acc {
      grid-template-columns: 1fr;
      gap: 2px;
      margin-bottom: 10px;
    }
  }
</style>
