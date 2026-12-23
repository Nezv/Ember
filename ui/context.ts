// What fills a Claude chat's context, from Claude Code's own count, in the words the window uses.
// Pure: test/context.test.ts.

export interface Part {
  name: string;
  tokens: number;
}

const NAMES: [RegExp, string][] = [
  [/^messages?$/i, "Messages"],
  [/^mcp tools/i, "Tools from servers"],
  [/^system tools/i, "Claude Code's tools"],
  [/^(system prompt|mcp server instructions)/i, "Instructions"],
  [/^skills/i, "Skills"],
  [/^memory/i, "Memory"],
  [/^custom agents/i, "Subagents"],
];

/** The parts from the largest; what is free, held back or only loaded when needed is not in it. */
export function parts(categories: Part[] | undefined): Part[] {
  const out = new Map<string, number>();
  for (const c of categories ?? []) {
    if (c.tokens <= 0 || /free|buffer|deferred/i.test(c.name)) continue;
    const name = NAMES.find(([is]) => is.test(c.name))?.[1] ?? c.name;
    out.set(name, (out.get(name) ?? 0) + c.tokens);
  }
  return [...out].map(([name, tokens]) => ({ name, tokens })).sort((a, b) => b.tokens - a.tokens);
}

/** The ink a part is drawn in: the largest the darkest (percent of ink over the page). */
export const shade = (i: number): number => Math.max(18, 100 - i * 17);
