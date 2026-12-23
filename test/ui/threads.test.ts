// Talking to a chat: starting one on a provider and an account, what the controls offer, questions, tasks,
// stopping, renaming, moving, archiving. Real core, fake CLIs, headless Edge (driver.ts).
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();
const says = (app: App, text: string) => app.until(`document.querySelector(".chat")?.textContent.includes(${JSON.stringify(text)})`, text);
const arg = (l: { args: string[] }, flag: string) => l.args[l.args.indexOf(flag) + 1];

flow("a new thread runs on what was chosen, named by its first words, and the choice is kept", async (app) => {
  await app.click(".side .new");
  await app.choose("model", "sonnet");
  await app.choose("effort", "low");
  await app.choose("account", "sub");
  await app.say("Light the lamps");
  const l = await app.launch(1);
  assert.equal(path.basename(l.configDir), "cfg-sub");
  assert.deepEqual([arg(l, "--model"), arg(l, "--effort")], ["claude-sonnet-5-6", "low"]);
  await says(app, "Echo: Light the lamps");
  assert.equal(await app.shown(), "Light the lamps");
  assert.match(await app.text(".controls"), /Sonnet 5.6.*Low.*Sub/);
  await app.click(".side .new");
  assert.match(await app.text(".new-thread .controls"), /Sonnet 5.6.*Low.*Sub/);
});

flow("five models, no provider to pick; Main or Sub only for Claude", async (app) => {
  await app.click(".side .new");
  assert.equal(await app.count('.new-thread [data-control="account"]'), 1);
  await app.click('[data-control="model"]');
  assert.deepEqual(await app.texts(".menu [data-model]"), ["Opus 5.6", "Sonnet 5.6", "Astra 6.3", "Neon", "Carbon"]);
  await app.click('.menu [data-model="gpt-6.3-astra"]');
  await app.until(`!document.querySelector('.new-thread [data-control="account"]')`, "Codex has no Claude account");
  await app.click('[data-control="access"]');
  assert.equal(await app.count('.menu [data-access="write"]'), 1, "but it can be kept to the folder");
  await app.press("Escape");
  await app.say("Paint the signs");
  await says(app, "Paint the signs");
  const t = await app.untilCore(() => app.thread("Paint the signs"), (x) => x.status === "idle", "Codex answered");
  assert.equal(t.provider, "codex");
  assert.equal(await app.count('.composer [data-control="account"]'), 0);
});

flow("the model and effort change in the message box: at once in the running session, and kept when it resumes", async (app) => {
  const t = await app.newThread({ text: "Hello" });
  await app.when(t.title, "idle");
  await app.choose("model", "opus");
  await app.untilCore(() => app.thread(t.title), (x) => x.model === "opus", "Opus");
  await app.choose("effort", "max");
  await app.untilCore(() => app.thread(t.title), (x) => x.effort === "max", "Max");
  await app.say("Again");
  await says(app, "Echo: Again");
  assert.equal((await app.launches()).length, 1, "the same session goes on");
  await app.menu("End session");
  await app.when(t.title, "exited");
  await app.say("Once more");
  await says(app, "Echo: Once more");
  const l = (await app.launches()).at(-1)!;
  assert.match(`${arg(l, "--model")} ${arg(l, "--effort")}`, /opus.* max$/);
});

flow("while it works: its tasks and its step are shown, and Stop stops it", async (app) => {
  const t = await app.newThread({ text: "make a plan" });
  await app.until(`document.querySelector(".activity")?.textContent.includes("Run the tests")`, "the task list and the step after it");
  assert.match(await app.text(".activity"), /Run the tests.*1\/3/);
  assert.match(await app.text(`.side .row[data-id="${t.id}"]`), /1\/3/);
  await app.click(".composer textarea");
  await app.type("one more thing");
  await app.until(`document.querySelector(".composer .send:not(.stop)")`, "with something written the arrow sends it");
  await app.press("Ctrl+A");
  await app.press("Backspace");
  await app.click(".composer .stop");
  await app.untilCore(() => app.thread(t.title), (x) => !x.busy && x.status !== "running", "stopped");
});

flow("a question is answered in the chat, and the agent goes on", async (app) => {
  const t = await app.newThread({ text: "ask me the colour" });
  await app.when(t.title, "attention");
  await app.until(`document.querySelector(".ask.waits")`, "the question");
  await app.click(".ask .option", "Blue");
  await says(app, "You chose Blue.");
  await app.when(t.title, "idle");
});

flow("a message is what it says: What was sent shows it, and nothing hides in it", async (app) => {
  await app.newThread({ text: "Hi" });
  await says(app, "Echo: Hi");
  assert.equal(await app.text(".chat .claude, .chat .column > :last-child").then((s) => /tandem|system-reminder/i.test(s)), false);
  await app.menu("What was sent");
  await app.until(`document.querySelector('[aria-label="What was sent"]')`, "the sheet");
});

