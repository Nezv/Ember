// The project map in the real window: a 214-item plan (Make Alive's weekly plan's shape) fits the
// pane, its areas fold to their pills (kept per project), the circle stays in the middle.
// With MAP_SHOTS=<folder>, also saves pictures; with Make Alive's real plan and thread list on
// this PC, those are the real ones.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { workflows, type App } from "./driver.ts";

const flow = workflows();

const COUNTS = [14, 20, 38, 24, 32, 12, 14, 18, 12, 10, 4, 2, 14];
const WEEKLY = (() => {
  let n = 0;
  return COUNTS.map((c, ai) => {
    const items = Array.from({ length: c }, () => {
      n++;
      const id = `P${String(n).padStart(3, "0")}`;
      return `### ${id} · [${n % 20 === 0 ? "GATE-1" : "X"}] Task ${id} with a long title: that goes on\n> **Slot:** \`Code\`${n % 9 === 0 ? " · **Owner:** `Astra`" : ""}\n`;
    });
    return `### Phase ${ai} · Area ${ai} number (\`P001\`–\`P002\`)\n\n${items.join("\n")}`;
  }).join("\n");
})();

function install(app: App, plan: string, map: object) {
  const dir = app.project("Alpha");
  fs.writeFileSync(path.join(dir, "WEEK.md"), plan);
  fs.writeFileSync(path.join(dir, "map.json"), JSON.stringify(map));
}

