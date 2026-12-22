// Ember, the agentic-coding module: Claude Code worker threads on two accounts, their chat, and the
// accounts' usage. Its core is GitHub\Ember\core (`ember_core`), reached through Shell's module_call.
import type { ShellModule } from "@shell/types";
import BurstIcon from "./BurstIcon.svelte";
import EmberPage from "./EmberPage.svelte";
import EmberRight from "./EmberRight.svelte";
import EmberSettings from "./EmberSettings.svelte";
import EmberStatus from "./EmberStatus.svelte";
import { api, onThreads, type InitData, type ThreadInfo } from "./ipc";
import Sidebar from "./Sidebar.svelte";
import { app, ember, fixSelection, showError } from "./store.svelte";

function setThreads(list: ThreadInfo[]) {
  app.threads = list;
  fixSelection();
}

export const emberModule: ShellModule = {
  id: "ember",
  title: "Ember",
  icon: BurstIcon,
  page: EmberPage,
  left: Sidebar,
  right: EmberRight,
  status: EmberStatus,
  settings: EmberSettings,
  init(d: InitData) {
    ember.port = d.port;
    ember.dataDir = d.dataDir;
    ember.home = d.home;
    app.ready = true;
    setThreads(d.threads);
    const off = onThreads(setThreads);
    // The threads saved at the last close come back listed at once, ended under History:
    // none of them relaunches on its own (Resume on a thread still does, by hand).
    if (d.saved.length) api.resumeSaved([]).catch(showError);
    return () => void off.then((f) => f());
  },
};
