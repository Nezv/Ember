// What typing in the message box does by itself. Pure: tested by test/words.test.ts.

/** What a new line after `line` starts with, when that line is an item of a list: the next number,
 * the same bullet, an open box. "" ends the list: Enter on an item with nothing in it. */
export function nextItem(line: string): string | null {
  const m = /^(\s*)(?:(\d+)([.)])|([-*•])( \[[ xX]\])?)( +)(.*)$/.exec(line);
  if (!m) return null;
  if (!m[7].trim()) return "";
  return m[1] + (m[2] ? `${Number(m[2]) + 1}${m[3]}` : `${m[4]}${m[5] ? " [ ]" : ""}`) + " ";
}
