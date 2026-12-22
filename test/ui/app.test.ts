// What a person does around the threads: switch projects, filter by account, History, the archive,
// the map, resize the panes, close and reopen the app, pick a model, read usage. No tabs, no keys:
// the list (and the map) is how a thread is opened.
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

flow("switching projects: each keeps its own threads, lands on a new chat, and the choice is kept", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.switchTo("Beta");
  assert.deepEqual(await app.rows(), [], "Alpha's thread is not in Beta");
  assert.equal(await app.count(".tab"), 0, "there are no tabs any more");
  assert.equal(await app.text(".head .crumbs .name"), "New chat", "switching lands on a new chat page, not on Alpha's chat or Beta's map");
  await app.click(".side .nav .new");
  await app.until(`document.querySelector(".newchat[data-loaded='true'] textarea")`, "the new chat page");
  assert.match(await app.text(".newchat .center"), /Beta/, "a new chat in Beta");
  await app.kind("item");
  assert.deepEqual(await app.texts(".newchat .items [role=option] .id"), ["S001"], "Beta's plan");
  await app.kind("fix");
  assert.deepEqual(await app.texts(".newchat .items [role=option] .id"), ["F001"], "no fixes yet, so a new one is F001");
  const fan = await app.newThread({ item: "S001", name: "Fan curves" });
  assert.equal(path.resolve(fan.cwd), app.project("Beta"));
  assert.equal(path.resolve((await app.settings()).projectDir), app.project("Beta"));
  // The switcher shows which projects have threads.
  await app.click(".side .top .project-name");
  assert.deepEqual(await app.texts(".menu .projects button .grow"), ["Alpha", "Beta"]);
  await app.press("Escape");
  await app.switchTo("Alpha");
  assert.deepEqual(await app.rows(), ["S002 Lamps"]);
  assert.equal(await app.text(".head .crumbs .name"), "New chat", "back in Alpha lands on a new chat page too");
  await app.click(".side .list .row", "S002 Lamps");
  assert.equal(await app.shown(), "S002 Lamps", "clicking the row opens its chat");
  await app.reopen();
  assert.equal(await app.count(".backdrop .card"), 0, "reopening asks nothing");
  assert.equal(await app.text(".side .top .project-name"), "Alpha", "the last project opens again");
});

