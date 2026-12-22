// Talking to a chat: starting one on a provider and an account, what the controls offer, questions, tasks,
// stopping, renaming, moving, archiving. Real core, fake CLIs, headless Edge (driver.ts).
import assert from "node:assert/strict";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();
const says = (app: App, text: string) => app.until(`document.querySelector(".chat")?.textContent.includes(${JSON.stringify(text)})`, text);
const arg = (l: { args: string[] }, flag: string) => l.args[l.args.indexOf(flag) + 1];

flow("a new thread runs on what was chosen, named by its first words, and the choice is kept", async (app) => {
  await app.click(".side .new");
  await app.click('.new-thread [data-model="haiku"]');
  await app.click('.new-thread [data-effort="low"]');
  await app.click('.new-thread [data-account="sub"]');
  await app.say("Light the lamps");
  const l = await app.launch(1);
  assert.equal(path.basename(l.configDir), "cfg-sub");
  assert.deepEqual([arg(l, "--model"), arg(l, "--effort")], ["haiku", "low"]);
  await says(app, "Echo: Light the lamps");
  assert.equal(await app.shown(), "Light the lamps");
  assert.match(await app.text(".status"), /Haiku 5.5.*Low.*Sub/);
  await app.click(".side .new");
  assert.equal(await app.js(`document.querySelector('.new-thread [data-account="sub"]').ariaChecked`), "true");
});

flow("the controls follow the provider: Main or Sub only for Claude", async (app) => {
  await app.click(".side .new");
  assert.equal(await app.count('.new-thread [data-account="main"]'), 1);
  await app.click('.new-thread [data-provider="codex"]');
  await app.until(`!document.querySelector('.new-thread [data-account]')`, "Codex has no Claude account");
  assert.equal(await app.count('.new-thread [data-access="write"]'), 1, "but it can be kept to the folder");
  await app.say("Paint the signs");
  await says(app, "Paint the signs");
  const t = await app.untilCore(() => app.thread("Paint the signs"), (x) => x.status === "idle", "Codex answered");
  assert.equal(t.provider, "codex");
  assert.equal(await app.count('.status [data-control="account"]'), 0);
});

flow("the model and effort change from the status line: at once in the running session, and kept when it resumes", async (app) => {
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
  await app.until(`document.querySelector(".activity")?.textContent.includes("Write the tests")`, "the task list");
  assert.match(await app.text(".activity"), /Run the tests.*1\/3/);
  assert.match(await app.text(`.side .row[data-id="${t.id}"]`), /1\/3/);
  await app.click(".dock .stop");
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

flow("rename from the title, by the menu; Esc keeps the name", async (app) => {
  await app.newThread({ text: "Lamps" });
  await app.doubleClick(".head .title");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the field");
  await app.press("Ctrl+A");
  await app.type("Warmer lamps");
  await app.press("Enter");
  await app.untilCore(() => app.threads(), (l) => l[0].title === "Warmer lamps", "renamed");
  await app.menu("Rename");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the field again");
  await app.type("Something else");
  await app.press("Escape");
  await app.until(`document.querySelector(".head .title")?.textContent === "Warmer lamps"`, "Esc keeps it");
});

flow("moving to the other account takes the conversation along", async (app) => {
  const t = await app.newThread({ account: "main", text: "Remember the lamps" });
  await app.when(t.title, "idle");
  await app.menu("Move to Sub");
  await app.untilCore(() => app.thread(t.title), (x) => x.account === "sub", "on Sub");
  await app.until(`document.querySelector('.status [data-control="account"]').textContent.includes("Sub")`, "the line says Sub");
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
