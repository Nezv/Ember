// Getting around the window: the bottom bar, the chat tabs, Back, the theme's switch, the projects, the
// thread list with its filter and History, the panes, usage, closing and opening the app again.
// Real core, fake claude, headless Edge (driver.ts).
import assert from "node:assert/strict";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();
const pages = (app: App) => app.js<string[]>(`[...document.querySelectorAll(".bottom button")].map((b) => b.title)`);

flow("opening: the project's Orchestrator, three tabs, four pages, no old new-chat panel", async (app) => {
  assert.equal(await app.shown(), "Alpha");
  assert.deepEqual(await app.texts(".tabs-row button"), ["Orchestrator", "Evaluator", "Threads"]);
  assert.equal(await app.text(".tabs-row .on"), "Orchestrator");
  assert.deepEqual(await pages(app), ["Chat", "Projects", "Reports", "Quotas"]);
  assert.deepEqual(await app.rows(), []);
  await app.click(".side .new");
  assert.equal(await app.shown(), "New Thread");
  assert.doesNotMatch(await app.text(".ember"), /S00|F00|Plan item/, "no plan items or fixes to pick");
  assert.equal((await app.threads()).length, 0, "nothing runs yet");
});

flow("every page opens from the bar, and Back leaves what is on top", async (app) => {
  for (const [id, title] of [["projects", "Projects"], ["reports", "Reports"], ["usage", "Quotas"], ["chat", "Alpha"]]) {
    await app.click(`.bottom [data-page="${id}"]`);
    assert.equal(await app.shown(), title);
  }
  await app.click('.bottom [data-page="usage"]');
  await app.click(".head .gear");
  assert.equal(await app.shown(), "Configuration");
  await app.click(".head .back");
  assert.equal(await app.shown(), "Quotas", "back where it was opened");
});

flow("the theme's button beside the gear swaps the theme, and it is kept", async (app) => {
  const paper = () => app.js<string>(`getComputedStyle(document.querySelector(".ember")).backgroundColor`);
  assert.equal(await app.js(`document.querySelector(".head .theme").nextElementSibling.matches(".gear")`), true, "beside the gear");
  assert.equal(await paper(), "rgb(255, 255, 255)");
  await app.click(".head .theme");
  await app.until(`getComputedStyle(document.querySelector(".ember")).backgroundColor === "rgb(12, 12, 12)"`, "dark, Android's own black");
  await app.reopen();
  assert.equal(await paper(), "rgb(12, 12, 12)");
  await app.click(".head .theme");
  await app.until(`getComputedStyle(document.querySelector(".ember")).backgroundColor === "rgb(255, 255, 255)"`, "light again");
}, { storage: { theme: "light" } });

flow("switching projects: each has its own threads and lands on its Orchestrator", async (app) => {
  await app.newThread({ text: "Light the lamps" });
  await app.switchTo("Beta");
  assert.deepEqual(await app.rows(), []);
  assert.equal(await app.text(".tabs-row .on"), "Orchestrator");
  await app.switchTo("Alpha");
  assert.deepEqual(await app.rows(), ["Light the lamps"]);
  await app.reopen();
  assert.equal(await app.shown(), "Alpha", "the last project opens again");
});

flow("another folder becomes a project, plan or not", async (app) => {
  await app.click('.bottom [data-page="projects"]');
  await app.click(".pill", "Open folder");
  await app.until(`document.querySelector('[aria-label="Open a folder"] .path')?.textContent.includes("projects")`, "the picker, where this project is");
  await app.click('[aria-label="Open a folder"] .list button', "Loose");
  await app.click('[aria-label="Open a folder"] .btn.primary', "Open Loose");
  await app.until(`document.querySelector(".head .title").textContent === "Loose"`, "Loose is the project");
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
  await app.click('.head .tool[title^="Show or hide the quotas"]');
  await app.until(`!document.querySelector("aside.right")?.offsetParent`, "the quotas pane hidden");
  assert.ok(await app.count(".head .controls, .head [title='Close'], .head [title='Minimise'], .head [title='Minimize']"), "the window's own buttons move to the header");
});

flow("nothing lies between the page and the usage pane, and the pane isn't cut", async (app) => {
  await app.until(`document.querySelector("aside.right .quotas .cell")`, "the numbers");
  const c = await app.js(`(() => { const p = document.querySelector("main.page").getBoundingClientRect(), a = document.querySelector("aside.right").getBoundingClientRect(), u = document.querySelector("aside.right .quotas"); return { gap: a.left - p.right, right: innerWidth - a.right, sideways: u.scrollWidth - u.clientWidth }; })()`);
  assert.deepEqual(c, { gap: 0, right: 0, sideways: 0 });
}, { size: [1536, 864], storage: { rightWidth: 220 } });

flow("Quotas: a line per provider without its name, and one heatmap of them all", async (app) => {
  await app.click('.bottom [data-page="usage"]');
  await app.until(`document.querySelector('[data-quota="deepseek"]')?.textContent.includes("USD") && document.querySelector('[data-quota="main"]')`, "the balances");
  assert.deepEqual(await app.js(`[...document.querySelectorAll(".column [data-quota]")].map((q) => q.dataset.quota)`), ["main", "sub", "codex", "gemini", "deepseek"]);
  assert.match(await app.text('[data-quota="codex"]'), /^20% ?35%$/);
  assert.doesNotMatch(await app.text(".column .quotas"), /Main|Sub|Codex|Gemini|OpenAI|Anthropic|Google|DeepSeek|Provider/i);
  assert.equal(await app.count(".column .quotas .heat"), 1);
  await app.until(`[...document.querySelectorAll(".column .cell")].some((c) => c.title.includes("12k tokens"))`, "Claude's 7k and Codex's 5k on one square");
});

flow("Configuration: each seat has its own model; Concise is one switch for both places", async (app) => {
  await app.click(".head .gear");
  await app.click('[data-seat="evaluator"] [data-model="opus"]');
  await app.until(`document.querySelector('[data-seat="evaluator"] [data-model="opus"]').ariaChecked === "true"`, "Opus evaluates");
  assert.notEqual(await app.js(`document.querySelector('[data-seat="orchestrator"] [data-model="opus"]').ariaChecked`), "true", "the Orchestrator keeps its own");
  await app.click('[data-style="concise"]');
  await app.untilCore(() => app.settings(), (s) => s.concise === true, "saved");
  await app.click('[data-context="400000"]');
  await app.untilCore(() => app.settings(), (s) => s.contextWindow === 400000, "the context size saved");
  await app.click(".head .back");
  await app.click('.bottom [data-page="reports"]');
  await app.until(`document.querySelector(".pill.strong")?.textContent.includes("ON")`, "Reports shows it on");
  await app.reopen();
  await app.tab("evaluator");
  assert.match(await app.text('[data-control="model"]'), /Opus/);
  await app.say("Look at the lamps");
  const l = await app.launch(1);
  assert.match(l.args[l.args.indexOf("--model") + 1], /opus/);
});
