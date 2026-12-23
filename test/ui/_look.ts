// A look at the window in its main states (pictures only; not a test): node test/ui/_look.ts <folder> [light|dark] [desk|phone]
import { App, edge } from "./driver.ts";
const [, , out, theme = "light", where = "desk"] = process.argv;
const e = await edge();
const desk = await App.open(e, { storage: { theme } });
const phone = where === "phone";
const app = phone ? await desk.phone({ storage: { theme } }) : desk;
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
let n = 0;
const shot = async (name: string) => { await wait(400); await app.shot(`${out}/${String(++n).padStart(2, "0")}-${name}.png`); };
try {
  await shot("home");
  if (phone) await app.tab("orchestrator");
  await app.click('[data-control="model"]'); await shot("model-menu"); await app.press("Escape");
  await app.click('[data-control="context"]'); await shot("context"); await app.press("Escape");
  await app.list(); await app.click(".side .project, .head .project"); await shot("projects-menu"); await app.press("Escape");
  await app.click(".side .new, .fab"); await shot("new-thread");
  await app.say("Fix the lamp in the northern street. make a plan"); await wait(900); await shot("working");
  await app.newThread({ text: "ask me which colour the lamp gets" }); await wait(500); await shot("ask");
  await app.newThread({ text: "Please fill the context" }); await wait(700); await shot("resume");
  if (phone) { await app.list(); await shot("threads"); }
  await app.tab("orchestrator"); await app.say("Please propose workers for the parser"); await wait(900); await shot("card");
  await app.click(".run"); await wait(500); await shot("evaluate-open"); await wait(4500); await shot("evaluate-ready");
  await app.click(".batch .more"); await shot("evaluate-more"); await app.press("Escape");
  await app.click(".batch .go"); await wait(5000); await app.click('.sheet .tool[title="Close"]'); await shot("card-running");
  await app.tab("evaluator"); await wait(300); await shot("evaluator");
  if (phone) {
    await app.click('.bottom [data-page="reports"]'); await wait(300); await shot("reports");
    await app.click('.bottom [data-page="usage"]'); await wait(500); await shot("quotas");
  } else { await app.click('.head [data-side="reports"]'); await wait(300); await shot("reports"); }
  await app.click(".head .gear, .side .gear"); await wait(300); await shot("accounts");
} catch (err) { console.log("FAILED", err); await shot("failed"); }
console.log("problems", app.problems, await app.toasts());
if (phone) await app.close();
await desk.close(); await e.close();
