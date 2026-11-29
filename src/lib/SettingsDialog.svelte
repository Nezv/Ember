<script lang="ts">
  // %APPDATA%\Tandem\settings.json, edited. Applies to threads started from now on.
  import { api, type Settings } from "./ipc";
  import { app, showError } from "./store.svelte";

  let { onClose, dataDir }: { onClose: () => void; dataDir: string } = $props();

  let draft = $state<Settings>(structuredClone($state.snapshot(app.settings!)));
  let extra = $state(draft.extraArgs.join(" "));

  async function save() {
    draft.extraArgs = extra.split(/\s+/).filter(Boolean);
    try {
      await api.saveSettings(draft);
      app.settings = structuredClone($state.snapshot(draft));
      onClose();
    } catch (e) {
      showError(e);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<div class="backdrop" role="presentation" onclick={onClose}>
  <div class="dialog" role="dialog" aria-label="Settings" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <h2>Settings</h2>
    <label>App name <input bind:value={draft.appName} /></label>
    <label>claude.exe <input bind:value={draft.claudePath} /></label>
    <label class="check"><input type="checkbox" bind:checked={draft.skipPermissions} /> Start threads with --dangerously-skip-permissions</label>
    <label>More arguments for every thread <input bind:value={extra} placeholder="--model opus" /></label>
    <h3>Accounts</h3>
    {#each draft.accounts as acc, i (acc.id)}
      <div class="acc">
        <span class="id">{i === 0 ? "left" : "right"} · {acc.id}</span>
        <label>Label <input bind:value={acc.label} /></label>
        <label>
          Config folder
          <input
            value={acc.configDir ?? ""}
            placeholder="(Claude Code's default, ~\.claude)"
            oninput={(e) => (acc.configDir = (e.currentTarget as HTMLInputElement).value || null)}
          />
        </label>
      </div>
    {/each}
    <p class="note">Changes apply to threads started from now on. Kept in {dataDir}\settings.json.</p>
    <div class="buttons">
      <button onclick={onClose}>Cancel</button>
      <button class="primary" onclick={save}>Save</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.4);
    display: grid;
    place-items: center;
    z-index: 60;
  }
  .dialog {
    width: min(560px, 92vw);
    max-height: 88vh;
    overflow: auto;
    background: var(--panel);
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    box-shadow: var(--shadow);
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 16px;
  }
  h3 {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--muted);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    color: var(--text);
    font-size: 13px;
  }
  input:not([type="checkbox"]) {
    font: inherit;
    font-size: 13px;
    color: var(--text);
    background: var(--bg);
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 6px 8px;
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
    margin: 4px 0 0;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
  button {
    font: inherit;
    font-size: 13px;
    padding: 6px 14px;
    border-radius: 6px;
    border: 1px solid var(--line-strong);
    background: none;
    color: var(--text);
    cursor: pointer;
  }
  button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-text);
  }
</style>
