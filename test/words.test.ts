// What typing in the message box does by itself (ui/words.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { nextItem } from "../ui/words.ts";

test("a new line in a list goes on with it, and Enter on an empty item ends it", () => {
  assert.equal(nextItem("1. First"), "2. ");
  assert.equal(nextItem("  9) ninth"), "  10) ");
  assert.equal(nextItem("- milk"), "- ");
  assert.equal(nextItem("- [x] done"), "- [ ] ");
  assert.equal(nextItem("2. "), "");
  assert.equal(nextItem("just words"), null);
  assert.equal(nextItem("-5 degrees"), null);
});
