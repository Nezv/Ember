// A look at the window in its main states (pictures only; not a test): node test/ui/_look.ts <folder> [light|dark] [desk|phone]
import { App, edge } from "./driver.ts";
const [, , out, theme = "light", where = "desk"] = process.argv;
const e = await edge();
const desk = await App.open(e, { storage: { theme } });
const phone = where === "phone";
const app = phone ? await desk.phone({ storage: { theme } }) : desk;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const list = async () => { if (phone && !(await app.count(".drawer.open"))) { await app.click(".head .list"); await wait(260); } };
const say = async (t: string) => { await app.click(".composer textarea"); await app.type(t); await app.click(".composer .send"); };
let n = 0;
const shot = async (name: string) => { await wait(400); await app.shot(`${out}/${String(++n).padStart(2, "0")}-${name}.png`); };
try {
  await shot("new");
  await app.click('[data-control="model"]'); await shot("model-menu"); await app.click('.tabs [data-provider="codex"]'); await shot("model-codex"); await app.press("Escape");
  await app.click('[data-control="account"]'); await shot("account-menu"); await app.press("Escape");
  await say("Fix the lamp in the northern street. It flickers at night. make a plan"); await wait(900); await shot("working");
  await list(); await app.click(".side .nav .new"); await say("ask me which colour the lamp gets"); await wait(700); await shot("ask");
  await list(); await shot("list"); await app.click(".side .row", "Orchestrator"); await say("Please propose workers for the parser"); await wait(900); await shot("card");
  await app.click(".run"); await wait(4500); await shot("card-running");
  await app.click('.head .tool[title="Usage"]'); await shot("usage"); if (phone) await app.click('aside.right .tool[title="Close"]');
  await app.click('.head .tool[title="More"]'); await app.click(".menu button", "What was sent"); await wait(600); await shot("sent"); await app.press("Escape");
  await list(); await app.click('.side .tool[title="Settings"]'); await wait(400); await shot("settings"); await app.press("Escape");
  await list(); await app.click(".side .nav .map"); await shot("map");
  await list(); await app.click(".side .nav .reports"); await wait(300); await shot("reports");
} catch (err) { console.log("FAILED", err); await shot("failed"); }
console.log("problems", app.problems, await app.toasts());
if (phone) await app.close();
await desk.close(); await e.close();
