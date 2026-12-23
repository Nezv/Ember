// The division reports as the window shows them (ui/divisions.ts), and a chat's name without its ids.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as d from "../ui/divisions.ts";
import { idsOf, nameOf } from "../ui/projects.ts";

test("a section is read at once, its ### parts open on a press", () => {
  const f = d.folds("Lead.\n\n![p](x.jpg)\n\n### Details\n\n| a |\n\n```\n### code\n```\n\n### Open\n\n- one\n- two\n\n### Empty\n");
  assert.equal(f.body, "Lead.\n\n![p](x.jpg)");
  assert.deepEqual(f.folds.map((x) => [x.name, x.points]), [["Details", 0], ["Open", 2]]);
  assert.match(f.folds[0].text, /### code/);
  assert.deepEqual(d.folds("Just words"), { body: "Just words", folds: [] });
});

test("how many are unread, which changed last, and when", () => {
  const s = (tag: string, date: string, unread: boolean) => ({ tag, name: tag, date, by: null, about: "", unread });
  const x: d.Division = { tag: "D01", name: "Z", folder: "", sections: [s("S01", "2026-12-19", true), s("S02", "2026-12-21", false), s("S03", "", true)] };
  assert.equal(d.unread(x), 2);
  assert.equal(d.newest(x)?.tag, "S02");
  const now = new Date(2026, 11, 23, 15).getTime();
  assert.deepEqual(["2026-12-23", "2026-12-22", "2026-12-19", ""].map((t) => d.day(t, now)), ["today", "yesterday", "19 Dec", ""]);
});

test("a chat is called by its words: the plan's ids stay behind", () => {
  for (const [title, name] of [["P370 City buildings", "City buildings"], ["P364 P366 Smart camera", "Smart camera"], ["S012-S014 Street", "Street"], ["P202a: Vans", "Vans"], ["F002 · Lamps", "Lamps"], ["Lamps", "Lamps"], ["P370", "P370"], ["AK47 sounds", "AK47 sounds"], ["RS485 bus", "RS485 bus"]])
    assert.equal(nameOf({ title }), name, title);
  assert.equal(idsOf("P364 P366 Smart camera"), "P364 P366 ");
  assert.equal(idsOf("Lamps"), "");
});
