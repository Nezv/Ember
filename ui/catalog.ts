// What a chat can run on, as the core lists it (core/src/catalog.rs), and the rules the controls
// follow: which model belongs to which provider, which efforts it takes, whether there is an account
// to choose. Pure: tested by test/catalog.test.ts with Node alone.

export type Access = "full" | "write" | "read";

export interface Model {
  id: string;
  label: string;
  note?: string;
  efforts: string[];
  /** An earlier version: listed after the others. */
  older?: boolean;
}

export interface Provider {
  id: string;
  label: string;
  models: Model[];
  /** Claude only: whose subscription it runs on. */
  accounts: { id: string; label: string }[];
  access: Access[];
  /** Its program is on this PC. */
  found: boolean;
}

export interface Catalog {
  providers: Provider[];
}

export interface Choice {
  model: string | null;
  effort: string | null;
  account: string | null;
  access: Access | null;
}

/** What new chats start with: the last choices, per provider. */
export interface Choices {
  provider: string;
  choices: Record<string, Choice>;
  /** What the Orchestrator and the Evaluator run on, each its own. */
  seats?: Record<string, Choice & { provider: string }>;
  /** They answer briefly. */
  concise?: boolean;
  /** Tokens a Claude chat grows to before it is compacted. */
  context?: number;
}

/** What the controls show and change, for a new chat or an open one. */
export interface Setup {
  provider: string;
  model: string | null;
  effort: string | null;
  /** null = the account with most room. */
  account: string | null;
  access: Access;
}

export const EFFORT_LABEL: Record<string, string> = {
  none: "None",
  low: "Low",
  medium: "Medium",
  high: "High",
  xhigh: "Extra high",
  max: "Max",
  ultra: "Ultra",
  persistent: "Persistent",
};

export const EFFORT_NOTE: Record<string, string> = {
  low: "Quick answers, little thinking",
  medium: "The usual balance",
  high: "Thinks longer, for harder work",
  xhigh: "For hard problems",
  max: "The most thinking, slowest",
  ultra: "Beyond max, for the hardest work",
  persistent: "Keeps at it until it is done",
};

export const ACCESS_LABEL: Record<Access, string> = { full: "Full access", write: "This folder", read: "Read only" };
/** The same where there is little room (a phone). */
export const ACCESS_SHORT: Record<Access, string> = { full: "Full", write: "Folder", read: "Read" };
export const ACCESS_NOTE: Record<Access, string> = {
  full: "Everything on this PC, without asking",
  write: "Changes files in the project's folder",
  read: "Reads and plans, changes nothing",
};

/** The models a chat is offered, in this order (D32): one row of buttons, no provider to pick first. */
export const PICKS: { id: string; provider: string; label: string }[] = [
  { id: "opus", provider: "claude", label: "Opus 5.6" },
  { id: "sonnet", provider: "claude", label: "Sonnet 5.6" },
  { id: "gpt-6.3-astra", provider: "codex", label: "Astra 6.3" },
  { id: "gemini-4-neon", provider: "gemini", label: "Neon 4" },
  { id: "gemini-4-carbon", provider: "gemini", label: "Carbon 4" },
];

const LADDER = Object.keys(EFFORT_LABEL);

export function provider(cat: Catalog, id: string): Provider | undefined {
  return cat.providers.find((p) => p.id === id);
}

/** The provider and model behind a model's id ("opus", "claude-opus-5-6", "gpt-6.2-sol"). */
export function find(cat: Catalog, model: string | null): { provider: Provider; model: Model } | null {
  if (!model) return null;
  for (const p of cat.providers) {
    const m = p.models.find((m) => m.id === model);
    if (m) return { provider: p, model: m };
  }
  // One of the picks its program does not list (yet).
  const pick = PICKS.find((x) => x.id === model);
  const p = pick && provider(cat, pick.provider);
  return p ? { provider: p, model: { id: pick.id, label: pick.label, efforts: ["low", "medium", "high"] } } : null;
}

