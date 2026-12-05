// What a person does with threads in the window: open the app, start a thread on an account with
// its item and name, talk to it, rename it, move it to the other account, end and close it.
// Real core, fake claude, headless Edge (driver.ts).
import assert from "node:assert/strict";
import path from "node:path";
import { workflows } from "./driver.ts";

const flow = workflows();

const dialog = `document.querySelector('[role=dialog][aria-label="New thread"]')`;

flow("opening: the project's name at the bottom left, an empty list, the map tab", async (app) => {
  assert.equal(await app.text(".side .bottom .project"), "Alpha");
  assert.deepEqual(await app.rows(), []);
  assert.match(await app.text(".side .list"), /No threads here yet/);
  assert.equal(await app.count(".tab.map"), 1);
  assert.equal(await app.count(".toast"), 0);
});

flow("a new thread on Main runs on Main's account", async (app) => {
  const t = await app.newThread({ account: "main", item: "S002", name: "Lamps at dusk" });
  assert.equal(t.title, "S002 Lamps at dusk");
  assert.equal(t.account, "main");
  const l = await app.launch(1);
  assert.equal(path.basename(l.configDir), "cfg-main", "claude started with Main's account folder");
  assert.equal(await app.shown(), "S002 Lamps at dusk", "the new thread opens");
  assert.equal(await app.text(".head .acc"), "Main");
  assert.deepEqual(await app.rows(), ["S002 Lamps at dusk"]);
});

flow("a new thread on Sub runs on Sub's account, and the dialog remembers Sub", async (app) => {
  const t = await app.newThread({ account: "sub", item: "S003", name: "Shop signs" });
  assert.equal(t.account, "sub");
  assert.equal(path.basename((await app.launch(1)).configDir), "cfg-sub");
  assert.equal(await app.text(".head .acc"), "Sub");
  await app.click(".side .nav .new");
  await app.until(dialog);
  assert.equal(await app.text('.accounts [aria-checked="true"]'), "Sub", "the next new thread starts on the account chosen last");
  await app.kind("item");
  await app.click(".items [role=option]", "Shop signs");
  assert.match(await app.text(".card .note"), /Starts on Sub/);
  await app.click(".accounts [data-account=main]");
  assert.match(await app.text(".card .note"), /Starts on Main/);
  await app.press("Escape");
  await app.until(`!${dialog}`, "Esc closes the dialog");
  assert.equal((await app.threads()).length, 1, "Esc starts nothing");
});

flow("the name and the item are given before the thread starts", async (app) => {
  await app.click(".side .nav .new");
  await app.until(dialog);
  assert.equal((await app.threads()).length, 0, "nothing runs while the dialog is open");
  // Nothing is chosen for the person: the kind first, then the id.
  const startOff = `document.querySelector(".btn.primary.start").disabled`;
  assert.equal(await app.count('.kinds [aria-selected="true"]'), 0, "no kind picked");
  assert.equal(await app.count(".card [role=option]"), 0, "no item or fix picked");
  assert.equal(await app.count(".card .title .id"), 0, "no prefix on the name");
  assert.match(await app.text(".card .note"), /Pick the kind first/);
  assert.equal(await app.js(startOff), true);
  await app.press("Enter");
  await app.kind("item");
  assert.deepEqual(await app.texts(".items [role=option] .id"), ["S002", "S003", "S004", "S001"], "the Now item and the open ones first");
  assert.equal(await app.count(".items [aria-selected=true]"), 0, "no item picked yet, the done one neither");
  assert.match(await app.text(".card .note"), /Pick the item/);
  assert.equal(await app.js(startOff), true);
  await app.click(".items [role=option]", "Street lamps");
  assert.equal(await app.js(`document.querySelector(".field.name").value`), "Street lamps", "its name is offered");
  await app.fill(".field.name", "");
  assert.match(await app.text(".card .note"), /A short name is needed/);
  assert.equal(await app.js(`document.querySelector(".btn.primary.start").disabled`), true);
  await app.fill(".field.name", "One two three four five");
  assert.match(await app.text(".card .note"), /At most 4 words/);
  assert.equal(await app.js(`document.querySelector(".btn.primary.start").disabled`), true);
  // The search narrows the list; a click picks.
  await app.fill(".card > input.field", "rain");
  assert.deepEqual(await app.texts(".items [role=option] .id"), ["S004"]);
  await app.click(".items [role=option]", "Rain on windows");
  await app.fill(".field.name", "Drops on glass");
  await app.press("Enter");
  await app.until(`!${dialog}`, "Enter starts it");
  const t = await app.untilCore(() => app.threads(), (l) => l.length === 1, "one thread");
  assert.equal(t[0].title, "S004 Drops on glass");
  assert.equal(t[0].item, "S004");
});

