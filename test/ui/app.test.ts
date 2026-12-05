// What a person does around the threads: switch projects, filter by account, History, the archive,
// the keys, the map, search, resize the panes, close and reopen the app, pick a model, read usage.
// Ctrl+N, Ctrl+W and Ctrl+Tab are the browser's own in Edge, so they go to the page as events.
// Real core, fake claude, headless Edge (driver.ts).
import assert from "node:assert/strict";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();

async function say(app: App, text: string, title: string) {
  await app.click(".composer textarea");
  await app.type(text);
  await app.press("Enter");
  await app.untilCore(() => app.thread(title), (x) => x.status === "idle", `${title} answers`);
}

async function endSession(app: App, title: string) {
  await app.menu("End session");
  await app.untilCore(() => app.thread(title), (x) => x.status === "exited", `${title} ends`);
}

flow("switching projects: each keeps its own threads and tabs, and the choice is kept", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.switchTo("Beta");
  assert.deepEqual(await app.rows(), [], "Alpha's thread is not in Beta");
  assert.equal(await app.count(".tab:not(.map)"), 0, "nor its tab");
  await app.click(".side .nav .new");
  await app.until(`document.querySelector('[role=dialog][aria-label="New thread"]')`);
  assert.match(await app.text(".card h2"), /New thread in Beta/);
  await app.kind("item");
  assert.deepEqual(await app.texts(".items [role=option] .id"), ["S001"], "Beta's plan");
  await app.kind("fix");
  assert.deepEqual(await app.texts(".items [role=option] .id"), ["F001"], "no fixes yet, so a new one is F001");
  await app.press("Escape");
  const fan = await app.newThread({ item: "S001", name: "Fan curves" });
  assert.equal(path.resolve(fan.cwd), app.project("Beta"));
  assert.equal(path.resolve((await app.settings()).projectDir), app.project("Beta"));
  // The switcher shows which projects have threads.
  await app.click(".side .bottom .project");
  assert.deepEqual(await app.texts(".menu .projects button .grow"), ["Alpha", "Beta"]);
  await app.press("Escape");
  await app.switchTo("Alpha");
  assert.deepEqual(await app.rows(), ["S002 Lamps"]);
  assert.deepEqual(await app.texts(".tab:not(.map) .name"), ["S002 Lamps"]);
  await app.reopen();
  await app.click(".backdrop .card .btn", "Start fresh").catch(() => {});
  assert.equal(await app.text(".side .bottom .project"), "Alpha", "the last project opens again");
});

flow("the account filter shows one account's threads", async (app) => {
  await app.newThread({ account: "main", item: "S002", name: "Lamps" });
  await app.newThread({ account: "sub", item: "S003", name: "Signs" });
  const filter = `.side .nav .tool[title^="Show the threads of"]`;
  await app.click(filter);
  await app.click(".menu button", "Sub");
  assert.deepEqual(await app.rows(), ["S003 Signs"]);
  assert.equal(await app.js(`document.querySelector(${JSON.stringify(filter)}).classList.contains("on")`), true, "the button shows a filter is on");
  await app.click(filter);
  await app.click(".menu button", "Main");
  assert.deepEqual(await app.rows(), ["S002 Lamps"]);
  await app.click(filter);
  await app.click(".menu button", "Every account");
  assert.deepEqual((await app.rows()).sort(), ["S002 Lamps", "S003 Signs"]);
});

