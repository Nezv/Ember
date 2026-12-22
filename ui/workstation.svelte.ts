// What the Workstation views share: the model catalog (bridge `/models`, Android's
// `jobs.catalog`) and the provider quotas (bridge `/consumption`, Android's Usage page). Loaded once,
// refreshed on demand; the Orchestrator, Evaluator, Dispatch Card and Settings all read these.
import { api } from "./ipc";
import { FALLBACK, fromBridge, quotaRows, type Catalog, type QuotaRow } from "./catalog";

export const station = $state({
  catalog: fromBridge(null) as Catalog,
  /** True once the bridge answered `/models` (else the catalog is the built-in mirror). */
  live: false,
  quotas: quotaRows(null) as QuotaRow[],
  quotasAt: 0,
});

let loading: Promise<void> | null = null;

/** Loads the catalog once (again with `force`). The fallback stays if the bridge can't answer. */
export function loadCatalog(force = false): Promise<void> {
  if (loading && !force) return loading;
  loading = api
    .station<unknown>("/models", { role: "Orchestration", refresh: force })
    .then((raw) => {
      station.catalog = fromBridge(raw);
      station.live = true;
    })
    .catch(() => {
      if (!station.live) station.catalog = fromBridge(FALLBACK);
    });
  return loading;
}

let quotaBusy = false;
/** Reads every provider's quota (the bridge caches and refreshes slow sources itself). */
export async function loadQuotas(refresh = false): Promise<void> {
  if (quotaBusy) return;
  quotaBusy = true;
  try {
    station.quotas = quotaRows(await api.station<unknown>("/consumption", { role: "Orchestration", refresh }));
    station.quotasAt = Date.now();
  } catch {
    // Offline: the last reading stays, marked by its age.
  } finally {
    quotaBusy = false;
  }
}
