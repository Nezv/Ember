<script lang="ts">
  // Android's Configuration: the look, the reply style, then the Orchestrator and the Evaluator, each with its
  // own model. The accounts, the programs and the paired devices are in Workstation's settings.
  import { setTheme } from "@shell/shell.svelte";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type SeatRole } from "./ipc";
  import Pickers from "./Pickers.svelte";
  import Segments from "./Segments.svelte";
  import { app, chooseSeat, projectName, root, seatOf, seatSetup, setConcise, setContext, setupOf, shell, showError, showNote } from "./store.svelte";

  const SEATS: [SeatRole, string][] = [["orchestrator", "Orchestrator"], ["evaluator", "Evaluator"]];
  async function reset(role: SeatRole, name: string) {
    const t = seatOf(role);
    if (!t) return showNote(`${name} has no context yet.`);
    if (!(await ask(`${name} starts afresh in ${projectName(root())}. This conversation stays under History.`, { title: `Reset ${name} context?`, kind: "warning" }))) return;
    await api.archive(t.id, true).then(() => showNote(`${name} context cleared`)).catch(showError);
  }
</script>

<div class="scroll">
  <div class="column config">
    <h4>Appearance</h4>
    <Segments label="Appearance" name="look" options={[{ id: "light", label: "Default" }, { id: "dark", label: "Dark" }]} value={shell.theme} pick={(t) => setTheme(t as "light" | "dark")} />
    <h4>Orchestrator's replies, and report previews</h4>
    <Segments label="Style" name="style" options={[{ id: "concise", label: "Concise" }, { id: "detailed", label: "Detailed" }]} value={app.choices.concise ? "concise" : "detailed"} pick={(s) => setConcise(s === "concise")} />
    <h4>Claude's context before it compacts (from a chat's next start)</h4>
    <Segments label="Context size" name="context" options={[["128000", "128k"], ["256000", "256k"], ["400000", "400k"], ["1000000", "1M"]].map(([id, label]) => ({ id, label }))} value={String(app.choices.context ?? 256000)} pick={(t) => setContext(Number(t))} />
    <button class="pill all" onclick={() => (shell.showSettings = true)}>Accounts, programs{shell.remote ? "" : ", paired devices"}…</button>
    {#each SEATS as [role, name] (role)}
      {@const t = seatOf(role)}
      <hr class="line" />
      <section data-seat={role}>
        <h4>{name} ({projectName(root())})</h4>
        <Pickers setup={t ? setupOf(t) : seatSetup(role)} change={(s) => chooseSeat(role, s)} />
        <button class="reset" onclick={() => reset(role, name)}>Reset {name} context</button>
      </section>
    {/each}
  </div>
</div>

<style>
  .config {
    max-width: 640px;
  }
  h4 {
    font-size: 12.5px;
    color: var(--muted);
    margin: 0;
    padding: 12px 2px;
  }
  .all {
    width: 100%;
    margin: 14px 0;
    padding: 12px;
    border-radius: 18px;
    font-size: 13px;
  }
  .reset {
    display: block;
    margin-left: auto;
    border: none;
    background: none;
    color: var(--muted);
    font: 700 12.5px var(--sans);
    padding: 10px 4px 16px;
    cursor: pointer;
  }
</style>