flow("History: ended threads are hidden until it is on, and it stays on", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await endSession(app, "S002 Lamps");
  await app.until(`!document.querySelector(".side .list .row")`, "the ended thread leaves the list");
  assert.match(await app.text(".side .list .empty"), /1 ended: History shows it/);
  await app.click(".side .nav .history");
  await app.until(`document.querySelector(".side .list .row.ended")`, "History shows it");
  assert.equal(await app.text(".side .list .rule"), "Ended");
  assert.equal(await app.text(".side .list .row.ended .word"), "ended");
  assert.equal(await app.js(`document.querySelector(".side .nav .history").getAttribute("aria-pressed")`), "true");
  // A live thread is listed above the rule.
  await app.newThread({ item: "S003", name: "Signs" });
  const order = await app.js<string[]>(`[...document.querySelectorAll(".side .list > .row, .side .list > .rule")].map((e) => e.classList.contains("rule") ? "rule" : e.querySelector(".name").textContent)`);
  assert.deepEqual(order, ["S003 Signs", "rule", "S002 Lamps"]);
  await app.reopen();
  await app.click(".backdrop .card .btn", "Bring back").catch(() => {});
  await app.until(`document.querySelector(".side .list .row.ended")`, "History is still on after reopening");
  await app.click(".side .nav .history");
  await app.until(`!document.querySelector(".side .list .row.ended")`, "off again");
});

flow("archive a thread and take it out again", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await app.menu("Archive");
  await app.untilCore(() => app.thread(t.title), (x) => x.archived, "archived");
  await app.until(`!document.querySelector(".side .list .row")`, "out of the list");
  await app.click(".side .nav .history");
  await app.until(`document.querySelector(".side .list .row.ended .word")?.textContent === "archived"`, "listed as archived");
  await app.rightClick(`.side .list .row[data-id="${t.id}"]`);
  await app.click(".menu button", "Take out of the archive");
  await app.untilCore(() => app.thread(t.title), (x) => !x.archived, "out of the archive");
  await app.until(`document.querySelector(".side .list .row.ended .word")?.textContent === "ended"`, "an ended thread again");
  await app.rightClick(`.side .list .row[data-id="${t.id}"]`);
  await app.click(".menu button", "Resume");
  await app.untilCore(() => app.thread(t.title), (x) => x.status !== "exited", "running again");
  await app.until(`!document.querySelector(".side .list .row.ended")`, "back among the live threads");
});

flow("archiving a working thread asks first", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await app.click(".composer textarea");
  await app.type("keep working on it");
  await app.press("Enter");
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "running", "working");
  await app.answer({ message: "No" });
  await app.menu("Archive");
  await app.untilCore(() => app.asked(), (a) => a.length === 1, "the question");
  assert.match((await app.asked())[0].message, /is working. Archive it anyway/);
  await new Promise((r) => setTimeout(r, 300));
  assert.equal((await app.thread(t.title)).archived, false, "No keeps it");
});

flow("the ⋮ menu acts on the thread it was opened on, even when closing its tab shows another", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  const signs = await app.newThread({ item: "S003", name: "Signs" });
  assert.equal(await app.shown(), "S003 Signs");
  await app.menu("Archive");
  await app.untilCore(() => app.thread(signs.title), (x) => x.archived, "Signs archived");
  assert.equal((await app.thread("S002 Lamps")).archived, false, "Lamps, shown next, is left alone");
  await app.until(`document.querySelectorAll(".side .list .row").length === 1`, "Signs leaves the list");
  assert.deepEqual(await app.rows(), ["S002 Lamps"]);
});

