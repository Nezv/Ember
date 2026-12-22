// The one model catalog every Workstation selector uses (Orchestrator, Evaluator, Dispatch Card
// workers, settings). Its source of truth is the bridge's `/models` answer, which is Android's
// `workstation/jobs.py::catalog()`; `FALLBACK` mirrors that function's built-in lists (plus the
// models its Orchestrator prompt names) for when the bridge can't be reached. Pure: tested by
// test/catalog.test.ts with Node alone.

export interface CatalogModel {
  id: string;
  label: string;
  efforts: string[];
}
export interface CatalogProvider {
  id: string;
  label: string;
  models: CatalogModel[];
  accounts: string[];
  sandboxes: string[];
  contexts: string[];
}
export interface Catalog {
  providers: CatalogProvider[];
  workspaces: { name: string; path: string }[];
}

const CLAUDE_EFFORTS = ["low", "medium", "high", "xhigh", "max"];
const CODEX_EFFORTS = ["low", "medium", "high", "xhigh", "max", "ultra"];
const GEMINI_EFFORTS = ["low", "medium", "high", "xhigh"];

/** The efforts a seat (Orchestrator / Evaluator) accepts: the bridge's `conversation.EFFORTS`. */
export const SEAT_EFFORTS = ["low", "medium", "high", "xhigh", "max"];
export const EFFORT_LABEL: Record<string, string> = {
  none: "None", low: "Low", medium: "Medium", high: "High", xhigh: "Extra High", max: "Max", ultra: "Ultra", persistent: "Persistent",
};

/** Android's `jobs.catalog()` built-in lists, plus gpt-6.1-terra which its Orchestrator offers. */
export const FALLBACK: Catalog = {
  providers: [
    {
      id: "claude", label: "Claude (Ember)", accounts: ["auto", "main", "sub"], sandboxes: ["workspace-write"], contexts: ["default", "1m"],
      models: [
        { id: "opus", label: "Opus 5.6", efforts: CLAUDE_EFFORTS },
        { id: "sonnet", label: "Sonnet 5.6", efforts: CLAUDE_EFFORTS },
        { id: "haiku", label: "Claude Haiku", efforts: ["low", "medium", "high"] },
      ],
    },
    {
      id: "codex", label: "Codex (OpenAI)", accounts: [], sandboxes: ["read-only", "workspace-write"], contexts: ["default", "128k", "200k", "272k", "500k", "872k"],
      models: [
        { id: "gpt-6.3-astra", label: "Astra 6.3", efforts: [...CODEX_EFFORTS, "persistent"] },
        { id: "gpt-6.2-sol", label: "GPT-6.2-Sol", efforts: CODEX_EFFORTS },
        { id: "gpt-6.1-terra", label: "GPT-6.1 Terra", efforts: CODEX_EFFORTS },
      ],
    },
    {
      id: "gemini", label: "Gemini (agy)", accounts: [], sandboxes: ["read-only", "workspace-write"], contexts: ["default"],
      models: [
        { id: "gemini-4-neon", label: "Neon 4", efforts: GEMINI_EFFORTS },
        { id: "gemini-4-carbon", label: "Carbon 4", efforts: ["low", "medium", "high"] },
        { id: "gemini-helium", label: "Gemini Helium", efforts: GEMINI_EFFORTS },
        { id: "gemini-4-hydrogen", label: "Gemini Hydrogen", efforts: GEMINI_EFFORTS },
      ],
    },
    // jobs.PROVIDERS has "review" (an Evaluator-only pass, no model of its own); Android's worker editor lists it.
    { id: "review", label: "Review (Evaluator)", accounts: [], sandboxes: ["read-only"], contexts: ["default"], models: [] },
  ],
  workspaces: [],
};

/** Display names the bridge leaves generic. */
const LABELS = new Map(FALLBACK.providers.flatMap(p => p.models.map(m => [m.id, m.label] as const)));