/** "Opus 5.6"; a model the list doesn't know by its own name, made readable. */
export function modelLabel(cat: Catalog, id: string | null | undefined): string {
  if (!id) return "Default model";
  const pick = PICKS.find((p) => p.id === id);
  if (pick) return pick.label;
  const known = find(cat, id);
  if (known) return known.model.label;
  const v = /^claude-([a-z]+)-(\d+)-(\d+)/.exec(id);
  return v ? `${v[1][0].toUpperCase()}${v[1].slice(1)} ${v[2]}.${v[3]}` : id;
}

/** The efforts the controls offer; none = the model takes none, so there is nothing to choose. */
export function efforts(cat: Catalog, model: string | null): string[] {
  const m = find(cat, model)?.model;
  if (!m) return ["low", "medium", "high", "xhigh", "max"];
  return [...m.efforts].sort((a, b) => LADDER.indexOf(a) - LADDER.indexOf(b));
}

/** The effort as a model takes it: the same, else the nearest below. */
export function fitEffort(cat: Catalog, model: string | null, effort: string | null): string | null {
  const has = efforts(cat, model);
  if (!has.length) return null;
  if (!effort) return has.includes("high") ? "high" : has[has.length - 1];
  if (has.includes(effort)) return effort;
  const below = has.filter((e) => LADDER.indexOf(e) <= LADDER.indexOf(effort));
  return below[below.length - 1] ?? has[0];
}

/** The setup a provider starts with: its last choices, made to fit. */
export function setupFor(cat: Catalog, choices: Choices, id: string): Setup {
  const p = provider(cat, id) ?? cat.providers[0];
  const c = choices.choices[p?.id ?? ""];
  const model = c?.model ?? p?.models[0]?.id ?? null;
  const usual: Access = p?.access.includes("write") ? "write" : "full";
  return {
    provider: p?.id ?? id,
    model,
    effort: fitEffort(cat, model, c?.effort ?? null),
    account: p?.accounts.some((a) => a.id === c?.account) ? c!.account : null,
    access: c?.access && p?.access.includes(c.access) ? c.access : usual,
  };
}

/** What a seat runs on: its own choice, else what new chats start with. */
export function seatSetup(cat: Catalog, choices: Choices, role: string): Setup {
  const own = choices.seats?.[role];
  return own ? setupFor(cat, { ...choices, choices: { ...choices.choices, [own.provider]: own } }, own.provider) : setupFor(cat, choices, choices.provider);
}

/** The setup after picking a model: another provider's brings that provider's own choices. */
export function pickModel(cat: Catalog, choices: Choices, now: Setup, model: string): Setup {
  const to = find(cat, model)?.provider.id ?? now.provider;
  const base = to === now.provider ? now : setupFor(cat, choices, to);
  return { ...base, model, effort: fitEffort(cat, model, to === now.provider ? now.effort : base.effort) };
}

/** Which controls make sense for a setup. */
export function controls(cat: Catalog, s: Setup): { account: boolean; effort: boolean; access: Access[] } {
  const p = provider(cat, s.provider);
  return { account: (p?.accounts.length ?? 0) > 1, effort: efforts(cat, s.model).length > 0, access: p?.access ?? ["full"] };
}

/** The models offered: the picks whose program is on this PC, and the one in use when it is another. */
export function picks(cat: Catalog, now?: Setup): { id: string; provider: string; label: string; on: boolean }[] {
  const list = PICKS.filter((p) => provider(cat, p.provider)?.found);
  if (!now?.model) return list.map((p) => ({ ...p, on: false }));
  const label = modelLabel(cat, now.model);
  const out = list.map((p) => ({ ...p, on: p.id === now.model || (p.provider === now.provider && p.label === label) }));
  return out.some((p) => p.on) ? out : [...out, { id: now.model, provider: now.provider, label, on: true }];
}
