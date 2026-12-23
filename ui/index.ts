// Ember, the agentic-coding module: chats with Claude, Codex and Gemini in the project's folder, the
// Orchestrator and the Evaluator, and the accounts' usage. Its core is GitHub\Workstation\Desktop\Modules\Ember\core
// (`ember_core`), reached through Shell's module_call.
import type { ShellModule } from "@shell/types";
import BurstIcon from "./BurstIcon.svelte";
import type { Catalog, Choices } from "./catalog";
import type { Card } from "./dispatch";
import type { Batch } from "./evals";
import EmberPage from "./EmberPage.svelte";
import EmberRight from "./EmberRight.svelte";
import EmberSettings from "./EmberSettings.svelte";
import { api, on, settings, type InitData, type Places, type Project, type Quota, type ThreadInfo, type Wake } from "./ipc";
import Sidebar from "./Sidebar.svelte";
import { app, ember, goBack, loadReports, showError, takeCards, takeThreads, takeChoices } from "./store.svelte";

export const emberModule: ShellModule = {
  id: "ember",
  title: "Ember",
  icon: BurstIcon,
  page: EmberPage,
  left: Sidebar,
  right: EmberRight,
  settings: EmberSettings,
  back: goBack,
  init(d: InitData) {
    ember.port = d.port;
    ember.dataDir = d.dataDir;
    ember.home = d.home;
    app.catalog = d.catalog;
    app.choices = d.choices;
    app.wakes = d.wakes;
    app.evals = d.evals;
    app.places = d.places;
    takeCards(d.cards);
    app.ready = true;
    app.threads = d.threads;
    const off = [
      on<{ changed: ThreadInfo[]; gone: number[] }>("threads", takeThreads),
      on<Card[]>("cards", takeCards),
      on<Wake[]>("wakes", (w) => (app.wakes = w)),
      on<Batch[]>("evals", (b) => (app.evals = b)),
      on<Catalog>("catalog", (c) => (app.catalog = c)),
      on<Choices>("choices", takeChoices),
      on<{ items: Quota[] }>("quotas", (q) => (app.quotas = q.items)),
      on("reports", loadReports),
      on<Places>("places", (p) => (app.places = p)),
      on<Project[]>("projects", (p) => {
        const s = settings();
        if (s) s.projects = p;
      }),
    ];
    // The threads saved at the last close come back listed at once, ended under History: none of
    // them starts by itself (D18); a message starts one again.
    if (d.saved.length) api.resumeSaved([]).catch(showError);
    return () => off.forEach((o) => void o.then((f) => f()));
  },
};
