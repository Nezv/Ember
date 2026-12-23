// A division report as the window shows it (core/src/divisions.rs reads the files). Pure: test/divisions.test.ts.

export interface Section {
  /** `S01`. */
  tag: string;
  name: string;
  /** `2026-12-23`, or "". */
  date: string;
  /** The number of the thread that wrote it. */
  by: number | null;
  about: string;
  unread: boolean;
  /** Only when the whole division was asked for. */
  text?: string;
}

export interface Division {
  /** `D01`. */
  tag: string;
  name: string;
  /** Where its pictures are named from. */
  folder: string;
  sections: Section[];
}

export const unread = (d: Division) => d.sections.filter((s) => s.unread).length;

/** The section that changed last. */
export const newest = (d: Division): Section | undefined => d.sections.reduce<Section | undefined>((a, s) => (!a || s.date > a.date ? s : a), undefined);

export interface Fold {
  name: string;
  text: string;
  /** How many points it lists. */
  points: number;
}

/** A section cut at its `###` headings: what is read at once, and what opens on a press. */
export function folds(text: string): { body: string; folds: Fold[] } {
  const parts: { name: string; lines: string[] }[] = [{ name: "", lines: [] }];
  let fence = false;
  for (const line of text.split(/\r?\n/)) {
    if (/^\s*```/.test(line)) fence = !fence;
    const head = !fence && /^### +(.+)$/.exec(line);
    if (head) parts.push({ name: head[1].trim(), lines: [] });
    else parts[parts.length - 1].lines.push(line);
  }
  const [body, ...rest] = parts.map((p) => ({ name: p.name, text: p.lines.join("\n").trim(), points: p.lines.filter((l) => /^([-*]|\d+\.) /.test(l)).length }));
  return { body: body.text, folds: rest.filter((f) => f.text) };
}

/** "today", "yesterday", "19 Dec". */
export function day(date: string, now: number): string {
  if (!date) return "";
  const [y, m, d] = date.split("-").map(Number);
  const then = new Date(y, m - 1, d);
  const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - then.getTime()) / 86_400_000);
  if (days === 0) return "today";
  if (days === 1) return "yesterday";
  return then.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: days > 300 ? "numeric" : undefined });
}
