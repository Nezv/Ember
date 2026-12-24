// The Orchestrator's work: a card, Run, the Evaluate pop-up, its batches, what the Evaluator is given.
// And the same chats on a paired phone. Real core, fake CLIs, headless Edge (driver.ts).
import assert from "node:assert/strict";
import { workflows, type App } from "./driver.ts";

const flow = workflows();

async function run(app: App) {
  await app.tab("orchestrator");
  await app.say("Please propose workers for the parser");
  await app.until(`document.querySelector('.card[data-status="pending"]')`, "the card");
  await app.click(".card .run");
  await app.until(`document.querySelector('.card[data-status="running"]')`, "it runs");
  assert.equal(await app.count('[aria-label="Evaluate"]'), 0, "nothing opens by itself");
  await app.click(".card button", "Evaluate");
  assert.equal(await app.count('.batch .item[data-ended="false"] .accept'), 0, "what works only waits");
}
const both = (app: App) => app.until(`document.querySelectorAll('.batch .item[data-ended="true"]').length === 2`, "both workers ended", 20000);

flow("Run opens nothing; the Evaluator gets one line, the instructions and the report, nothing else", async (app) => {
  await run(app);
  await both(app);
  await app.click('.sheet [data-control="model"]');
  await app.click('.menu [data-model="opus"]');
  await app.until(`document.querySelector('.sheet [data-control="model"]').textContent.includes("Opus")`, "a better model judges");
  const n = (await app.launches()).length;
  await app.click(".batch .go");
  const l = (await app.untilCore(() => app.launches(), (x) => x.length > n, "the Evaluator")).at(-1)!;
  assert.match(l.args[l.args.indexOf("--model") + 1], /opus/);
  assert.equal(l.args.includes("--append-system-prompt-file") || l.args.includes("--append-system-prompt"), false, "nothing is added to it");
  await app.click(".sheet .sent");
  await app.until(`document.querySelector(".chat .user .bubble")`, "its chat");
  const text = await app.js<string>(`document.querySelector(".chat .user .bubble").innerText`);
  assert.match(text, /^Evaluate this agent's work against the provided task instructions\s+#? ?Instructions 1\s+Write the parser, report done[\s\S]*Report 1\s+The work is done\.[\s\S]*Instructions 2\s+Write the docs, report done[\s\S]*Report 2/);
  // What it found reaches the Orchestrator.
  await app.tab("orchestrator");
  await app.until(`document.querySelector(".chat").textContent.includes("evaluated")`, "the Orchestrator is told", 25000);
});

flow("batches: split, append, drop, and all sent at once", async (app) => {
  await run(app);
  await both(app);
  assert.equal(await app.count(".batch"), 1, "one card, one batch");
  assert.equal(await app.text(".batch .go"), "Evaluate 2");
  await app.click(".batch .split");
  await app.until(`document.querySelectorAll(".batch").length === 2`, "split in two");
  await app.click(".batch .join");
  await app.until(`document.querySelectorAll(".batch").length === 1 && document.querySelectorAll(".batch .item").length === 2`, "together again");
  await app.click(".batch .split");
  await app.until(`document.querySelectorAll(".batch").length === 2`, "split again");
  const n = (await app.launches()).length;
  await app.click(".sheet .all");
  await app.untilCore(() => app.launches(), (x) => x.length === n + 2, "an Evaluator for each");
  await app.until(`document.querySelectorAll(".batch").length === 0 && document.querySelectorAll(".sheet .sent").length === 2`, "none waits");
});

flow("any thread that ended can be put up for evaluation, and taken off", async (app) => {
  const t = await app.newThread({ text: "Light the lamps" });
  await app.when(t.title, "idle");
  await app.menu("Evaluate");
  await app.until(`document.querySelector(".batch .item")?.textContent.includes("Light the lamps")`, "it waits");
  await app.click(".batch .see");
  await app.until(`document.querySelector(".batch pre")?.textContent.includes("# Report\\n\\nEcho: Light the lamps")`, "its last words are the report");
  await app.click('.sheet [data-control="model"]');
  await app.press("Escape");
  await app.until(`!document.querySelector(".menu") && document.querySelector('[aria-label="Evaluate"]')`, "Esc closes the menu, not the pop-up");
  await app.press("Escape");
  await app.until(`!document.querySelector('[aria-label="Evaluate"]')`, "then the pop-up");
  await app.tab("evaluator");
  assert.equal(await app.text(".evaluator .bar b"), "1 waiting", "the same list on its page");
  assert.equal(await app.count(".evaluator .item .logo"), 1);
  assert.equal(await app.text('.side [data-seat-row="evaluator"] .count'), "1");
  await app.click(".batch .accept");
  await app.until(`document.querySelectorAll(".batch").length === 0`, "taken off");
});

flow("the phone: no side panes, the same chats both ways, Back", async (app) => {
  const phone = await app.phone();
  try {
    assert.equal(await phone.js(`[...document.querySelectorAll(".side, aside.right, nav.ribbon, .drawer")].filter((e) => e.offsetParent).length`), 0, "no side panes");
    assert.equal(await phone.js(`document.documentElement.scrollWidth <= innerWidth`), true, "nothing sticks out");
    const t = await app.newThread({ text: "From the desktop" });
    await app.when(t.title, "idle");
    await phone.list();
    await phone.click(".threads .row", "From the desktop");
    await phone.say("From the phone");
    await app.until(`document.querySelector(".chat").textContent.includes("Echo: From the phone")`, "the desktop shows the phone's message and its answer");
    await phone.until(`document.querySelector(".chat").textContent.includes("Echo: From the phone")`, "and the phone too");
    await phone.js(`window.__workstationBack()`);
    await phone.until(`document.querySelector(".threads .row")`, "Back goes to the threads");
    // A setting made on one is the other's.
    await phone.click('[data-seat-row="orchestrator"]');
    await phone.choose("effort", "low");
    await app.tab("orchestrator");
    await app.until(`document.querySelector('.composer [data-control="effort"]').textContent.includes("Low")`, "the effort on the desktop too");
    // The line dies without a word (the PC slept): nothing heard for long, so the phone opens another by itself.
    await phone.js(`(() => { const E = EventSource, now = Date.now; window.lines = 0; window.EventSource = class extends E { constructor(u) { super(u); window.lines++; } }; Date.now = () => now() + 60000; })()`);
    await phone.until(`window.lines === 1`, "a new line", 9000);
    await app.say("After the silence");
    await phone.until(`document.querySelector(".chat").textContent.includes("Echo: After the silence")`, "and nothing is missed", 12000);
    assert.deepEqual(phone.problems, []);
  } finally {
    await phone.close();
  }
});
