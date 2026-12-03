// Ember, the agentic-coding module: Claude Code worker threads on two accounts, their chat, and the
// accounts' usage. Its core is GitHub\Ember\core (`ember_core`), reached through Shell's module_call.
import type { ShellModule } from "@shell/types";
import BurstIcon from "./BurstIcon.svelte";
import EmberPage from "./EmberPage.svelte";
import EmberRibbon from "./EmberRibbon.svelte";
import EmberRight from "./EmberRight.svelte";
import EmberSettings from "./EmberSettings.svelte";
import EmberStatus from "./EmberStatus.svelte";
import { onThreads, type InitData, type ThreadInfo } from "./ipc";
import ResumeDialog from "./ResumeDialog.svelte";
import Sidebar from "./Sidebar.svelte";
import { app, closeTab, ember, fixSelection, newThread, openThread } from "./store.svelte";

function setThreads(list: ThreadInfo[]) {
  app.threads = list;
  fixSelection();
}

function cycleTab(step: number) {
  const { tabs, selected } = app.view;
  if (!tabs.length) return;
  const i = selected === null ? -1 : tabs.indexOf(selected);
  openThread(tabs[(i + step + tabs.length) % tabs.length]);
}

export const emberModule: ShellModule = {
  id: "ember",
  title: "Ember",
  icon: BurstIcon,
  page: EmberPage,
  left: Sidebar,
  right: EmberRight,
  ribbon: EmberRibbon,
  status: EmberStatus,
  settings: EmberSettings,
  overlay: ResumeDialog,
  init(d: InitData) {
    ember.port = d.port;
    ember.dataDir = d.dataDir;
    ember.home = d.home;
    app.saved = d.saved;
    app.ready = true;
    setThreads(d.threads);
    // By default only the ones that were in the middle of something run again.
    for (const t of d.saved) ember.pickSaved[t.id] = !t.archived && (t.busy || t.status === "running" || t.status === "starting");
    const off = onThreads(setThreads);
    return () => void off.then((f) => f());
  },
  keys(e) {
    const k = e.key.toLowerCase();
    if (k === "n" && !e.shiftKey) newThread();
    else if (k === "w" && !e.shiftKey) {
      if (app.view.selected !== null) closeTab(app.view.selected);
    } else if (k === "tab") cycleTab(e.shiftKey ? -1 : 1);
    else return false;
    return true;
  },
};
