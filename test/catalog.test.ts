// The one model catalog (ui/catalog.ts): every provider and model Android lists is in every selector.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as c from "../ui/catalog.ts";

const REQUIRED: Record<string, string[]> = {
  claude: ["opus", "sonnet", "haiku"],
  codex: ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra"],
  gemini: ["gemini-4-neon", "gemini-4-carbon", "gemini-helium", "gemini-4-hydrogen"],
};

function assertComplete(cat: c.Catalog, where: string) {
  for (const [prov, models] of Object.entries(REQUIRED)) {
    const p = c.provider(cat, prov);
    assert.ok(p, `${where}: provider ${prov}`);
    for (const m of models) assert.ok(p!.models.some((x) => x.id === m), `${where}: ${prov}/${m}`);
  }
  assert.ok(c.provider(cat, "review"), `${where}: review`);
}

test("the fallback (bridge unreachable) lists every provider and model Android lists", () => {
  assertComplete(c.fromBridge(null), "fallback");
  assert.equal(c.model(c.FALLBACK, "claude", "opus")?.label, "Opus 5.6");
  assert.equal(c.model(c.FALLBACK, "gemini", "gemini-4-carbon")?.label, "Carbon 4");
});

test("a partial bridge answer keeps every required model; its extra models are added", () => {
  // What the live bridge answered on 2026-12-20 when codex's cache had no gpt-6.1-terra.
  const raw = {
    providers: [
      { id: "claude", label: "Claude (Ember)", models: [{ id: "sonnet", label: "Claude Sonnet", efforts: ["low", "high"] }], accounts: ["auto", "main", "sub"], sandboxes: ["workspace-write"] },
      { id: "codex", label: "Codex (OpenAI)", models: [{ id: "gpt-6.3-astra", label: "GPT-6.3-Astra", efforts: ["high"] }, { id: "gpt-reserve", label: "GPT-Reserve", efforts: ["high"] }], sandboxes: ["read-only", "workspace-write"], context_presets: ["default", "500k"] },
      { id: "gemini", label: "Gemini (agy)", models: [{ id: "gemini-4-neon", label: "Neon 4", efforts: ["high", "xhigh", "medium", "low"] }] },
    ],
    workspaces: [{ name: "Ember", path: "C:\\G\\Ember" }],
  };
  const cat = c.fromBridge(raw);
  assertComplete(cat, "partial");
  assert.ok(c.model(cat, "codex", "gpt-reserve"), "the bridge's own extra model is listed");
  assert.deepEqual(c.model(cat, "gemini", "gemini-4-neon")?.efforts, ["low", "medium", "high", "xhigh"], "efforts in ladder order");
  assert.deepEqual(c.provider(cat, "codex")?.contexts, ["default", "500k"]);
  assert.deepEqual(cat.workspaces, [{ name: "Ember", path: "C:\\G\\Ember" }]);
});

test("the Orchestrator and Evaluator menu lists every model; Opus 5.6 is selectable", () => {
  const cat = c.fromBridge(null);
  const groups = c.seatGroups(cat, "opus", "opus");
  const options = groups.flatMap((g) => g.options);
  for (const m of c.allModels(cat)) assert.ok(options.some((o) => o.label === m.label), `seat menu has ${m.provider}/${m.id}`);
  const opus = options.find((o) => o.label === "Opus 5.6")!;
  assert.equal(opus.choice, "opus", "Opus 5.6 is sent as the seat choice the bridge takes");
  assert.equal(opus.value, "opus", "and is the selected option when the seat runs opus");
  assert.equal(options.find((o) => o.value === "neon")?.label, "Neon 4");
  assert.equal(groups[0].options[0].label, "Auto", "a manual choice should not be advertised as the automatic route");
  assert.deepEqual(options.slice(1, 6).map(o => o.label), ["Neon 4", "Carbon 4", "Astra 6.3", "Opus 5.6", "Sonnet 5.6"]);
});

test("the seat menu is never blank: an unknown choice still has its option", () => {
  const options = c.seatGroups(c.FALLBACK, "mystery", "sonnet").flatMap((g) => g.options);
  assert.ok(options.some((o) => o.value === "mystery"));
  for (const choice of ["auto", "neon", "carbon", "astra", "sonnet", "opus", "haiku"]) {
    assert.ok(c.seatGroups(c.FALLBACK, choice, "sonnet").flatMap((g) => g.options).some((o) => o.value === choice && o.choice === choice), choice);
  }
});

test("quotas: every provider Android shows, Claude main and sub at 5h and 7d", () => {
  const rows = c.quotaRows({
    accounts: {
      AnthropicX: { short: 43, week: 10, limited: false, resets_at: "2026-12-20T14:50:00-03:00" },
      AnthropicY: { short: 67.4, week: 70 },
      OpenAI: { short: 0, week: 0 },
      Google: { week: 88.0, short: 0.0 },
      DeepSeek: { stale: true },
    },
  });
  assert.deepEqual(rows.map((r) => r.name), ["Claude Main", "Claude Sub", "Codex", "Gemini / AGY", "DeepSeek"]);
  assert.deepEqual(rows.map((r) => [r.short, r.week]), [[43, 10], [67, 70], [0, 0], [0, 88], [null, null]]);
  assert.equal(rows[4].stale, true);
  assert.equal(c.quotaRows(null).length, 5, "rows even before the first reading");
});

test("chat choices retain versioned labels even with unversioned bridge names", () => {
  const cat = c.fromBridge({ providers: [{ id: "claude", models: [{ id: "opus", label: "Claude Opus" }] }] });
  const options = c.seatGroups(cat, "auto", "sonnet").flatMap(g => g.options);
  for (const [choice, label] of Object.entries({
    neon: "Neon 4", carbon: "Carbon 4", astra: "Astra 6.3", opus: "Opus 5.6", sonnet: "Sonnet 5.6",
  })) {
    assert.equal(options.find(o => o.choice === choice)?.label, label);
    assert.equal(c.seatModelLabel(cat, choice), label);
  }
  assert.equal(options[0].label, "Auto · Sonnet 5.6");
  assert.deepEqual(c.seatEfforts("carbon"), ["low", "medium", "high"]);
  assert.deepEqual(c.seatEfforts("neon"), ["low", "medium", "high", "xhigh"]);
});