flow("keys: Ctrl+N, Ctrl+Tab, Ctrl+W", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.newThread({ item: "S003", name: "Signs" });
  assert.equal(await app.shown(), "S003 Signs");
  await app.pressInPage("Ctrl+Tab");
  await app.until(`document.querySelector(".head .crumbs .name")?.textContent === "S002 Lamps"`, "Ctrl+Tab goes to the other tab");
  await app.pressInPage("Ctrl+Tab");
  await app.until(`document.querySelector(".head .crumbs .name")?.textContent === "S003 Signs"`, "and round");
  await app.pressInPage("Ctrl+W");
  await app.until(`document.querySelectorAll(".tab:not(.map)").length === 1`, "Ctrl+W closes the tab");
  assert.equal((await app.threads()).length, 2, "closing a tab leaves the thread running");
  assert.deepEqual((await app.rows()).sort(), ["S002 Lamps", "S003 Signs"]);
  await app.pressInPage("Ctrl+N");
  await app.until(`document.querySelector('[role=dialog][aria-label="New thread"]')`, "Ctrl+N opens the new thread dialog");
  await app.press("Escape");
  // A tab closes with its ×, and a click in the list opens it again.
  await app.click(".tab:not(.map) .x");
  await app.until(`document.querySelectorAll(".tab:not(.map)").length === 0`, "the tab closes");
  await app.click(".side .list .row", "S003 Signs");
  await app.until(`document.querySelector(".head .crumbs .name")?.textContent === "S003 Signs"`, "the list opens it");
  assert.deepEqual(await app.texts(".tab:not(.map) .name"), ["S003 Signs"]);
});

flow("the map: areas, an area's items and threads, a thread's report, its chat", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.newThread({ item: "F001", name: "Stairs" });
  await app.click(".tab.map");
  await app.until(`document.querySelectorAll("div.map svg g.area").length === 2`, "two areas");
  assert.match(await app.text("div.map"), /Streets/);
  assert.match(await app.text("div.map"), /Weather/);
  assert.doesNotMatch(await app.text("div.map"), /F001|Stairs/, "a fix is not on the map");
  await app.click("div.map svg g.area", "Streets");
  await app.until(`document.querySelectorAll("div.map svg g.item").length === 3`, "Streets' three items");
  await app.press("Escape");
  await app.until(`document.querySelectorAll("div.map svg g.area").length === 2`, "Esc goes back to the whole map");
  await app.click("div.map svg g.area", "Streets");
  await app.click("div.map svg g.thread", "S002");
  await app.until(`document.querySelector(".side .report")`, "the report in the left pane");
  assert.match(await app.text(".side .report .head .title"), /S002/);
  assert.equal(await app.text(".side .report .none"), "No report yet.");
  await app.click(".side .report .btn.primary", "Open the chat");
  await app.until(`document.querySelector(".head .crumbs .name")?.textContent === "S002 Lamps"`, "the chat opens, the report stays beside it");
  await app.click('.side .report .tool[title="Back to the threads"]');
  await app.until(`!document.querySelector(".side .report") && document.querySelector(".side .list .row")`, "the list comes back");
});

flow("search finds threads by name", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.newThread({ item: "S003", name: "Signs" });
  await app.click('.side .top .tool[title="Search threads"]');
  await app.until(`document.activeElement?.matches(".side .field.search")`, "the search field has the focus");
  await app.type("lamp");
  await app.until(`document.querySelectorAll(".side .list .row").length === 1`, "one match");
  assert.deepEqual(await app.rows(), ["S002 Lamps"]);
  await app.press("Ctrl+A");
  await app.type("nothing like it");
  await app.until(`document.querySelector(".side .list .empty")`, "no match");
  assert.match(await app.text(".side .list .empty"), /No thread by that name/);
  await app.press("Escape");
  await app.until(`!document.querySelector(".side .field.search")`, "Esc closes the search");
  assert.equal(await app.count(".side .list .row"), 2);
});

flow("the ribbon: show or hide the left pane on top, a divider, then only the packages and the add button", async (app) => {
  const titles = await app.js(`[...document.querySelectorAll("nav.ribbon button")].map((b) => b.title)`);
  assert.deepEqual(titles, ["Show or hide the left pane (Ctrl+B)", "Ember (Ctrl+1)", "Add a package"]);
  const tops = await app.js(`[...document.querySelectorAll("nav.ribbon button")].map((b) => b.getBoundingClientRect().top)`);
  assert.deepEqual(tops, [...tops].sort((a, b) => a - b), "in that order from the top");
});

