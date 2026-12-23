// Pictures in the chat (D14-D16): pasting from the clipboard into the message box, the small
// thumbnail under a step that read one, and the pictures an agent shows: large and centred, with
// < and >, opening over the window on click. Real core, fake claude, headless Edge (driver.ts).
import assert from "node:assert/strict";
import fs from "node:fs";
import { workflows, type App } from "./driver.ts";

const flow = workflows();

const box = ".composer textarea";
const viewer = '[role=dialog][aria-label="Picture"]';
/** Every picture matched is there and drawn (its data arrived and decodes). */
const drawn = (sel: string, n: number) => `(() => { const l = [...document.querySelectorAll(${JSON.stringify(sel)})]; return l.length === ${n} && l.every((i) => i.complete && i.naturalWidth > 0); })()`;

async function thread(app: App) {
  await app.newThread({ account: "main", text: "Lamps at dusk" });
  await app.when("Lamps at dusk", "idle");
  await app.until(`document.querySelector(".composer textarea")`, "the message box");
}

/** Ctrl+V with pictures on the clipboard, `size` pixels square, into the message box. */
async function paste(app: App, count = 1, size = 40) {
  await app.click(box);
  await app.js(`(async () => {
    const data = new DataTransfer();
    for (let i = 0; i < ${count}; i++) {
      const c = new OffscreenCanvas(${size}, ${size});
      const g = c.getContext("2d");
      g.fillStyle = ["#c96442", "#3a7d5c", "#35618e"][i % 3];
      g.fillRect(0, 0, ${size}, ${size});
      data.items.add(new File([await c.convertToBlob({ type: "image/png" })], "image.png", { type: "image/png" }));
    }
    document.querySelector(".composer textarea").dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  })()`);
}

const say = (app: App, text: string) => app.say(text);

flow("a pasted picture goes with the message: the agent gets it and its file", async (app) => {
  await thread(app);
  await paste(app, 2);
  await app.until(drawn(".composer .attached img", 2), "two pictures waiting in the message box");
  await app.click(".composer .attached .remove");
  await app.until(drawn(".composer .attached img", 1), "one taken out");
  await say(app, "what is this");
  await app.until(`document.querySelector(".chat .column").textContent.includes("Echo: what is this (saw 1 pictures, 1 saved)")`, "the agent saw it");
  await app.until(drawn(".chat .user .thumbs img", 1), "the picture in what was sent");
  assert.equal(await app.count(".composer .attached img"), 0, "the box is empty again");
  assert.equal((await app.texts(".chat .user .bubble")).at(-1), "what is this", "the file's line is for the agent only");
});

flow("a picture alone can be sent, and a very large one is made smaller", async (app) => {
  await thread(app);
  assert.equal(await app.js(`document.querySelector(".composer .send").disabled`), true);
  await paste(app, 1, 5000);
  await app.until(drawn(".composer .attached img", 1), "the picture");
  assert.equal(await app.js(`Math.max(document.querySelector(".composer .attached img").naturalWidth, document.querySelector(".composer .attached img").naturalHeight)`), 2000);
  await app.click(".composer .send");
  await app.until(`document.querySelector(".chat .column").textContent.includes("(saw 1 pictures, 1 saved)")`, "sent with no words");
  assert.equal(await app.count(".chat .user .bubble"), 1, "no empty bubble beside the first message's");
});

flow("pasted words are pasted as words", async (app) => {
  await thread(app);
  await app.click(box);
  const stopped = await app.js(`(() => { const data = new DataTransfer(); data.setData("text/plain", "hello"); const e = new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }); document.querySelector(".composer textarea").dispatchEvent(e); return e.defaultPrevented; })()`);
  assert.equal(stopped, false, "the box takes them itself");
});

