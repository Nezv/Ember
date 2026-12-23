// The controls fit the provider (ui/catalog.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import * as c from "../ui/catalog.ts";

const all = ["low", "medium", "high", "xhigh", "max"];
const cat: c.Catalog = {
  providers: [
    { id: "claude", label: "Claude", found: true, accounts: [{ id: "main", label: "Main" }, { id: "sub", label: "Sub" }], access: ["full", "read"], models: [{ id: "opus", label: "Opus 5.6", efforts: all }, { id: "sonnet", label: "Sonnet 5.6", efforts: all }, { id: "claude-opus-5-5", label: "Opus 5.5", efforts: all, older: true }] },
    { id: "codex", label: "Codex", found: true, accounts: [], access: ["full", "write", "read"], models: [{ id: "gpt-6.3-astra", label: "GPT-6.3-Astra", efforts: [...all, "ultra"] }] },
    { id: "gemini", label: "Gemini", found: false, accounts: [], access: ["full", "write", "read"], models: [{ id: "gemini-4-carbon", label: "Gemini Carbon", efforts: ["low", "medium", "high"] }, { id: "gemini-x", label: "X", efforts: [] }] },
  ],
};
const choices: c.Choices = {
  provider: "claude",
  choices: { claude: { model: "sonnet", effort: "max", account: "sub", access: null }, codex: { model: "gpt-6.3-astra", effort: "ultra", account: null, access: "read" }, gemini: { model: null, effort: null, account: null, access: null } },
};

test("only Claude has an account to choose; each provider its own reach and efforts", () => {
  const claude = c.setupFor(cat, choices, "claude");
  assert.deepEqual(claude, { provider: "claude", model: "sonnet", effort: "max", account: "sub", access: "full" });
  assert.deepEqual(c.controls(cat, claude), { account: true, effort: true, access: ["full", "read"] });
  const codex = c.pickModel(cat, choices, claude, "gpt-6.3-astra");
  assert.deepEqual(codex, { provider: "codex", model: "gpt-6.3-astra", effort: "ultra", account: null, access: "read" }, "Codex comes with its own last choices");
  assert.deepEqual(c.controls(cat, codex), { account: false, effort: true, access: ["full", "write", "read"] });
  assert.deepEqual(c.pickModel(cat, choices, codex, "opus"), { ...claude, model: "opus" }, "and Claude with its own again");
});

test("an effort the model does not have becomes the nearest below", () => {
  assert.equal(c.fitEffort(cat, "gemini-4-carbon", "max"), "high");
  assert.equal(c.fitEffort(cat, "opus", "ultra"), "max");
  assert.equal(c.fitEffort(cat, "gemini-x", "high"), null, "a model without efforts has none");
  assert.equal(c.controls(cat, c.pickModel(cat, choices, c.setupFor(cat, choices, "gemini"), "gemini-x")).effort, false);
  assert.equal(c.fitEffort(cat, "opus", null), "high");
});

test("the models offered: the short list, only what this PC has, and the one in use when it is another", () => {
  assert.deepEqual(c.picks(cat).map((m) => m.label), ["Opus 5.6", "Sonnet 5.6", "Astra 6.3"], "Gemini is not on this PC");
  const now = c.setupFor(cat, choices, "claude");
  assert.deepEqual(c.picks(cat, now).filter((m) => m.on).map((m) => m.id), ["sonnet"]);
  assert.deepEqual(c.picks(cat, { ...now, model: "claude-opus-5-6" }).filter((m) => m.on).map((m) => m.id), ["opus"], "its full name is the same model");
  assert.deepEqual(c.picks(cat, { ...now, model: "claude-opus-5-5" }).at(-1), { id: "claude-opus-5-5", provider: "claude", label: "Opus 5.5", on: true });
});

test("a pick its program does not list still belongs to its provider", () => {
  assert.equal(c.pickModel(cat, choices, c.setupFor(cat, choices, "claude"), "gemini-4-neon").provider, "gemini");
});

test("models are called by their names", () => {
  assert.equal(c.modelLabel(cat, "opus"), "Opus 5.6");
  assert.equal(c.modelLabel(cat, "claude-fable-5-2"), "Fable 5.2");
  assert.equal(c.modelLabel(cat, null), "Default model");
  assert.equal(c.modelLabel(cat, "something-else"), "something-else");
});
