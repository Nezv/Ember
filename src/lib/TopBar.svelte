<script lang="ts">
  // Project folder on the left, the mode switch in the middle, theme and settings on the right.
  import { ask, open } from "@tauri-apps/plugin-dialog";
  import { api } from "./ipc";
  import ModeSwitch from "./ModeSwitch.svelte";
  import { app, keep, showError } from "./store.svelte";
  import { resolve, type ThemeChoice } from "./theme";

  let { onSettings }: { onSettings: () => void } = $props();

  let project = $derived(app.settings?.projectDir ?? null);
  let projectName = $derived(project ? project.split(/[\\/]/).filter(Boolean).pop() : null);

  async function pickProject() {
    const dir = await open({ directory: true, defaultPath: project ?? undefined, title: "Project folder" });
    if (typeof dir !== "string" || dir === project) return;
    const ok = await ask(
      `Start both Masters again in ${dir}? The current Masters end (their conversations stay on disk); worker threads keep running.`,
      { title: "Change project", kind: "info" },
    );
    if (!ok) return;
    try {
      await api.setProject(dir);
      if (app.settings) app.settings.projectDir = dir;
    } catch (e) {
      showError(e);
    }
  }

  const themes: { id: ThemeChoice; label: string }[] = [
    { id: "dark", label: "Dark" },
    { id: "light", label: "Light" },
    { id: "system", label: "System" },
  ];

  function setTheme(id: ThemeChoice) {
    app.themeChoice = id;
    app.theme = resolve(id);
    keep("theme", id);
  }
</script>

<header class="bar">
  <div class="left">
    <span class="app">{app.settings?.appName ?? "Tandem"}</span>
    <button class="folder" title={project ?? "Choose the project folder"} onclick={pickProject}>
      <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
        <path d="M1.5 3.5h4l1.5 1.5h7.5v8h-13z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" />
      </svg>
      {projectName ?? "Choose project…"}
    </button>
  </div>
  <div class="center"><ModeSwitch /></div>
  <div class="right">
    <div class="themes" role="radiogroup" aria-label="Theme">
      {#each themes as t (t.id)}
        <button role="radio" aria-checked={app.themeChoice === t.id} class:on={app.themeChoice === t.id} onclick={() => setTheme(t.id)}>{t.label}</button>
      {/each}
    </div>
    <button class="gear" title="Settings" aria-label="Settings" onclick={onSettings}>
      <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true">
        <circle cx="8" cy="8" r="2.2" fill="none" stroke="currentColor" stroke-width="1.3" />
        <path
          d="M8 1.5v1.8M8 12.7v1.8M1.5 8h1.8M12.7 8h1.8M3.4 3.4l1.3 1.3M11.3 11.3l1.3 1.3M3.4 12.6l1.3-1.3M11.3 4.7l1.3-1.3"
          stroke="currentColor"
          stroke-width="1.3"
          stroke-linecap="round"
        />
      </svg>
    </button>
  </div>
</header>

<style>
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    height: 44px;
    padding: 0 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    gap: 12px;
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .right {
    justify-content: flex-end;
  }
  .app {
    font-weight: 650;
    letter-spacing: 0.02em;
  }
  .folder {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 1px solid var(--line);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    padding: 4px 10px;
    border-radius: 6px;
    cursor: pointer;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    max-width: 320px;
  }
  .folder:hover,
  .gear:hover {
    background: var(--hover);
  }
  .themes {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: 6px;
    overflow: hidden;
  }
  .themes button {
    border: none;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 12px;
    padding: 4px 9px;
    cursor: pointer;
  }
  .themes button.on {
    background: var(--active);
    color: var(--text);
  }
  .gear {
    display: inline-flex;
    border: none;
    background: none;
    color: var(--muted);
    padding: 6px;
    border-radius: 6px;
    cursor: pointer;
  }
</style>