function asList(v: unknown): string[] {
  return Array.isArray(v) ? v.map(String).filter(Boolean) : [];
}

/** The bridge's `/models` answer as a Catalog, with every FALLBACK provider and model kept, so a
 * partial answer (agy or codex missing on this PC) never hides a model Android lists. */
export function fromBridge(raw: unknown): Catalog {
  const live = (raw && typeof raw === "object" ? raw : {}) as Record<string, any>;
  const providers: CatalogProvider[] = [];
  const liveProviders: any[] = Array.isArray(live.providers) ? live.providers : [];
  const ids = [...new Set([...liveProviders.map((p) => String(p?.id ?? "")).filter(Boolean), ...FALLBACK.providers.map((p) => p.id)])];
  for (const id of ids) {
    const lp = liveProviders.find((p) => p?.id === id);
    const fp = FALLBACK.providers.find((p) => p.id === id);
    const models: CatalogModel[] = [];
    for (const m of [...(Array.isArray(lp?.models) ? lp.models : []), ...(fp?.models ?? [])]) {
      const mid = String(m?.id ?? "");
      if (!mid || models.some((x) => x.id === mid)) continue;
      const efforts = asList(m.efforts);
      // agy lists efforts in any order: keep the catalog's ladder order.
      const order = Object.keys(EFFORT_LABEL);
      efforts.sort((a, b) => order.indexOf(a) - order.indexOf(b));
      models.push({ id: mid, label: LABELS.get(mid) ?? (String(m.label || mid)), efforts: efforts.length ? efforts : ["high"] });
    }
    const contexts = asList(lp?.context_presets ?? lp?.contexts);
    providers.push({
      id,
      label: String(lp?.label || fp?.label || id),
      models,
      accounts: lp ? asList(lp.accounts) : (fp?.accounts ?? []),
      sandboxes: asList(lp?.sandboxes).length ? asList(lp.sandboxes) : (fp?.sandboxes ?? ["read-only", "workspace-write"]),
      contexts: contexts.length ? contexts : (fp?.contexts ?? ["default"]),
    });
  }
  const workspaces = Array.isArray(live.workspaces)
    ? live.workspaces.filter((w: any) => w && w.name && w.path).map((w: any) => ({ name: String(w.name), path: String(w.path) }))
    : [];
  return { providers, workspaces };
}

export function provider(cat: Catalog, id: string): CatalogProvider | undefined {
  return cat.providers.find((p) => p.id === id);
}

export function model(cat: Catalog, providerId: string, modelId: string): CatalogModel | undefined {
  return provider(cat, providerId)?.models.find((m) => m.id === modelId);
}

/** Every provider/model pair, in catalog order. */
export function allModels(cat: Catalog): { provider: string; id: string; label: string }[] {
  return cat.providers.flatMap((p) => p.models.map((m) => ({ provider: p.id, id: m.id, label: m.label })));
}

// --- Seats (Orchestrator / Evaluator) ------------------------------------------------------------

/** What the running bridge's seat accepts as `choice` (Android `conversation.MODEL_CHOICES`), and
 * the catalog model each one is. Any other catalog model is listed in the seat's menu but can't be
 * picked until the bridge routes it. */
export const SEAT_CHOICES: Record<string, { provider: string; model: string }> = {
  neon: { provider: "gemini", model: "gemini-4-neon" },
  carbon: { provider: "gemini", model: "gemini-4-carbon" },
  astra: { provider: "codex", model: "gpt-6.3-astra" },
  opus: { provider: "claude", model: "opus" },
  sonnet: { provider: "claude", model: "sonnet" },
  haiku: { provider: "claude", model: "haiku" },
};

/** Match the effort limits enforced by the conversation bridge, including Auto's current route. */
export function seatEfforts(effective: string): string[] {
  const route = SEAT_CHOICES[effective];
  const supported = route && model(FALLBACK, route.provider, route.model)?.efforts;
  return SEAT_EFFORTS.filter(e => !supported || supported.includes(e));
}