flow("a picture the agent reads shows small under its step, and opens over the window", async (app) => {
  await thread(app);
  await say(app, "read a picture");
  await app.until(drawn(".chat .steps .thumbs img", 1), "the thumbnail, with the step closed");
  assert.ok((await app.js(`document.querySelector(".chat .steps .thumbs img").getBoundingClientRect().height`)) <= 96, "small");
  await app.click(".chat .steps .thumbs button");
  await app.until(drawn(`${viewer} img`, 1), "over the window");
  await app.press("Escape");
  await app.until(`!document.querySelector('${viewer}')`, "Esc closes it");
});

flow("shown pictures: large and centred, < and > between them, over the window on a click", async (app) => {
  await thread(app);
  await say(app, "show pictures");
  await app.until(drawn(".chat .gallery img", 1), "the first picture");
  assert.match(await app.text(".chat .gallery"), /The lamp.*Before the change.*1 \/ 2/);
  const off = await app.js(`(() => { const g = document.querySelector(".chat .gallery img").getBoundingClientRect(); const c = document.querySelector(".chat .column").getBoundingClientRect(); return { width: g.width, off: Math.abs((g.left + g.right) / 2 - (c.left + c.right) / 2) }; })()`);
  assert.ok(off.width > 400 && off.off < 3, `large and centred: ${JSON.stringify(off)}`);
  assert.equal(await app.count(".chat .steps"), 0, "the gallery stands for the step");
  const size = await app.js(`(() => { const of = (s) => document.querySelector(s); const g = of(".chat .gallery img").getBoundingClientRect(); return { spare: of(".chat .gallery .frame").getBoundingClientRect().width - g.width, tall: g.height, col: of(".chat .column").getBoundingClientRect().width, text: getComputedStyle(of(".chat .column")).fontSize }; })()`);
  assert.ok(size.spare <= 3 && size.tall <= 381, `the frame is no bigger than the picture: ${JSON.stringify(size)}`);
  assert.deepEqual([size.col, size.text], [680, "13.5px"], "the desktop's column and text (D39)");
  await app.click('.chat .gallery [title="Next picture"]');
  await app.until(`document.querySelector(".chat .gallery").textContent.includes("After it")`, "the second");
  await app.click('.chat .gallery [title="Next picture"]');
  await app.until(`document.querySelector(".chat .gallery").textContent.includes("1 / 2")`, "round to the first");
  await app.click('.chat .gallery [title="Previous picture"]');
  await app.until(`document.querySelector(".chat .gallery").textContent.includes("2 / 2")`, "and back");
  await app.click(".chat .gallery .frame");
  await app.until(drawn(`${viewer} img`, 1), "over the window");
  assert.match(await app.text(viewer), /After it.*2 \/ 2/);
  const wide = await app.js(`document.querySelector('${viewer} img').getBoundingClientRect().width`);
  assert.ok(wide >= off.width, "at least as large as in the chat");
  await app.press("ArrowRight");
  await app.until(`document.querySelector('${viewer}').textContent.includes("1 / 2")`, "arrow keys");
  await app.click(`${viewer} [title="Previous picture"]`);
  await app.until(`document.querySelector('${viewer}').textContent.includes("2 / 2")`, "its own < and >");
  await app.press("Escape");
  await app.until(`!document.querySelector('${viewer}')`, "Esc closes it");
});

flow("pictures are still there after the app is closed and opened again", async (app) => {
  await thread(app);
  await paste(app);
  await app.until(drawn(".composer .attached img", 1), "the picture");
  await say(app, "show pictures and read a picture");
  await app.until(drawn(".chat .gallery img", 1), "shown");
  // The files the agent showed go; the chat keeps its own copies.
  for (const f of ["before.svg", "after.svg"]) fs.rmSync(`${app.project("Alpha")}/${f}`);
  await app.reopen();
  // The thread is back as an ended one: listed with History on.
  await app.click(".side .history");
  await app.click(".side .row");
  await app.until(drawn(".chat .gallery img", 1), "the gallery again");
  await app.until(drawn(".chat .user .thumbs img", 1), "the pasted picture again");
  await app.until(drawn(".chat .steps .thumbs img", 1), "the read one again");
});
