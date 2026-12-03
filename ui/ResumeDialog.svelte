<script lang="ts">
  // At start, the threads saved at the last close: the ticked ones run again, the rest come back ended.
  import { api } from "./ipc";
  import { app, ember, projectName, showError } from "./store.svelte";

  let saved = $derived(app.saved.filter((t) => !t.archived));

  async function resumeSaved() {
    const start = app.saved.filter((t) => ember.pickSaved[t.id]).map((t) => t.id);
    app.saved = [];
    await api.resumeSaved(start).catch(showError);
  }

  async function startFresh() {
    app.saved = [];
    await api.discardSaved();
  }
</script>

{#if saved.length > 0}
  <div class="backdrop">
    <div class="card">
      <h2>Pick up where you left off?</h2>
      <p>The ticked threads start running again; the others come back ended, their conversations readable.</p>
      <ul>
        {#each saved as t (t.id)}
          <li>
            <label>
              <input type="checkbox" bind:checked={ember.pickSaved[t.id]} />
              {t.title} <span class="muted">({projectName(t.project)}, {t.account}{t.busy ? ", was working" : ""})</span>
            </label>
          </li>
        {/each}
      </ul>
      <div class="buttons">
        <button class="btn" onclick={startFresh}>Start fresh</button>
        <button class="btn primary" onclick={resumeSaved}>
          {saved.some((t) => ember.pickSaved[t.id]) ? `Bring back, run ${saved.filter((t) => ember.pickSaved[t.id]).length}` : "Bring back the list"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.28);
    z-index: 40;
  }
  .card {
    width: min(460px, 90vw);
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: var(--shadow);
    padding: 20px 22px;
  }
  .card h2 {
    font-family: var(--display);
    font-weight: 400;
    margin: 0 0 8px;
    font-size: 19px;
  }
  .card p {
    margin: 0;
    color: var(--ink-2);
  }
  .card ul {
    list-style: none;
    margin: 12px 0 16px;
    padding-left: 0;
    max-height: 40vh;
    overflow: auto;
  }
  .muted {
    color: var(--muted);
  }
  .card label {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 3px 0;
    cursor: pointer;
  }
  .card input {
    accent-color: var(--accent);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
