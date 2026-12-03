<script lang="ts">
  // Ember's section in Settings: claude.exe, its arguments, the accounts. Applies to threads started from now on.
  import { untrack } from "svelte";
  import type { Settings } from "@shell/shell.svelte";
  import type { EmberSettings } from "./ipc";

  let props: { draft: Settings } = $props();
  // The shared draft, read as Ember's fields (the same object: edits are saved with the rest).
  const draft = untrack(() => props.draft) as EmberSettings;
  let extra = $state(untrack(() => draft.extraArgs.join(" ")));
</script>

<label>claude.exe <input class="field" bind:value={draft.claudePath} /></label>
<label class="check"><input type="checkbox" bind:checked={draft.skipPermissions} /> Start threads with --dangerously-skip-permissions</label>
<label>More arguments for every thread <input class="field" bind:value={extra} oninput={() => (draft.extraArgs = extra.split(/\s+/).filter(Boolean))} placeholder="--model opus" /></label>
<h4>Accounts</h4>
{#each draft.accounts as acc (acc.id)}
  <div class="acc">
    <span class="id">{acc.id}</span>
    <label>Label <input class="field" bind:value={acc.label} /></label>
    <label>
      Config folder
      <input
        class="field"
        value={acc.configDir ?? ""}
        placeholder="(Claude Code's default, ~\.claude)"
        oninput={(e) => (acc.configDir = (e.currentTarget as HTMLInputElement).value || null)}
      />
    </label>
  </div>
{/each}
<p class="note">Changes apply to threads started from now on.</p>

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--ink-2);
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    color: var(--ink);
  }
  input[type="checkbox"] {
    accent-color: var(--accent);
  }
  h4 {
    margin: 4px 0 0;
    font-size: 12px;
    font-weight: 400;
    color: var(--muted);
  }
  .acc {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 8px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .acc .id {
    grid-column: 1 / -1;
    font-size: 12px;
    color: var(--muted);
  }
  .note {
    font-size: 12px;
    color: var(--muted);
    margin: 0;
  }
</style>