flow("an id typed at the start of the name picks its item", async (app) => {
  await app.click(".side .nav .new");
  await app.until(dialog);
  await app.fill(".field.name", "S003 Shop signs");
  assert.equal(await app.text('.kinds [aria-selected="true"]'), "Plan item");
  assert.equal(await app.text(".items [aria-selected=true] .id"), "S003");
  assert.equal(await app.text(".card .title .id"), "S003");
  assert.equal(await app.js(`document.querySelector(".field.name").value`), "Shop signs", "the id moves out of the name");
  await app.click(".btn.primary.start");
  assert.equal((await app.untilCore(() => app.threads(), (l) => l.length === 1, "the thread"))[0].title, "S003 Shop signs");
});

flow("a fix: a listed one, or a new one written to FIXES.md", async (app) => {
  const old = await app.newThread({ item: "F001", name: "Stairs again" });
  assert.equal(old.title, "F001 Stairs again");
  const fresh = await app.newThread({ item: "F002", name: "Stair rails" });
  assert.equal(fresh.title, "F002 Stair rails");
  const fixes = app.read(path.join(app.project("Alpha"), "FIXES.md"));
  assert.match(fixes, /## \[~\] F002 · Stair rails\n> thread: #2/);
  // The next new fix is F003 now.
  await app.click(".side .nav .new");
  await app.until(dialog);
  await app.kind("fix");
  assert.deepEqual(await app.texts(".items [role=option] .id"), ["F002", "F001", "F003"], "the fixes, then a new one with the next free id");
  await app.press("Escape");
  await app.until(`!${dialog}`, "the dialog closes");
  // A fix is no step: the map leaves it out.
  await app.click(".tab.map");
  await app.until(`document.querySelector("div.map svg .area")`, "the map");
  assert.doesNotMatch(await app.text("div.map"), /F00/);
});

flow("an id typed for a fix that isn't listed becomes the new fix", async (app) => {
  await app.click(".side .nav .new");
  await app.until(dialog);
  await app.fill(".field.name", "F002 Latest fixes");
  assert.equal(await app.text(".items [aria-selected=true] .id"), "F002");
  assert.match(await app.text(".card .note"), /F002 is added to FIXES.md/);
  await app.click(".btn.primary.start");
  await app.untilCore(() => app.threads(), (l) => l.length === 1, "the thread");
  assert.equal((await app.threads())[0].title, "F002 Latest fixes");
});

flow("the fix tab: New fix gives the F prefix and the thread starts as that fix", async (app) => {
  await app.click(".side .nav .new");
  await app.until(dialog);
  await app.kind("item");
  await app.click(".items [role=option]", "Street lamps");
  await app.kind("fix");
  assert.equal(await app.count(".card .title .id"), 0, "the item picked before is dropped");
  assert.equal(await app.count(".items [aria-selected=true]"), 0, "no fix picked for the person");
  assert.match(await app.text(".card .note"), /A short name is needed|Pick a fix/);
  await app.click(".items [role=option]", "New fix");
  assert.equal(await app.text(".card .title .id"), "F002");
  assert.equal(await app.js(`document.querySelector(".field.name").value`), "", "the item's name doesn't stay");
  await app.fill(".field.name", "Lamp flicker");
  assert.match(await app.text(".card .note"), /F002 is added to FIXES.md/);
  await app.click(".btn.primary.start");
  const [t] = await app.untilCore(() => app.threads(), (l) => l.length === 1, "the thread");
  assert.equal(t.title, "F002 Lamp flicker");
  assert.equal(t.item, "F002");
  const args = (await app.launch(1)).args;
  assert.equal(args[args.indexOf("-n") + 1].endsWith("F002 Lamp flicker"), true, `claude is named after the fix: ${args.join(" ")}`);
  await app.untilCore(async () => app.read(path.join(app.project("Alpha"), "FIXES.md")), (s) => /## \[~\] F002 · Lamp flicker\n> thread: #1/.test(s), "F002 in FIXES.md");
});

flow("an id typed for the next fix, small letters too, starts that fix and not an item", async (app) => {
  await app.click(".side .nav .new");
  await app.until(dialog);
  await app.kind("item");
  await app.click(".items [role=option]", "Street lamps");
  await app.fill(".field.name", "f003 Lamp flicker");
  assert.equal(await app.text('.kinds [aria-selected="true"]'), "Fix");
  assert.equal(await app.text(".card .title .id"), "F003");
  await app.press("Enter");
  const [t] = await app.untilCore(() => app.threads(), (l) => l.length === 1, "the thread");
  assert.equal(t.title, "F003 Lamp flicker");
  assert.equal(t.item, "F003");
  await app.untilCore(async () => app.read(path.join(app.project("Alpha"), "FIXES.md")), (s) => /## \[~\] F003 · Lamp flicker\n> thread: #1/.test(s), "F003 in FIXES.md");
});

flow("a folder with no plan: a thread with no item, named before it starts", async (app) => {
  await app.answer({ open: app.project("Loose") });
  await app.click(".side .bottom .project");
  await app.click(".menu button", "Open another folder");
  await app.until(`document.querySelector(".side .bottom .project").textContent.includes("Loose")`, "Loose becomes the project");
  // The page is the folder's own, with the way to start: no plan is not a problem (F004).
  await app.until(`document.querySelector(".map .plain h2")?.textContent === "Loose"`, "the plain folder's page");
  const page = await app.js<string>(`document.querySelector(".map .plain").textContent`);
  assert.doesNotMatch(page, /PROGRESS|can't be drawn/);
  await app.click(".map .plain button", "New thread");
  await app.until(dialog);
  assert.equal(await app.count(".card [role=option]"), 0, "no plan, no fixes: nothing to pick");
  assert.equal(await app.count(".card > input.field"), 0, "and nothing to search");
  assert.equal(await app.js(`document.activeElement?.matches(".field.name")`), true, "the name has the focus");
  const t = await (async () => {
    await app.press("Escape");
    return app.newThread({ name: "Scratch work" });
  })();
  assert.equal(t.title, "Scratch work");
  assert.equal(t.item, null);
  assert.equal(path.resolve(t.cwd), app.project("Loose"));
  assert.ok((await app.settings()).projects.some((p: any) => p.name === "Loose"), "the folder joins the projects");
});

flow("talking to a thread: the message, the reply, ready again", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await app.click(".composer textarea");
  await app.type("Make the lamps warmer");
  await app.press("Enter");
  await app.until(`[...document.querySelectorAll(".chat .user .bubble")].some((b) => b.textContent.includes("Make the lamps warmer"))`, "my message");
  await app.until(`[...document.querySelectorAll(".chat .claude")].some((b) => b.textContent.includes("Echo: Make the lamps warmer"))`, "the reply");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "idle", "ready again");
  await app.until(`document.querySelector('.side .row[data-id="${t.id}"] .word').textContent === "ready"`, "the list says ready");
  assert.equal(await app.js(`document.querySelector(".composer textarea").value`), "", "the box is empty again");
});

flow("stopping a turn while it works", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await app.click(".composer textarea");
  await app.type("keep working on the lamps");
  await app.press("Enter");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "running", "working");
  await app.until(`document.querySelector(".round.stop")`, "the stop button");
  await app.click(".round.stop");
  await app.untilCore(() => app.thread(t.title), (x) => x.status !== "running", "stopped");
});