const rect = (app: App, sel: string) => app.js<{ x: number; y: number; w: number; h: number }>(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; })()`);

async function open(app: App) {
  if (!(await app.count('.bottom [data-page="projects"]'))) await app.click(".head .back");
  await app.click('.bottom [data-page="projects"]');
  await app.click(".pill", "Map");
  await app.until(`document.querySelectorAll("div.map .box").length > 100`, "the boxes");
}

async function everythingInside(app: App) {
  const pane = await rect(app, "div.map .stagewrap");
  const bad = await app.js<string[]>(`(() => { const p = document.querySelector("div.map .stagewrap").getBoundingClientRect(); return [...document.querySelectorAll("div.map .box, div.map .area, div.map .core")].filter((e) => { const r = e.getBoundingClientRect(); return r.left < p.left - 1 || r.right > p.right + 1 || r.top < p.top - 1 || r.bottom > p.bottom + 1; }).map((e) => e.textContent.slice(0, 20)); })()`);
  assert.deepEqual(bad, [], `nothing off the page (pane ${pane.w}x${pane.h})`);
  const core = await rect(app, "div.map .core");
  const box = await rect(app, "div.map .stagebox");
  assert.ok(Math.abs(core.x + core.w / 2 - (box.x + box.w / 2)) < 2 && Math.abs(core.y + core.h / 2 - (box.y + box.h / 2)) < 2, "the project circle is in the middle");
}

flow("a 214-item plan fits the pane at 1920x1080; areas fold to their pills and stay folded", async (app) => {
  install(app, WEEKLY, { name: "Alpha", plan: "WEEK.md", areas: { "2": "Zombies" }, overrides: { P003: { status: "done", note: "" } } });
  await open(app);
  assert.equal(await app.count("div.map .box"), 214, "every item is a box");
  assert.equal(await app.count("div.map .area"), 13, "13 areas");
  assert.match(await app.text("div.map"), /Zombies/, "map.json's short area name");
  await everythingInside(app);
  // An agent delivering writes the status file (no restart, no reopen): the box follows within a refresh.
  const state = (id: string) => `[...document.querySelectorAll("div.map .box")].find((b) => b.textContent.includes("${id} "))?.className`;
  assert.match(await app.js<string>(state("P010")), /todo/);
  fs.writeFileSync(path.join(app.project("Alpha"), "map_status.json"), JSON.stringify({ P010: ["done", "delivered"], P011: { status: "partial", note: "half" } }));
  await app.until(`/\\bdone\\b/.test(${state("P010")}) && /\\bpartial\\b/.test(${state("P011")})`, "the status file's states on the map", 12000);
  const shots = process.env.MAP_SHOTS;
  if (shots) await app.shot(path.join(shots, "map-synthetic-all.png"));
  // Fold three areas: their boxes go, their pills stay, the rest still fit.
  for (const name of ["Zombies", "Area 4 number", "Area 12 number"]) await app.click("div.map .area", name);
  await app.until(`document.querySelectorAll("div.map .area.folded").length === 3`, "three pills folded");
  assert.equal(await app.count("div.map .box"), 214 - 38 - 32 - 14);
  await everythingInside(app);
  if (shots) await app.shot(path.join(shots, "map-synthetic-folded.png"));
  // Kept per project: closing and opening the app again shows the same three folded.
  await app.reopen();
  await open(app).catch(() => {});
  await app.until(`document.querySelectorAll("div.map .area.folded").length === 3`, "the folds are kept");
  // Fold all / unfold all.
  await app.click("div.map .legend button", "Fold all");
  await app.until(`document.querySelectorAll("div.map .box").length === 0 && document.querySelectorAll("div.map .area.folded").length === 13`, "all folded");
  await everythingInside(app);
  await app.click("div.map .legend button", "Unfold all");
  await app.until(`document.querySelectorAll("div.map .box").length === 214`, "all unfolded");
}, { size: [1920, 1080] });

flow("the 214-item map fits a smaller window too", async (app) => {
  install(app, WEEKLY, { name: "Alpha", plan: "WEEK.md" });
  await open(app);
  await everythingInside(app);
  const text = await app.js<number>(`parseFloat(getComputedStyle(document.querySelector("div.map .box")).fontSize) * parseFloat(document.querySelector("div.map .stage").style.transform.replace("scale(", ""))`);
  assert.ok(text > 4, `box text is ${text}px on screen`);
  if (process.env.MAP_SHOTS) await app.shot(path.join(process.env.MAP_SHOTS, "map-synthetic-small.png"));
}, { size: [1280, 800] });

flow("a thread named after an item is on the map; its box opens the chat, Back returns to the map", async (app) => {
  await app.newThread({ text: "Lamps" });
  await app.menu("Rename");
  await app.until(`document.activeElement?.matches(".head input.field")`, "the field");
  await app.press("Ctrl+A");
  await app.type("S002 Lamps");
  await app.press("Enter");
  await app.untilCore(() => app.threads(), (l) => l[0].item === "S002", "filed under S002");
  await app.click(".head .back");
  await app.click('.bottom [data-page="projects"]');
  await app.click(".pill", "Map");
  await app.until(`document.querySelectorAll("div.map .area").length === 2`, "two areas");
  await app.click("div.map .legend button", "To do");
  await app.until(`document.querySelectorAll("div.map .box.dim").length > 0`, "the rest dim");
  await app.press("Escape");
  await app.until(`!document.querySelector("div.map .box.dim")`, "Esc clears it");
  await app.click("div.map .box", "002");
  await app.until(`document.querySelector(".head .title")?.textContent === "S002 Lamps"`, "the chat");
  await app.click(".head .back");
  await app.until(`document.querySelector("div.map .area")`, "the map again");
});

// Make Alive's real plan and thread list, when this PC has them (pictures only).
const HOME = process.env.USERPROFILE ?? "";
const ALIVE = path.join(HOME, "Desktop", "GitHub", "Make Alive");
const REAL_THREADS = path.join(process.env.APPDATA ?? "", "Tandem", "threads.json");
if (process.env.MAP_SHOTS && fs.existsSync(path.join(ALIVE, "map.json")) && fs.existsSync(REAL_THREADS)) {
  flow("Make Alive's real plan and threads (pictures)", async (app) => {
    const map = JSON.parse(fs.readFileSync(path.join(ALIVE, "map.json"), "utf8"));
    install(app, fs.readFileSync(path.join(ALIVE, map.plan), "utf8"), { ...map, plan: "WEEK.md", status: "map_status.json" });
    if (map.status && fs.existsSync(path.join(ALIVE, map.status))) fs.copyFileSync(path.join(ALIVE, map.status), path.join(app.project("Alpha"), "map_status.json"));
    // The real thread list, moved into Alpha, comes back ended at the next start.
    const alpha = app.project("Alpha");
    const saved = JSON.parse(fs.readFileSync(REAL_THREADS, "utf8"));
    for (const t of saved.threads) {
      if (!/make alive/i.test(t.project ?? t.cwd ?? "")) continue;
      t.project = alpha;
      t.cwd = alpha;
      t.status = t.status === "running" || t.status === "idle" ? "exited" : t.status;
    }
    fs.writeFileSync(path.join(app.dir, "data", "threads.json"), JSON.stringify({ threads: saved.threads.filter((t: any) => t.project === alpha) }));
    await app.reopen();
    await app.until(`document.querySelector(".side")?.textContent.includes("ended")`, "the saved threads are back");
    await open(app);
    await everythingInside(app);
    const shots = process.env.MAP_SHOTS!;
    await app.shot(path.join(shots, "map-make-alive.png"));
    for (const name of ["Zombies", "Animation", "Core mechanics"]) await app.click("div.map .area", name);
    await app.until(`document.querySelectorAll("div.map .area.folded").length >= 3`, "folded");
    await app.shot(path.join(shots, "map-make-alive-folded.png"));
  }, { size: [1920, 1080], toasts: true });
}
