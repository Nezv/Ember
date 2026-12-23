import { test } from "node:test";
import assert from "node:assert/strict";
import { parts, shade } from "../ui/context.ts";

test("what fills the context: largest first, in plain words, without what is free or only at hand", () => {
  const got = parts([
    { name: "System prompt", tokens: 11 },
    { name: "MCP server instructions", tokens: 5 },
    { name: "MCP tools", tokens: 23 },
    { name: "System tools (deferred)", tokens: 90 },
    { name: "System tools", tokens: 22 },
    { name: "Messages", tokens: 84 },
    { name: "Something new", tokens: 1 },
    { name: "Autocompact buffer", tokens: 33 },
    { name: "Free space", tokens: 600 },
  ]);
  assert.deepEqual(got.map((p) => [p.name, p.tokens]), [["Messages", 84], ["Tools from servers", 23], ["Claude Code's tools", 22], ["Instructions", 16], ["Something new", 1]]);
  assert.deepEqual(parts(undefined), []);
  assert.ok(shade(0) === 100 && shade(9) === 18);
});