flow("a new chat: the first message, account, model and effort chosen there start its thread", async (app) => {
  await app.click(".side .nav .new");
  await app.until(`document.querySelector(".newchat[data-loaded='true'] textarea")`, "the new chat page");
  assert.equal(await app.count(".newchat .center svg"), 1, "the symbol stays in the middle");
  await app.click(`.newchat .accounts [data-account="sub"]`);
  await app.kind("item");
  await app.click(".newchat .items [role=option]", "Street lamps");
  await app.click(".newchat .config .model");
  await app.click(".menu button", "Haiku");
  await app.js(`(() => { const r = document.querySelector('.newchat .config input[type=range]'); r.value = "0"; r.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  await app.until(`document.querySelector(".newchat .config .val")?.textContent === "low"`, "effort low");
  await app.click(".newchat textarea");
  await app.type("Light them at dusk");
  await app.click(".newchat .send");
  const t = await app.untilCore(() => app.threads(), (l) => l.length === 1, "one thread");
  assert.equal(t[0].account, "sub");
  assert.equal(t[0].item, "S002");
  const l = await app.launch(1);
  assert.equal(path.basename(l.configDir), "cfg-sub", "on Sub, as chosen on the page");
  assert.equal(l.args[l.args.indexOf("--model") + 1], "haiku", "the model chosen on the page");
  assert.equal(l.args[l.args.indexOf("--effort") + 1], "low", "the effort chosen on the page");
  await app.until(`[...document.querySelectorAll(".chat .user .bubble")].some((b) => b.textContent.includes("Light them at dusk"))`, "the first message is its first prompt");
  assert.equal(await app.shown(), t[0].title, "its chat opens");
});

flow("a new chat with no message starts an empty, waiting thread", async (app) => {
  await app.click(".side .nav .new");
  await app.until(`document.querySelector(".newchat[data-loaded='true'] textarea")`, "the new chat page");
  await app.kind("item");
  await app.click(".newchat .items [role=option]", "Street lamps");
  await app.click(".newchat .send");
  const t = await app.untilCore(() => app.threads(), (l) => l.length === 1, "one thread");
  assert.equal(t[0].title, "S002 Street lamps");
  await app.until(`document.querySelector(".chat .bare")`, "the empty chat shows the symbol");
  assert.equal(await app.count(".chat .composer textarea"), 1, "and its message box, waiting");
  await say(app, "Hello there", t[0].title);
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
  assert.equal(await app.count(".backdrop .card"), 0, "reopening asks nothing");
  await app.until(`document.querySelector(".side .list .row.ended")`, "History is still on after reopening, and the ended threads are back in it");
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

flow("the map: area pills and item boxes, a pill folds, the legend filters, a box opens its newest thread's chat", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  await app.newThread({ item: "F001", name: "Stairs" });
  await app.click(".side .nav .map");
  await app.until(`document.querySelectorAll("div.map .area").length === 2`, "two area pills");
  assert.match(await app.text("div.map"), /Streets/);
  assert.match(await app.text("div.map"), /Weather/);
  assert.doesNotMatch(await app.text("div.map"), /F001|Stairs/, "a fix is not on the map");
  assert.ok((await app.count("div.map .box")) >= 3, "the items are boxes");
  // Hovering S002's box shows its item and its thread. (Dispatched: a CDP mouse-move does
  // not hover the scaled stage in headless Edge; the box click below is a real one.)
  await app.js(`(() => { const el = [...document.querySelectorAll("div.map .box")].find((e) => e.textContent.includes("002")); el?.dispatchEvent(new MouseEvent("mouseenter", { bubbles: true })); el?.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, clientX: 120, clientY: 120 })); })()`);
  await app.until(`document.querySelector(".tip")?.textContent.includes("S002")`, "the tooltip");
  assert.match(await app.text(".tip"), /S002 Lamps/);
  // A pill folds its area to the pill alone (kept for the project); clicking again unfolds it.
  const boxes = await app.count("div.map .box");
  await app.click("div.map .area", "Streets");
  await app.until(`document.querySelector("div.map .area.folded")`, "Streets folds");
  assert.ok((await app.count("div.map .box")) < boxes, "its boxes are gone");
  assert.match(await app.text("div.map"), /Streets/, "its pill stays");
  await app.click("div.map .area", "Streets");
  await app.until(`!document.querySelector("div.map .area.folded") && document.querySelectorAll("div.map .box").length === ${boxes}`, "Streets unfolds");
  // A legend chip picks a status out; Esc clears it.
  await app.click("div.map .legend button", "To do");
  await app.until(`document.querySelectorAll("div.map .box.dim").length > 0`, "the rest dim");
  assert.ok((await app.count("div.map .box:not(.dim)")) >= 1, "the open items stay");
  await app.press("Escape");
  await app.until(`!document.querySelector("div.map .box.dim")`, "Esc clears the filter");
  // Clicking the box opens its newest thread's chat; Threads goes back to the chat page.
  await app.click("div.map .box", "002");
  await app.until(`document.querySelector(".head .crumbs .name")?.textContent === "S002 Lamps"`, "the chat opens");
  await app.click(".side .nav .map");
  await app.until(`document.querySelector("div.map .area")`, "the map again");
  await app.click(".side .nav .threads");
  await app.until(`!document.querySelector("div.map .stage") && document.querySelector(".head .crumbs .name")?.textContent === "S002 Lamps"`, "Threads brings the chat back");
  assert.equal(await app.count(".side .report"), 0, "there is no report pane any more");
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

flow("closing and reopening: nothing relaunches or asks; everything comes back ended under History", async (app) => {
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
  assert.equal(await app.count(".backdrop .card"), 0, "the app asks nothing");
  await app.untilCore(() => app.threads(), (l) => l.length === 2, "both threads are listed again");
  await new Promise((r) => setTimeout(r, 300));
  assert.equal((await app.launches()).length, before, "nothing relaunches, not even the one that was working");
  assert.ok((await app.threads()).every((t) => t.status === "exited"), "both come back ended");
  assert.deepEqual(await app.rows(), [], "ended threads stay out of the list until History");
  assert.match(await app.text(".side .list"), /2 ended: History shows them/);
  await app.click(".side .nav .history");
  await app.until(`document.querySelectorAll(".side .list .row.ended").length === 2`, "History lists both");
  assert.deepEqual((await app.rows()).sort(), ["S002 Lamps", "S003 Signs"]);
  await app.click(".side .list .row", "S002 Lamps");
  await app.until(`[...document.querySelectorAll(".chat .claude")].some((b) => b.textContent.includes("Echo: Light them"))`, "its conversation is shown");
  await app.click(".composer .ended .btn.primary", "Resume");
  const l = await app.untilCore(() => app.launches(), (x) => x.length === before + 1, "Resume starts it again, by hand");
  assert.equal(l.at(-1)!.resume, true, "with its conversation");
});

flow("the model and the effort of a thread apply when it resumes", async (app) => {
  const t = await app.newThread({ item: "S002", name: "Lamps" });
  await say(app, "Hello", t.title);
  await endSession(app, t.title);
  await app.click(".config .model");
  await app.click(".menu button", "Sonnet 5.6");
  await app.until('document.querySelector(".config .model").textContent.includes("Sonnet 5.6")');
  await app.click(".config .model");
  await app.click(".menu button", "Opus 5.6");
  await app.until('document.querySelector(".config .model").textContent.includes("Opus 5.6")');
  await app.js(`(() => { const r = document.querySelector('.config input[type=range]'); r.value = "0"; r.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  await app.until(`document.querySelector(".config .val").textContent === "low"`, "the effort shows low");
  await app.click(".composer .ended .btn.primary", "Resume");
  const l = await app.untilCore(() => app.launches(), (x) => x.length === 2, "the resume");
  const arg = (flag: string) => l[1].args[l[1].args.indexOf(flag) + 1];
  assert.equal(arg("--model"), "claude-opus-5-6");
  assert.equal(arg("--effort"), "low");
  // A new thread starts with the last choice.
  const next = await app.newThread({ item: "S003", name: "Signs" });
  const n = await app.launch(3);
  assert.equal(n.args[n.args.indexOf("--model") + 1], "claude-opus-5-6", `${next.title} takes the model chosen last`);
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
    // The heatmap grows with the pane: cells fill the row and stay square.
    const heat = await app.js<{ cells: number; foot: number; cw: number; ch: number }>(`(() => { const c = document.querySelector("aside.right .usage .cells")?.getBoundingClientRect(); const f = document.querySelector("aside.right .usage .foot")?.getBoundingClientRect(); const cell = document.querySelector("aside.right .usage .cell")?.getBoundingClientRect(); return { cells: c?.width ?? 0, foot: f?.width ?? 0, cw: cell?.width ?? 0, ch: cell?.height ?? 0 }; })()`);
    assert.ok(heat.cells > 230, `heatmap fills the wider pane: ${JSON.stringify(heat)}`);
    assert.ok(Math.abs(heat.cells - heat.foot) <= 1, `heatmap and its foot line up: ${JSON.stringify(heat)}`);
    assert.ok(Math.abs(heat.cw - heat.ch) <= 2, `cells stay square: ${JSON.stringify(heat)}`);
  }, { storage, size: [1536, 864] });
}

