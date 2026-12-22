<script lang="ts">
  // Ember's section in Settings: claude.exe, its arguments, the accounts. Applies to threads started from now on.
  import { untrack } from "svelte";
  import type { Settings } from "@shell/shell.svelte";
  import { onMount } from "svelte";
  import { api, type EmberSettings } from "./ipc";
  import { root, projectName } from "./store.svelte";
  import { EFFORT_LABEL, seatEfforts, seatGroups, seatModelLabel } from "./catalog";
  import { station, loadCatalog, loadQuotas } from "./workstation.svelte";

  let props: { draft: Settings } = $props();
  // The shared draft, read as Ember's fields (the same object: edits are saved with the rest).
  const draft = untrack(() => props.draft) as EmberSettings;
  let extra = $state(untrack(() => draft.extraArgs.join(" ")));

  // Workstation (Android's Configuration page): the bridge applies these at once, per project.
  type Seat = { choice: string; model: string; effort: string; concise: boolean; busy: boolean };
  const ROLES = [["Orchestration", "Orchestrator"], ["Evaluator", "Evaluator"]] as const;
  const project = root();
  let seats = $state<Record<string, Seat>>({});
  let bridge = $state("Checking the Workstation bridge…");
  let note = $state("");
  let confirmReset = $state<string | null>(null);
  const concise = $derived(seats.Orchestration?.concise ?? true);

  async function loadSeats() {
    try {
      const r = await api.station<{ seats: Record<string, Seat> }>("/seats", { role: "Orchestration", project });
      seats = r.seats;
    } catch (e) {
      note = String(e);
    }
  }
  async function set(role: string, body: Record<string, unknown>, said: string) {
    try {
      await api.station("/config", { role, project, ...body });
      note = said;
    } catch (e) {
      note = String(e);
    }
    await loadSeats();
  }
  async function reset(role: string, label: string) {
    confirmReset = null;
    try {
      await api.station("/reset", { role, project });
      note = `${label} context cleared`;
    } catch (e) {
      note = String(e);
    }
  }
  onMount(() => {
    api.station<{ ok: boolean; dispatch?: string; tailscale?: string }>("/health", { role: "Orchestration" })
      .then((h) => (bridge = `Connected on this PC (127.0.0.1:8766${h.tailscale ? `, Tailscale ${h.tailscale}` : ""}) · cards ${h.dispatch ?? "?"}`))
      .catch((e) => (bridge = String(e)));
    void loadSeats();
    void loadCatalog();
    void loadQuotas();
  });
  const age = (at: number) => (at ? `read ${new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` : "not read yet");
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

<h4>Workstation · {projectName(project)}</h4>
<p class="note" data-bridge>{bridge}. The pairing token stays in the core (Android's USB / Tailscale and URL settings don't apply on this PC).</p>
{#each ROLES as [role, label]}
  {@const seat = seats[role]}
  <div class="seat" data-seat={role}>
    <span class="id">{label}{seat?.busy ? " · answering" : ""}</span>
    {#if seat}
      <label>Model
        <select aria-label="{label} model" value={seat.choice} onchange={(e) => set(role, { choice: e.currentTarget.value }, `${label} model: ${seatModelLabel(station.catalog, e.currentTarget.value)}`)}>
          {#each seatGroups(station.catalog, seat.choice, seat.model) as g}
            {#if g.label}
              <optgroup label={g.label}>
                {#each g.options as o}<option value={o.value} disabled={!o.choice}>{o.label}</option>{/each}
              </optgroup>
            {:else}
              {#each g.options as o}<option value={o.value}>{o.label}</option>{/each}
            {/if}
          {/each}
        </select>
      </label>
      <label>Effort
        <select aria-label="{label} effort" value={seat.effort} onchange={(e) => set(role, { effort: e.currentTarget.value }, `${label} effort: ${e.currentTarget.value}`)}>
          {#each seatEfforts(seat.model) as ef}<option value={ef}>{EFFORT_LABEL[ef]}</option>{/each}
        </select>
      </label>
      {#if confirmReset === role}
        <button class="btn" onclick={() => reset(role, label)}>Clear {label} context</button>
        <button class="btn" onclick={() => (confirmReset = null)}>Keep it</button>
      {:else}
        <button class="btn" onclick={() => (confirmReset = role)}>Reset {label} context…</button>
      {/if}
    {:else}
      <span class="note">—</span>
    {/if}
  </div>
{/each}
<label>Reply and report style
  <select aria-label="Reply style" disabled={!seats.Orchestration} onchange={async (e) => {
    const on = e.currentTarget.value === "concise";
    for (const [role] of ROLES) await set(role, { concise: on }, on ? "Concise mode on" : "Detailed mode on");
  }}>
    <option value="concise" selected={concise}>Concise</option>
    <option value="detailed" selected={!concise}>Detailed</option>
  </select>
</label>
<p class="note">Workers' Claude account (auto / main / sub), provider, model, effort, folder, sandbox and files are set per worker on the Dispatch Card. Models: {station.live ? "the bridge's catalog" : "the built-in catalog (bridge offline)"}.</p>
<div class="quotas">
  <span class="id">Provider quotas · used in the 5-hour · 7-day windows · {age(station.quotasAt)}</span>
  <button class="btn" onclick={() => loadQuotas(true)}>Refresh</button>
  {#each station.quotas as q}
    <div class="q" data-quota={q.key}>
      <span>{q.name} <small>{q.tag}</small></span>
      {#if q.key === "DeepSeek"}<b>{q.balance || "—"}</b>
      {:else}<b>5h {q.short ?? "—"}%</b><b>7d {q.week ?? "—"}%</b>{/if}
      <small>{q.limited ? "limited" : q.stale ? "stale" : ""}</small>
    </div>
  {/each}
</div>
{#if note}<p class="note" role="status">{note}</p>{/if}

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
  .seat {
    display: grid;
    grid-template-columns: 1fr 1fr auto auto;
    gap: 8px;
    align-items: end;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .seat .id,
  .quotas .id {
    grid-column: 1 / -1;
    font-size: 12px;
    color: var(--muted);
  }
  .quotas {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .quotas .id {
    grid-column: 1;
  }
  .q {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: 1.4fr 1fr 1fr 0.6fr;
    gap: 8px;
    font-size: 13px;
  }
  .q small {
    color: var(--muted);
    font-size: 11px;
  }
  .btn {
    font: inherit;
    font-size: 12px;
    padding: 5px 9px;
    border-radius: 7px;
    border: 1px solid var(--line);
    background: none;
    color: var(--ink);
  }
  select {
    font: inherit;
    padding: 5px;
    border-radius: 6px;
    border: 1px solid var(--line);
    background: var(--paper);
    color: var(--ink);
  }
  .note {
    font-size: 12px;
    color: var(--muted);
    margin: 0;
  }
</style>