flow("a compaction shows as Resume and nothing of its summary; the chosen context size reaches Claude Code", async (app) => {
  await app.click(".side .new");
  await app.choose("context", "480000");
  await app.untilCore(() => app.settings(), (s) => s.contextWindow === 480000, "the size saved");
  await app.newThread({ text: "Please fill the context" });
  await says(app, "Echo: Please fill the context");
  await says(app, "Resume");
  assert.doesNotMatch(await app.text(".chat"), /being continued|summary below|compacted/i);
  const l = await app.launch(1);
  assert.equal(JSON.parse(fs.readFileSync(arg(l, "--settings"), "utf8")).autoCompactWindow, 480000);
  assert.equal(JSON.parse(fs.readFileSync(arg(l, "--mcp-config"), "utf8")).mcpServers.tandem.alwaysLoad, true, "its tools are at hand, not looked up first");
});

flow("the context: a bar for each part, a size that is the limit at once, and Reset, asked once", async (app) => {
  await app.newThread({ text: "Remember the lamp" });
  await says(app, "Echo: Remember the lamp");
  await app.until(`!document.querySelector('.composer .stop')`, "its turn over");
  await app.click('.composer [data-control="context"]');
  await app.until(`document.querySelectorAll(".menu [data-part]").length === 6`, "its parts");
  assert.deepEqual(await app.texts(".menu [data-part] > span:nth-child(2)"), ["Messages", "Instructions", "Tools from servers", "Claude Code's tools", "Skills", "Memory"]);
  assert.doesNotMatch(await app.text(".menu"), /Compact/);
  for (const [id, words] of [["1000000", "of 1M"], ["480000", "of 480k"]]) {
    await app.click(`.menu [data-context="${id}"]`);
    await app.until(`document.querySelector(".menu .pair")?.textContent.includes(${JSON.stringify(words)})`, `the limit ${words}`);
  }
  await app.until(`document.querySelector(".menu .reset:not(:disabled)")`, "Reset");
  await app.click(".menu .reset");
  await app.click(".menu .reset", "Keep");
  await app.click(".menu .reset");
  const before = (await app.threads())[0].sessionId;
  await app.click(".menu .reset.solid");
  await says(app, "Context reset");
  await says(app, "Echo: Remember the lamp");
  assert.notEqual((await app.threads())[0].sessionId, before);
  await app.say("And now");
  await says(app, "Echo: And now");
});

flow("rename from the title, by the menu; Esc keeps the name", async (app) => {
  await app.newThread({ text: "Lamps" });
  await app.doubleClick(".head .title");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the field");
  await app.press("Ctrl+A");
  await app.type("Warmer lamps");
  await app.press("Enter");
  await app.untilCore(() => app.threads(), (l) => l[0].title === "Warmer lamps", "renamed");
  // The menu's button stands after the name: it moves with it.
  await app.until(`document.querySelector(".head .title")?.textContent === "Warmer lamps"`, "the new name");
  await app.menu("Rename");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the field again");
  await app.type("Something else");
  await app.press("Escape");
  await app.until(`document.querySelector(".head .title")?.textContent === "Warmer lamps"`, "Esc keeps it");
});

flow("a name being typed stays, and keeps the focus, while something else about the thread changes", async (app) => {
  const t = await app.newThread({ text: "Lamps" });
  await app.when(t.title, "idle");
  const phone = await app.phone();
  try {
    await phone.click(".threads .row", "Lamps");
    await app.menu("Rename");
    await app.until(`document.activeElement?.matches(".head input.field")`, "the field");
    await app.press("Ctrl+A");
    await app.type("Another name");
    await phone.choose("effort", "low");
    await app.until(`document.querySelector('.composer [data-control="effort"]').textContent.includes("Low")`, "the change is here too");
    assert.deepEqual(await app.js(`[document.activeElement.className.split(" ")[0], document.activeElement.value]`), ["field", "Another name"]);
    await app.press("Enter");
    await app.untilCore(() => app.threads(), (l) => l[0].title === "Another name", "renamed");
  } finally {
    await phone.close();
  }
});

flow("moving to the other account takes the conversation along", async (app) => {
  const t = await app.newThread({ account: "main", text: "Remember the lamps" });
  await app.when(t.title, "idle");
  await app.menu("Move to Sub");
  await app.untilCore(() => app.thread(t.title), (x) => x.account === "sub", "on Sub");
  await app.until(`document.querySelector('.composer [data-control="account"]').textContent.includes("Sub")`, "the box says Sub");
  await says(app, "Echo: Remember the lamps");
  await app.say("Still there?");
  await says(app, "Echo: Still there?");
  const l = (await app.launches()).at(-1)!;
  assert.equal(path.basename(l.configDir), "cfg-sub");
  assert.equal(l.resume, true);
});

flow("archiving a working thread asks first; an archived one comes back", async (app) => {
  const t = await app.newThread({ text: "keep working on it" });
  await app.when(t.title, "running");
  await app.answer({ message: "No" });
  await app.menu("Archive");
  await app.untilCore(() => app.asked(), (a) => a.length === 1, "the question");
  assert.equal((await app.thread(t.title)).archived, false);
  await app.answer({ message: "Yes" });
  await app.menu("Archive");
  await app.untilCore(() => app.thread(t.title), (x) => x.archived, "archived");
  await app.click(".side .history");
  await app.rightClick(`.side .row[data-id="${t.id}"]`);
  await app.click(".menu button", "Take out of the archive");
  await app.untilCore(() => app.thread(t.title), (x) => !x.archived, "back");
});