flow("nothing lies between the chat and the usage pane (F001)", async (app) => {
  await app.newThread({ item: "S002", name: "Lamps" });
  const at = await app.js(`(() => { const p = document.querySelector("main.page").getBoundingClientRect(); const a = document.querySelector("aside.right").getBoundingClientRect(); return { gap: a.left - p.right, width: a.width, right: innerWidth - a.right }; })()`);
  assert.deepEqual(at, { gap: 0, width: 300, right: 0 });
}, { size: [1920, 1000] });

flow("both chat tabs show the saved version and send explicit model choices", async (app) => {
  // Intercept only Workstation so a test never writes to the user's live project.
  await app.js(`(() => {
    const bridge = window.__TAURI_INTERNALS__, invoke = bridge.invoke.bind(bridge);
    const saved = { Orchestration: "opus", Evaluator: "sonnet" };
    bridge.invoke = async (cmd, args) => {
      if (cmd !== "module_call" || args.cmd !== "workstation") return invoke(cmd, args);
      const { path, body } = args.args;
      if (path === "/config") saved[body.role] = body.choice;
      if (path !== "/chat") return {};
      const choice = saved[body.role];
      return { choice, model: choice, effort: "high", busy: false, messages: [] };
    };
  })()`);
  await app.click(".leads .lead");
  const select = 'document.querySelector(\'.station select[aria-label="Model"]\')';
  const shown = (label: string) => app.until(`${select}?.selectedOptions[0]?.text === "${label}" && !${select}.disabled`, label);
  await shown("Opus 5.6");
  for (const [value, label] of Object.entries({ neon: "Neon 4", carbon: "Carbon 4", astra: "Astra 6.3" })) {
    await app.js(`(() => {
      const s = ${select};
      s.value = "${value}";
      if (!s.selectedOptions.length || s.selectedOptions[0].disabled) throw Error("Missing model");
      s.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
    await shown(label);
  }
  await app.click(".station .bar button", "Evaluator");
  await shown("Sonnet 5.6");
  await app.click(".station .bar button", "Orchestrator");
  await shown("Astra 6.3");
});
