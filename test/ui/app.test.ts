// Getting around the window: the left pane, the phone's bar, Back, the theme, zoom, the projects, the
// thread list with its filter and History, the panes, the quotas, closing and opening the app again.
// Real core, fake claude, headless Edge (driver.ts).
import assert from "node:assert/strict";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();
const pages = (app: App) => app.texts(".bottom .label");
/** Accounts, programs and paired devices: Workstation's own dialog. */
const accounts = '[role=dialog][aria-label="Settings"]';

flow("the desktop: the project, New thread, its Orchestrator, Evaluator and threads at the left; no bottom bar", async (app) => {
  assert.equal(await app.text(".side .project .name"), "Alpha");
  assert.deepEqual(await app.texts(".side .list > .go"), ["New thread", "Orchestrator", "Evaluator"]);
  assert.equal(await app.count(".bottom, .head .theme, .head .gear, .fab"), 0, "those are the phone's");
  assert.equal(await app.shown(), "Orchestrator");
  assert.match(await app.text(".page h1"), /^What's up next/);
  await app.tab("evaluator");
  assert.equal(await app.shown(), "Evaluator");
  assert.equal(await app.count('.side [data-seat-row="evaluator"].active'), 1);
  assert.deepEqual(await app.rows(), []);
  await app.click(".side .new");
  assert.equal(await app.shown(), "New Thread");
  assert.equal((await app.threads()).length, 0, "nothing runs yet");
});

flow("there is no settings page: the gear has the accounts and programs, a chat's choices are in its message box", async (app) => {
  const phone = await app.phone();
  try {
    for (const [a, gear] of [[app, ".side .gear"], [phone, ".head .gear"]] as const) {
      await a.click(gear);
      await a.until(`document.querySelector('${accounts}')?.textContent.includes("Claude accounts")`, "the accounts");
      assert.equal(await a.count(`${accounts} :is([data-model], [data-effort], [data-context], [data-style], [data-look])`), 0, "nothing about a chat");
      await a.press("Escape");
      await a.until(`!document.querySelector('${accounts}')`, "closed");
    }
    assert.deepEqual(await app.js(`[...document.querySelectorAll(".composer .box [data-control]")].map((b) => b.dataset.control)`), ["model", "effort", "account", "access", "context"]);
  } finally {
    await phone.close();
  }
});


flow("the phone: one bar of four pages, the threads first, the theme beside the gear, Back", async (app) => {
  const phone = await app.phone();
  try {
    assert.deepEqual(await pages(phone), ["Chats", "Evaluator", "Reports", "Quotas"]);
    assert.equal(await phone.text(".bottom .on .label"), "Chats");
    assert.equal(await phone.js(`document.querySelector(".head .theme").nextElementSibling.matches(".gear")`), true, "beside the gear");
    for (const [id, title] of [["evaluator", "Evaluator"], ["reports", "Reports"], ["usage", "Quotas"], ["chats", "Alpha"]]) {
      await phone.click(`.bottom [data-page="${id}"]`);
      assert.equal(await phone.shown(), title);
    }
    await phone.click('[data-seat-row="orchestrator"]');
    assert.equal(await phone.shown(), "Orchestrator");
    assert.equal(await phone.count(".bottom, .head .theme, .head .gear"), 0, "a chat has the whole screen");
    await phone.click(".head .back");
    assert.equal(await phone.shown(), "Alpha");
    await phone.click(".head .project");
    await phone.click(".menu.projects button", "Beta");
    await phone.until(`document.querySelector(".head .title").textContent === "Beta"`, "the project Beta");
    await phone.click(".fab");
    await phone.until(`document.querySelector(".new-thread .composer")`, "a new thread");
    await phone.click('[data-control="effort"]');
    await phone.until(`document.querySelectorAll(".sheet .models button").length === 5 && document.querySelector(".sheet [data-access]")`, "everything it runs on, in one sheet");
    assert.equal(await phone.js(`(() => { const r = document.querySelector(".sheet").getBoundingClientRect(); return r.left === 0 && Math.round(r.right) === innerWidth && Math.round(r.bottom) === innerHeight; })()`), true, "from the bottom, as wide as the screen");
    await phone.js(`window.__workstationBack()`);
    await phone.until(`!document.querySelector(".sheet")`, "Back closes it");
    assert.equal(await phone.shown(), "New Thread", "and only that");
    assert.deepEqual(phone.problems, []);
  } finally {
    await phone.close();
  }
});

flow("the theme's button beside the settings swaps the theme, and it is kept", async (app) => {
  const paper = () => app.js<string>(`getComputedStyle(document.querySelector(".ember.page")).backgroundColor`);
  assert.equal(await app.js(`document.querySelector(".side .foot .theme").nextElementSibling.matches(".gear")`), true, "beside the settings");
  assert.equal(await paper(), "rgb(255, 255, 255)");
  await app.click(".side .theme");
  await app.until(`getComputedStyle(document.querySelector(".ember.page")).backgroundColor === "rgb(12, 12, 12)"`, "dark, Android's own black");
  await app.reopen();
  assert.equal(await paper(), "rgb(12, 12, 12)");
  await app.click(".side .theme");
  await app.until(`getComputedStyle(document.querySelector(".ember.page")).backgroundColor === "rgb(255, 255, 255)"`, "light again");
}, { storage: { theme: "light" } });

flow("Ctrl and the wheel zoom the window; it is kept; Ctrl+0 goes back", async (app) => {
  const zoom = () => app.js<string>(`localStorage.getItem("zoom")`);
  const wheel = (by: number, ctrl = true) => app.js<boolean>(`!document.querySelector(".page").dispatchEvent(new WheelEvent("wheel", { deltaY: ${by}, ctrlKey: ${ctrl}, bubbles: true, cancelable: true }))`);
  assert.equal(await wheel(-100), true, "the browser's own is not used");
  await wheel(-100);
  assert.equal(await zoom(), "1.2");
  assert.equal(await wheel(-100, false), false, "without Ctrl it scrolls");
  await wheel(100);
  assert.equal(await zoom(), "1.1");
  await app.pressInPage("Ctrl+0");
  assert.equal(await zoom(), "1");
}, { size: [1536, 864] });

flow("switching projects: each has its own threads and lands on its Orchestrator", async (app) => {
  await app.newThread({ text: "Light the lamps" });
  await app.switchTo("Beta");
  assert.deepEqual(await app.rows(), []);
  assert.equal(await app.shown(), "Orchestrator");
  await app.switchTo("Alpha");
  assert.deepEqual(await app.rows(), ["Light the lamps"]);
  await app.reopen();
  assert.equal(await app.text(".side .project .name"), "Alpha", "the last project opens again");
});

flow("another folder becomes a project, plan or not", async (app) => {
  await app.click(".side .project");
  await app.click(".menu.projects button", "Open another folder");
  await app.until(`document.querySelector('[aria-label="Open a folder"] .path')?.textContent.includes("projects")`, "the picker, where this project is");
  await app.click('[aria-label="Open a folder"] .list button', "Loose");
  await app.click('[aria-label="Open a folder"] .btn.primary', "Open Loose");
  await app.until(`document.querySelector(".side .project .name").textContent === "Loose"`, "Loose is the project");
  assert.ok((await app.settings()).projects.some((p: any) => p.name === "Loose"));
  const t = await app.newThread({ text: "Scratch work" });
  assert.equal(path.resolve(t.cwd), app.project("Loose"));
});

flow("the list: what needs you, what works, then newest to oldest; a filter; History", async (app) => {
  await app.newThread({ text: "The oldest", account: "main" });
  await app.newThread({ text: "Then this", account: "sub" });
  await app.newThread({ text: "keep working on it", account: "main" });
  await app.newThread({ text: "ask me something", account: "main" });
  await app.newThread({ text: "The newest", account: "main" });
  await app.when("The newest", "idle");
  await app.until(`document.querySelectorAll(".side .group").length === 3`, "three groups");
  assert.deepEqual(await app.texts(".side .group"), ["Needs you", "Working", "Open"]);
  assert.deepEqual(await app.rows(), ["ask me something", "keep working on it", "The newest", "Then this", "The oldest"]);
  await app.click(".side .filter");
  await app.click(".menu button", "Sub");
  assert.deepEqual(await app.rows(), ["Then this"]);
  await app.click(".menu button", "Everything").catch(async () => (await app.click(".side .filter"), await app.click(".menu button", "Everything")));
  // An ended thread leaves the list until History is on; that is kept.
  await app.rightClick(".side .row", "The oldest");
  await app.click(".menu button", "End session");
  await app.until(`![...document.querySelectorAll(".side .row")].some((r) => r.textContent.includes("The oldest"))`, "gone from the list");
  await app.click(".side .history");
  await app.until(`document.querySelector(".side .row.ended")`, "History shows it");
  assert.equal((await app.rows()).at(-1), "The oldest");
});

flow("closing and opening the app: nothing relaunches; a message takes an ended thread up again", async (app) => {
  const t = await app.newThread({ text: "Light the lamps" });
  await app.when(t.title, "idle");
  await app.reopen();
  await app.untilCore(() => app.thread(t.title), (x) => x.status === "exited", "ended");
  assert.equal((await app.launches()).length, 1, "nothing relaunches");
  if (!(await app.count(".side .history.on"))) await app.click(".side .history");
  await app.click(".side .row", t.title);
  await app.until(`document.querySelector(".chat").textContent.includes("Echo: Light the lamps")`, "its conversation");
  await app.say("And now the signs");
  const l = await app.launch(2);
  assert.equal(l.resume, true, "the same conversation goes on");
  await app.until(`document.querySelector(".chat").textContent.includes("Echo: And now the signs")`, "the answer");
});

flow("side panes on the desktop: dragged, reset, hidden", async (app) => {
  assert.equal(await app.width(".side"), 290);
  assert.equal(await app.width("aside.right"), 300);
  await app.drag(".grip.left", 60);
  await app.until(`Math.round(document.querySelector(".side").getBoundingClientRect().width) === 350`, "60 px wider");
  await app.reopen();
  assert.equal(await app.width(".side"), 350, "kept");
  await app.doubleClick(".grip.left");
  await app.until(`Math.round(document.querySelector(".side").getBoundingClientRect().width) === 290`, "reset");
  await app.press("Ctrl+B");
  await app.until(`!document.querySelector(".side").offsetParent`, "hidden");
  await app.press("Ctrl+B");
  await app.click('.head [data-side="usage"]');
  await app.until(`!document.querySelector("aside.right")?.offsetParent`, "the right pane hidden");
  assert.ok(await app.count(".head .controls, .head [title='Close'], .head [title='Minimise'], .head [title='Minimize']"), "the window's own buttons move to the header");
});

flow("nothing lies between the page and the right pane, and the pane isn't cut", async (app) => {
  await app.until(`document.querySelector("aside.right .quotas .cell")`, "the numbers");
  const c = await app.js(`(() => { const p = document.querySelector("main.page").getBoundingClientRect(), a = document.querySelector("aside.right").getBoundingClientRect(), u = document.querySelector("aside.right .quotas"); return { gap: a.left - p.right, right: innerWidth - a.right, sideways: u.scrollWidth - u.clientWidth }; })()`);
  assert.deepEqual(c, { gap: 0, right: 0, sideways: 0 });
}, { size: [1536, 864], storage: { rightWidth: 220 } });

flow("the right pane: its two buttons open it on Quotas or on Reports, and close it", async (app) => {
  await app.until(`document.querySelector('[data-quota="deepseek"]')?.textContent.includes("USD") && document.querySelector('[data-quota="main"]')`, "the balances");
  assert.deepEqual(await app.js(`[...document.querySelectorAll("aside.right [data-quota]")].map((q) => q.dataset.quota)`), ["main", "sub", "codex", "gemini", "deepseek"]);
  assert.deepEqual(await app.texts("aside.right .who b:first-of-type"), ["Claude · Main", "Claude · Sub", "Codex", "Gemini", "DeepSeek"], "each by its name");
  assert.match(await app.text('[data-quota="codex"] .meters'), /^20%.*35%/);
  assert.equal(new Set(await app.js(`[...document.querySelectorAll("aside.right .logo")].map((l) => getComputedStyle(l).color)`)).size, 5, "each mark in its own colour");
  assert.equal(await app.count("aside.right .quotas .heat"), 1);
  await app.until(`[...document.querySelectorAll("aside.right .cell")].some((c) => c.title.includes("12k tokens"))`, "Claude's 7k and Codex's 5k on one square");
  await app.click('.head [data-side="reports"]');
  await app.until(`document.querySelector('[data-pane="reports"]')`, "the reports, in the same pane");
  assert.equal(await app.count("aside.right [data-quota]"), 0);
  assert.equal(await app.js(`document.querySelector('.head [data-side="reports"]').ariaPressed`), "true");
  await app.click('.head [data-side="reports"]');
  await app.until(`!document.querySelector("aside.right")?.offsetParent`, "pressed again it closes");
  await app.click('.head [data-side="reports"]');
  await app.reopen();
  assert.equal(await app.count('[data-pane="reports"]'), 1, "Reports is kept");
});

flow("the phone's Quotas: every name, when each window resets, and the whole height used", async (app) => {
  const phone = await app.phone();
  try {
    await phone.click('.bottom [data-page="usage"]');
    await phone.until(`document.querySelector('[data-quota="codex"] .meters')?.textContent.includes("35%")`, "the numbers");
    assert.deepEqual(await phone.texts(".who b:first-of-type"), ["Claude · Main", "Claude · Sub", "Codex", "Gemini", "DeepSeek"]);
    assert.match(await phone.js(`[...document.querySelectorAll(".back")].filter((b) => b.offsetHeight).map((b) => b.textContent).join()`), /resets/);
    const fit = await phone.js(`(() => { const s = document.querySelector(".page .scroll"), h = document.querySelector(".heat").getBoundingClientRect(); return { scrolls: s.scrollHeight > s.clientHeight + 1, sideways: s.scrollWidth > s.clientWidth, left: Math.round(s.getBoundingClientRect().bottom - h.bottom) }; })()`);
    assert.equal(fit.scrolls || fit.sideways, false, "it fits");
    assert.ok(fit.left < 30, `nothing left empty under it: ${fit.left} px`);
  } finally {
    await phone.close();
  }
});

flow("Reports: a card each with the mark of the model that wrote it; a press opens it in the page", async (app) => {
  await app.say("Please propose workers for the parser");
  await app.click(".card .run");
  await app.until(`document.querySelectorAll('.item[data-ended="true"]').length === 2`, "both workers ended", 20000);
  await app.press("Escape");
  await app.click('.head [data-side="reports"]');
  await app.until(`document.querySelectorAll('aside.right [data-report^="thread:"]').length >= 1`, "a worker's report");
  assert.equal(await app.count('aside.right [data-report^="thread:"] .logo'), await app.count('aside.right [data-report^="thread:"]'), "a mark on every one");
  const title = await app.text('aside.right [data-report^="thread:"] b');
  await app.click('aside.right [data-report^="thread:"]');
  assert.equal(await app.shown(), title);
});

flow("each seat has its own model, chosen in its message box; Concise is in Reports", async (app) => {
  await app.tab("evaluator");
  await app.choose("model", "opus");
  await app.until(`document.querySelector('.composer [data-control="model"]').textContent.includes("Opus")`, "Opus evaluates");
  await app.tab("orchestrator");
  assert.doesNotMatch(await app.text('.composer [data-control="model"]'), /Opus/, "the Orchestrator keeps its own");
  await app.choose("context", "400000");
  await app.untilCore(() => app.settings(), (s) => s.contextWindow === 400000, "the context size saved");
  assert.equal(await app.text('.composer [data-control="context"]'), "400k");
  await app.reopen();
  await app.tab("evaluator");
  assert.match(await app.text('.composer [data-control="model"]'), /Opus/);
  await app.say("Look at the lamps");
  const l = await app.launch(1);
  assert.match(l.args[l.args.indexOf("--model") + 1], /opus/);
  await app.until(`document.querySelector(".chat")?.textContent.includes("Echo: Look at the lamps")`, "its chat opens");
  await app.click(".head .back");
  await app.until(`document.querySelector(".chat-row")`, "and is kept on its page");
});