export interface SeatOption {
  /** The `<option>` value: the seat choice when the bridge takes it, else `provider:model`. */
  value: string;
  label: string;
  /** The seat choice to send to `/config`, or null when the bridge doesn't route this model. */
  choice: string | null;
}
export interface SeatGroup {
  label: string;
  options: SeatOption[];
}

function seatChoiceOf(providerId: string, modelId: string): string | null {
  for (const [choice, m] of Object.entries(SEAT_CHOICES)) if (m.provider === providerId && m.model === modelId) return choice;
  return null;
}

/** The label of what the seat runs: `opus` → "Opus 5.6", `neon` → "Neon 4". */
export function seatModelLabel(cat: Catalog, choiceOrModel: string | null | undefined): string {
  if (!choiceOrModel) return "—";
  const m = SEAT_CHOICES[choiceOrModel];
  if (m) return model(cat, m.provider, m.model)?.label ?? choiceOrModel;
  return allModels(cat).find((x) => x.id === choiceOrModel)?.label ?? choiceOrModel;
}

/** The seat's model menu: Auto, then every provider's models. `current` (the seat's choice) always
 * has an option, so the menu is never blank, even for a choice this list doesn't know. */
export function seatGroups(cat: Catalog, current: string, effective: string): SeatGroup[] {
  // Only Auto has an automatic route. Keep usable choices together above worker-only models.
  const auto = current === "auto" ? `Auto · ${seatModelLabel(cat, effective)}` : "Auto";
  const options: SeatOption[] = [{ value: "auto", label: auto, choice: "auto" }];
  for (const choice of Object.keys(SEAT_CHOICES)) {
    options.push({ value: choice, label: seatModelLabel(cat, choice), choice });
  }
  const groups: SeatGroup[] = [{ label: "", options }];
  for (const p of cat.providers) {
    const workers = p.models.filter(m => !seatChoiceOf(p.id, m.id));
    if (workers.length) groups.push({
      label: p.label,
      options: workers.map(m => ({ value: `${p.id}:${m.id}`, label: m.label, choice: null })),
    });
  }
  const known = groups.some((g) => g.options.some((o) => o.value === current));
  if (current && !known) groups[0].options.push({ value: current, label: current, choice: current });
  return groups;
}

// --- Quotas (the bridge's `/consumption`, Android's Usage page) ---------------------------------

export interface QuotaRow {
  key: string;
  name: string;
  tag: string;
  /** Percent used in the 5-hour and 7-day windows; null when unknown. */
  short: number | null;
  week: number | null;
  balance: string;
  stale: boolean;
  limited: boolean;
  resetsAt: string;
}

/** Android's `usageProviders`, in its order. */
export const QUOTA_PROVIDERS = [
  { key: "AnthropicX", name: "Claude Main", tag: "MAIN" },
  { key: "AnthropicY", name: "Claude Sub", tag: "SUB" },
  { key: "OpenAI", name: "Codex", tag: "CODEX" },
  { key: "Google", name: "Gemini / AGY", tag: "GEMINI" },
  { key: "DeepSeek", name: "DeepSeek", tag: "API" },
];

const pct = (v: unknown) => (typeof v === "number" && isFinite(v) ? Math.max(0, Math.min(100, Math.round(v))) : null);

export function quotaRows(raw: unknown): QuotaRow[] {
  const accounts = ((raw as any)?.accounts ?? {}) as Record<string, any>;
  return QUOTA_PROVIDERS.map((p) => {
    const d = accounts[p.key] ?? {};
    return {
      ...p,
      short: pct(d.short),
      week: pct(d.week),
      balance: String(d.balance ?? ""),
      stale: !!d.stale,
      limited: !!d.limited,
      resetsAt: String(d.resets_at ?? ""),
    };
  });
}