flow("rename: keeps the item in front, refiles under another, lists a new fix", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Latest fixes" });
  const rename = async (text: string, key = "Enter") => {
    await app.click('.head .tool[title="Rename"]');
    await app.until(`document.activeElement?.matches(".head input.field")`, "the name field");
    await app.press("Ctrl+A");
    await app.type(text);
    await app.press(key);
    await app.until(`!document.querySelector(".head input.field")`, "the field closes");
  };
  await rename("Warmer lamps");
  await app.untilCore(() => app.thread(/Warmer/), () => true, "renamed");
  assert.equal((await app.thread(/Warmer/)).title, "S002 Warmer lamps");
  await rename("S003 Shop signs");
  assert.equal((await app.untilCore(() => app.threads(), (l) => l[0].title === "S003 Shop signs", "refiled"))[0].item, "S003");
  await rename("F003 Latest fixes");
  const now = await app.untilCore(() => app.threads(), (l) => l[0].item === "F003", "a fix now");
  assert.equal(now[0].title, "F003 Latest fixes", "no old id left in front");
  assert.match(app.read(path.join(app.project("Alpha"), "FIXES.md")), new RegExp(`F003 · Latest fixes\\n> thread: #${t.number}`));
  await app.until(`document.querySelector(".head .crumbs .name").textContent === "F003 Latest fixes"`, "the header shows it");
  // Esc keeps the name.
  await rename("Something else", "Escape");
  await new Promise((r) => setTimeout(r, 300));
  assert.equal((await app.threads())[0].title, "F003 Latest fixes", "Esc changes nothing");
  // A double click on the name renames too.
  await app.doubleClick(".head .crumbs .name");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the name field");
  await app.press("Ctrl+A");
  await app.type("Stair rails");
  await app.press("Enter");
  await app.untilCore(() => app.threads(), (l) => l[0].title === "F003 Stair rails", "renamed by double click");
});