flow("panes: the sizes, dragged wider or narrower, kept, a double click resets", async (app) => {
  assert.equal(await app.width(".side"), 290, "the threads pane");
  assert.equal(await app.width("nav.ribbon"), 35, "the modules ribbon");
  assert.equal(await app.style(".side", "fontSize"), "12.5px", "the threads pane's text");
  assert.equal(await app.width("aside.right"), 300, "the usage pane");
  await app.drag(".grip.left", 60);
  await app.until(`Math.round(document.querySelector(".side").getBoundingClientRect().width) === 350`, "the left pane 60 px wider");
  await app.drag(".grip.right", -60);
  await app.until(`Math.round(document.querySelector("aside.right").getBoundingClientRect().width) === 360`, "the right pane 60 px wider");
  await app.drag(".grip.left", -1000);
  await app.until(`Math.round(document.querySelector(".side").getBoundingClientRect().width) === 180`, "no narrower than 180 px");
  await app.drag(".grip.left", 170);
  await app.reopen();
  assert.equal(await app.width(".side"), 350, "kept after reopening");
  assert.equal(await app.width("aside.right"), 360);
  await app.doubleClick(".grip.left");
  await app.until(`Math.round(document.querySelector(".side").getBoundingClientRect().width) === 290`, "a double click resets it");
  await app.press("Ctrl+B");
  await app.until(`!document.querySelector(".side").offsetParent`, "Ctrl+B hides the left pane");
  assert.equal(await app.count(".grip.left"), 0, "and its grip");
  await app.press("Ctrl+B");
  await app.until(`document.querySelector(".side").offsetParent`, "and shows it again");
});

flow("closing and reopening: the working threads run again, the others come back ended", async (app) => {
  const lamps = await app.newThread({ item: "S002", name: "Lamps" });
  await say(app, "Light them", lamps.title);
  await app.click(".composer textarea");
  await app.type("keep working on them");
  await app.press("Enter");
  await app.untilCore(() => app.thread(lamps.title), (x) => x.status === "running", "Lamps is working");
  const signs = await app.newThread({ item: "S003", name: "Signs" });
  await say(app, "Paint them", signs.title);
  await endSession(app, signs.title);
  const before = (await app.launches()).length;
  await app.reopen();
  await app.until(`document.querySelector(".backdrop .card")`, "the app asks what to bring back");
  assert.match(await app.text(".backdrop .card"), /S002 Lamps/);
  assert.match(await app.text(".backdrop .card"), /S003 Signs/);
  const ticked = await app.js<string[]>(`[...document.querySelectorAll(".backdrop .card li")].filter((l) => l.querySelector("input").checked).map((l) => l.textContent)`);
  assert.equal(ticked.length, 1);
  assert.match(ticked[0], /S002 Lamps/, "the one that was working is ticked");
  await app.click(".backdrop .card .btn.primary");
  await app.until(`!document.querySelector(".backdrop .card")`);
  const l = await app.untilCore(() => app.launches(), (x) => x.length === before + 1, "one thread starts again");
  assert.equal(l.at(-1)!.resume, true, "with its conversation");
  assert.equal((await app.thread(signs.title)).status, "exited");
  await app.click(".side .list .row", "S002 Lamps");
  await app.until(`[...document.querySelectorAll(".chat .claude")].some((b) => b.textContent.includes("Echo: Light them"))`, "its conversation is shown");
});

flow("closing and reopening: Start fresh brings nothing back", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  const before = (await app.launches()).length;
  await app.reopen();
  await app.click(".backdrop .card .btn", "Start fresh");
  await app.until(`!document.querySelector(".backdrop .card")`);
  await new Promise((r) => setTimeout(r, 300));
  assert.equal((await app.launches()).length, before, "nothing starts");
  assert.ok((await app.threads()).every((t) => t.status === "exited"), "nothing runs");
});

flow("the model and the effort of a thread apply when it resumes", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await say(app, "Hello", t.title);
  await endSession(app, t.title);
  await app.click(".config .model");
  await app.click(".menu button", "Opus");
  await app.js(`(() => { const r = document.querySelector('.config input[type=range]'); r.value = "0"; r.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  await app.until(`document.querySelector(".config .val").textContent === "low"`, "the effort shows low");
  await app.click(".composer .ended .btn.primary", "Resume");
  const l = await app.untilCore(() => app.launches(), (x) => x.length === 2, "the resume");
  const arg = (flag: string) => l[1].args[l[1].args.indexOf(flag) + 1];
  assert.equal(arg("--model"), "opus");
  assert.equal(arg("--effort"), "low");
  // A new thread starts with the last choice.
  const next = await app.newThread({ item: "S003", name: "Signs" });
  const n = await app.launch(3);
  assert.equal(n.args[n.args.indexOf("--model") + 1], "opus", `${next.title} takes the model chosen last`);
});

flow("the usage pane: both accounts, one at a time", async (app) => {
  const t = await app.newThread({ account: "main", item: "S002", name: "Lamps" });
  await say(app, "Count this", t.title);
  assert.deepEqual(await app.texts("aside.right .usage .switch button"), ["Both", "Main", "Sub"]);
  await app.click("aside.right .usage .switch button", "Sub");
  await app.until(`document.querySelector("aside.right .usage .switch button.on")?.textContent.trim() === "Sub"`, "Sub shown");
  await app.click("aside.right .usage .switch button", "Main");
  await app.until(`document.querySelector("aside.right .usage .switch button.on")?.textContent.trim() === "Main"`, "Main shown");
});

/** The window's columns, left to right: each ends where the next starts, and nothing sticks out. */
async function columns(app: App, what: string) {
  const c = await app.js(`(() => {
    const box = (s) => document.querySelector(s).getBoundingClientRect();
    const page = box("main.page"), right = box("aside.right"), usage = document.querySelector("aside.right .usage"), heat = box("aside.right .usage .foot");
    return { between: Math.round(right.left - page.right), edge: Math.round(window.innerWidth - right.right), width: Math.round(right.width),
      sideways: usage.scrollWidth - usage.clientWidth, cut: Math.max(0, Math.round(heat.right - window.innerWidth)),
      grips: [...document.querySelectorAll(".app > [role=separator]")].map((g) => Math.round(g.getBoundingClientRect().width)) };
  })()`);
  assert.deepEqual({ between: c.between, edge: c.edge, sideways: c.sideways, cut: c.cut, grips: c.grips }, { between: 0, edge: 0, sideways: 0, cut: 0, grips: [0, 0] }, what);
  return c.width;
}

// F001, at Nez's window: 1920 x 1080 at 125 %, maximised.
for (const [name, storage, width] of [
  ["a fresh install", {}, 300],
  ["saved pane widths", { leftWidth: 340, rightWidth: 260 }, 260],
  ["the right pane saved at its narrowest", { rightWidth: 220 }, 220],
] as const) {
  flow(`no empty column beside the usage pane: ${name}`, async (app) => {
    await app.until(`document.querySelector("aside.right .usage .foot")`, "the usage numbers");
    assert.equal(await columns(app, "as opened"), width);
    await app.drag(`[aria-label="Resize the right pane"]`, -60);
    await app.until(`Math.round(document.querySelector("aside.right").getBoundingClientRect().width) === ${width + 60}`, "the pane 60 px wider");
    await columns(app, "after a drag");
  }, { storage, size: [1536, 864] });
}

flow("nothing lies between the chat and the usage pane (F001)", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  const at = await app.js(`(() => { const p = document.querySelector("main.page").getBoundingClientRect(); const a = document.querySelector("aside.right").getBoundingClientRect(); return { gap: a.left - p.right, width: a.width, right: innerWidth - a.right }; })()`);
  assert.deepEqual(at, { gap: 0, width: 300, right: 0 });
}, { size: [1920, 1000] });