flow(
  "rename to an item the plan doesn't have: an error, the name stays",
  async (app) => {
    await app.newThread({ item: "S002", name: "Lamps" });
    await app.click('.head .tool[title="Rename"]');
    await app.until(`document.activeElement?.matches(".head input.field")`);
    await app.press("Ctrl+A");
    await app.type("S099 Nowhere");
    await app.press("Enter");
    await app.until(`document.querySelector(".toast")`, "an error");
    assert.match(await app.text(".toast"), /S099/);
    assert.equal((await app.threads())[0].title, "S002 Lamps");
  },
  { toasts: true },
);

flow("moving a thread to the other account: its conversation goes with it", async (app) => {
  const t = await app.newThread({ account: "main", item: "S002", name: "Lamps" });
  await app.click(".composer textarea");
  await app.type("Remember the lamps");
  await app.press("Enter");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "idle", "the reply");
  await app.menu("Move to Sub");
  await app.untilCore(() => app.thread(t.title), (x) => x.account === "sub", "on Sub");
  await app.until(`document.querySelector(".head .acc").textContent === "Sub"`, "the header says Sub");
  await app.until(`document.querySelector('.side .row[data-id="${t.id}"] .acc').textContent === "Sub"`, "the list says Sub");
  const moved = await app.untilCore(() => app.launches(), (x) => x.length === 2, "the launch on Sub");
  const l = moved[1];
  assert.equal(path.basename(l.configDir), "cfg-sub");
  assert.equal(l.resume, true, "it resumes the same conversation");
  assert.equal(l.session, moved[0].session);
  await app.until(`[...document.querySelectorAll(".chat .user .bubble")].some((b) => b.textContent.includes("Remember the lamps"))`, "the earlier message is still there");
  // And back.
  await app.menu("Move to Main");
  await app.untilCore(() => app.thread(t.title), (x) => x.account === "main", "on Main again");
  assert.equal(path.basename((await app.untilCore(() => app.launches(), (x) => x.length === 3, "the launch on Main"))[2].configDir), "cfg-main");
});

flow("ending a session, resuming it, closing the thread", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await app.click(".composer textarea");
  await app.type("Light the lamps");
  await app.press("Enter");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "idle", "the reply");
  await app.menu("End session");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "exited", "ended");
  await app.until(`document.querySelector(".composer .ended")`, "the page offers Resume");
  await app.click(".composer .ended .btn.primary", "Resume");
  await app.untilCore(() => app.thread(t.title), (x) => x.status !== "exited", "running again");
  const again = await app.untilCore(() => app.launches(), (l) => l.length === 2, "a second launch");
  assert.equal(again[1].resume, true, "it resumes its conversation");
  await app.until(`[...document.querySelectorAll(".chat .claude")].some((b) => b.textContent.includes("Echo: Light the lamps"))`, "the conversation is still there");
  await app.answer({ message: "Yes" });
  await app.menu("Close");
  await app.untilCore(() => app.threads(), (l) => l.length === 0, "closed");
  await app.until(`!document.querySelector(".side .list .row")`, "gone from the list");
  assert.match((await app.asked()).at(-1).message, /End Thread #1/);
});
