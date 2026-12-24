// Drives Shell's built window in headless Edge (no window on screen), with Ember installed as its
// package and its real core (core/examples/ui_harness.rs, with the fake claude): what a person does, with the mouse and the
// keys, through the DevTools protocol. `npm run test:ui` builds what it needs first.
//
// One Edge per test file (`edge()`); every test opens the app fresh (`open()`): its own scratch
// folder (projects, accounts, Ember's data), its own server and its own browser profile.
import { spawn, type ChildProcess } from "node:child_process";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const here = path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));
const ember = path.resolve(here, "..", "..");
const examples = path.join(ember, "core", "target", "debug", "examples");
export const HARNESS = path.join(examples, "ui_harness.exe");
export const FAKE = path.join(examples, "fake_claude.exe");
export const DIST = path.resolve(ember, "..", "..", "Shell", "dist");
/** Where `npm run test:ui` puts the build of Ember it tests (never the project's builds). */
export const BUILD = path.join(ember, "core", "target", "ui-package");
const EDGE = process.env.EDGE ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
export const WIDTH = 1400;
export const HEIGHT = 900;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** How many times longer than usual to wait before giving up: for a PC that other work keeps busy (`EMBER_PATIENCE=4`). */
const PATIENCE = Number(process.env.EMBER_PATIENCE) || 1;

// ---------------------------------------------------------------------------------------------
// The DevTools protocol, over one WebSocket, sessions flattened.

class Cdp {
  private id = 0;
  private waiting = new Map<number, { ok: (v: any) => void; no: (e: Error) => void }>();
  private handlers: ((m: any) => void)[] = [];
  private ws: WebSocket;
  constructor(ws: WebSocket) {
    this.ws = ws;
    ws.addEventListener("message", (e) => {
      const m = JSON.parse(String(e.data));
      if (m.id !== undefined) {
        const w = this.waiting.get(m.id);
        this.waiting.delete(m.id);
        if (m.error) w?.no(new Error(`${m.error.message} ${m.error.data ?? ""}`));
        else w?.ok(m.result);
      } else for (const h of this.handlers) h(m);
    });
  }
  send(method: string, params: object = {}, sessionId?: string): Promise<any> {
    const id = ++this.id;
    return new Promise((ok, no) => {
      // A page held by something (a blocking dialog, a busy script) answers nothing: fail, don't hang.
      const timer = setTimeout(() => (this.waiting.delete(id), no(new Error(`the browser did not answer ${method} in 20 s`))), 20000 * PATIENCE);
      this.waiting.set(id, { ok: (v) => (clearTimeout(timer), ok(v)), no: (e) => (clearTimeout(timer), no(e)) });
      this.ws.send(JSON.stringify({ id, method, params, sessionId }));
    });
  }
  on(h: (m: any) => void) {
    this.handlers.push(h);
  }
  close() {
    this.ws.close();
  }
}

export interface Edge {
  cdp: Cdp;
  close(): Promise<void>;
}

/** Headless Edge with its own profile, its DevTools on this PC only. */
export async function edge(): Promise<Edge> {
  for (const f of [HARNESS, FAKE, path.join(DIST, "index.html"), BUILD]) {
    if (!fs.existsSync(f)) throw new Error(`${f} is missing: run npm run test:ui (it builds the window and the harness first)`);
  }
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "ember-ui-edge-"));
  const proc = spawn(EDGE, ["--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--remote-debugging-address=127.0.0.1", "--remote-debugging-port=0", `--user-data-dir=${profile}`, `--window-size=${WIDTH},${HEIGHT}`, "about:blank"], { stdio: "ignore" });
  let port = "";
  for (let i = 0; i < 100 * PATIENCE && !port; i++) {
    await sleep(100);
    try {
      port = fs.readFileSync(path.join(profile, "DevToolsActivePort"), "utf8").split(/\r?\n/)[0];
    } catch {}
  }
  if (!port) throw new Error("Edge did not start");
  const v = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
  const ws = new WebSocket(v.webSocketDebuggerUrl);
  await new Promise((r, j) => (ws.addEventListener("open", r), ws.addEventListener("error", j)));
  const cdp = new Cdp(ws);
  return {
    cdp,
    async close() {
      await cdp.send("Browser.close").catch(() => {});
      cdp.close();
      await new Promise((r) => (proc.exitCode !== null ? r(null) : proc.once("exit", r)));
      // Edge may hold its profile a moment longer than it lives: it is only a temporary folder.
      try {
        fs.rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 300 });
      } catch {}
    },
  };
}

/**
 * One Edge for the file; `flow(name, body)` is a test with a freshly installed app, which fails on
 * any error the page throws or logs, or shows as a toast (unless `toasts: true`).
 */
export function workflows() {
  let e: Edge;
  before(async () => (e = await edge()));
  after(async () => e.close());
  return function flow(name: string, body: (app: App) => Promise<void>, opts: { storage?: Record<string, unknown>; toasts?: boolean; size?: [number, number] } = {}) {
    test(name, { timeout: 90000 * PATIENCE }, async () => {
      const app = await App.open(e, opts);
      try {
        await body(app);
        assert.deepEqual(app.problems, [], "the page threw or logged an error");
        if (!opts.toasts) assert.deepEqual(await app.toasts(), [], "the window showed an error");
      } finally {
        await app.close();
      }
    });
  };
}

// ---------------------------------------------------------------------------------------------
// The harness: Ember's core behind the window.

interface Server {
  proc: ChildProcess;
  port: number;
  /** The same app as another device gets it (Shell's remote.rs), and the key of a paired one. */
  remote: { port: number; key: string };
}

async function serve(dir: string, port = 0): Promise<Server> {
  const proc = spawn(HARNESS, ["--dist", DIST, "--build", BUILD, "--fake", FAKE, "--dir", dir, "--port", String(port), "--remote"], { stdio: ["ignore", "pipe", "pipe"] });
  let out = "";
  let err = "";
  proc.stderr!.on("data", (d) => (err += d));
  const line = await new Promise<string>((ok, no) => {
    proc.stdout!.on("data", (d) => {
      out += d;
      const i = out.indexOf("\n");
      if (i >= 0) ok(out.slice(0, i));
    });
    proc.once("exit", (code) => no(new Error(`the harness ended (${code}): ${err}`)));
    setTimeout(() => no(new Error(`the harness did not start in ${20 * PATIENCE} s: ${err}`)), 20000 * PATIENCE);
  });
  const said = JSON.parse(line);
  return { proc, port: said.port, remote: said.remote };
}

// ---------------------------------------------------------------------------------------------
// The app, as a person uses it.

const KEYS: Record<string, [string, number, string?]> = {
  Enter: ["Enter", 13, "\r"],
  Escape: ["Escape", 27],
  Tab: ["Tab", 9],
  Backspace: ["Backspace", 8],
  ArrowDown: ["ArrowDown", 40],
  ArrowUp: ["ArrowUp", 38],
};

export interface Thread {
  id: number;
  number: number;
  title: string;
  account: string;
  item: string | null;
  role: string;
  provider: string;
  model: string | null;
  effort: string | null;
  access: string;
  busy: boolean;
  status: string;
  archived: boolean;
  project: string;
  cwd: string;
}

export interface Launch {
  configDir: string;
  session: string;
  resume: boolean;
  cwd: string;
  args: string[];
}

export class App {
  /** Errors the page threw or logged, and the toasts it showed: a test ends with none unless it expects them. */
  problems: string[] = [];
  private sessionId = "";
  private contextId = "";
  private server!: Server;
  private e: Edge;
  /** A phone beside the desktop: the same app, its window over the remote. */
  private far = false;
  readonly dir: string;
  private constructor(e: Edge, dir: string) {
    this.e = e;
    this.dir = dir;
  }

  /** The projects of the fixture. */
  project(name: "Alpha" | "Beta" | "Loose"): string {
    return path.join(this.dir, "projects", name);
  }

  static async open(e: Edge, opts: { storage?: Record<string, unknown>; size?: [number, number] } = {}): Promise<App> {
    const app = new App(e, fs.mkdtempSync(path.join(os.tmpdir(), "ember-ui-")));
    app.server = await serve(app.dir);
    await app.page(opts);
    return app;
  }

  /** The same app on a paired phone, beside this window. */
  async phone(opts: { storage?: Record<string, unknown> } = {}): Promise<App> {
    const p = new App(this.e, this.dir);
    p.server = this.server;
    p.far = true;
    await p.page(opts);
    return p;
  }

  private async page(opts: { storage?: Record<string, unknown>; size?: [number, number] }) {
    const app = this;
    const e = this.e;
    const { browserContextId } = await e.cdp.send("Target.createBrowserContext");
    app.contextId = browserContextId;
    const { targetId } = await e.cdp.send("Target.createTarget", { url: "about:blank", browserContextId });
    const { sessionId } = await e.cdp.send("Target.attachToTarget", { targetId, flatten: true });
    app.sessionId = sessionId;
    e.cdp.on((m) => {
      if (m.sessionId !== app.sessionId) return;
      if (m.method === "Runtime.exceptionThrown") app.problems.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
      if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") app.problems.push(m.params.args.map((a: any) => a.value ?? a.description).join(" "));
    });
    await app.send("Runtime.enable");
    await app.send("Page.enable");
    if (app.far) {
      // The test phone's own measures (Redmi Note 12), fingers and all.
      await app.send("Emulation.setDeviceMetricsOverride", { width: 393, height: 830, deviceScaleFactor: 2, mobile: true });
      await app.send("Emulation.setTouchEmulationEnabled", { enabled: true });
      await app.send("Network.setCookie", { name: "workstation", value: app.server.remote.key, url: `http://127.0.0.1:${app.server.remote.port}/`, httpOnly: true, sameSite: "Strict" });
    } else await app.send("Emulation.setDeviceMetricsOverride", { width: opts.size?.[0] ?? WIDTH, height: opts.size?.[1] ?? HEIGHT, deviceScaleFactor: 1, mobile: false });
    if (opts.storage) {
      const set = Object.entries(opts.storage).map(([k, v]) => `localStorage.setItem(${JSON.stringify(k)}, ${JSON.stringify(JSON.stringify(v))});`).join("");
      await app.send("Page.addScriptToEvaluateOnNewDocument", { source: `if (!sessionStorage.seeded) { ${set} sessionStorage.seeded = 1; }` });
    }
    await app.load();
  }

  private send(method: string, params: object = {}) {
    return this.e.cdp.send(method, params, this.sessionId);
  }

  /** A picture of the window, as a PNG file. */
  async shot(file: string) {
    const r = await this.send("Page.captureScreenshot", { format: "png" });
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, Buffer.from(r.data, "base64"));
  }

  private async load() {
    await this.send("Page.navigate", { url: `http://127.0.0.1:${this.far ? this.server.remote.port : this.server.port}/` });
    await this.until(`!!document.querySelector(".bottom button, .side .foot") && !!document.querySelector(".composer textarea, .page .scroll")`, "the window is ready");
    await this.watchToasts();
  }

  private async watchToasts() {
    await this.js(`(() => {
      if (window.__toasts) return;
      window.__toasts = [];
      for (const k of ["mousedown", "click"]) addEventListener(k, (e) => (window.__pressed = \`\${window.__pressed ?? ""} \${k}:\${e.target.outerHTML.slice(0, 90)}@\${e.clientX},\${e.clientY}\`.slice(-420)), true);
      new MutationObserver(() => {
        const t = document.querySelector(".toast");
        if (t && window.__toasts[window.__toasts.length - 1] !== t.textContent) window.__toasts.push(t.textContent);
      }).observe(document.body, { childList: true, subtree: true, characterData: true });
    })()`);
  }

  /** The error toasts shown so far; taking them clears the list. */
  async toasts(): Promise<string[]> {
    return this.js(`window.__toasts.splice(0)`);
  }

  async close() {
    if (this.far) return void (await this.e.cdp.send("Target.disposeBrowserContext", { browserContextId: this.contextId }).catch(() => {}));
    await this.quit().catch(() => {});
    await this.e.cdp.send("Target.disposeBrowserContext", { browserContextId: this.contextId }).catch(() => {});
    // A program that is just ending holds its folder a moment longer; one that stays is a fault.
    for (let i = 0; ; i++) {
      try {
        return fs.rmSync(this.dir, { recursive: true, force: true });
      } catch (e) {
        if (i === 40) throw new Error(`something the app started still holds its folder 8 s after it closed: ${e}`);
        await sleep(200);
      }
    }
  }

  private async quit() {
    const p = this.server.proc;
    if (p.exitCode !== null) return;
    const gone = new Promise((r) => p.once("exit", r));
    await fetch(this.url("/quit"), { method: "POST", signal: AbortSignal.timeout(3000) }).catch(() => {});
    await Promise.race([gone, sleep(3000)]);
    if (p.exitCode === null) p.kill();
  }

  /** Closes the app (as Shell does: the threads end, the list stays saved) and opens it again. */
  async reopen() {
    const port = this.server.port;
    await this.quit();
    this.server = await serve(this.dir, port);
    await this.load();
  }

  private url(p: string) {
    return `http://127.0.0.1:${this.server.port}${p}`;
  }

  // What the core holds.
  private async state(): Promise<any> {
    return (await fetch(this.url("/state"), { signal: AbortSignal.timeout(10000) })).json();
  }
  async threads(): Promise<Thread[]> {
    return (await this.state()).modules.ember.threads;
  }
  async thread(title: string | RegExp): Promise<Thread> {
    const list = await this.threads();
    const t = list.find((t) => (typeof title === "string" ? t.title === title : title.test(t.title)));
    if (!t) throw new Error(`no thread ${title} in ${list.map((t) => t.title).join(", ")}`);
    return t;
  }
  async settings(): Promise<any> {
    return (await this.state()).settings;
  }
  async launches(): Promise<Launch[]> {
    const file = path.join(this.dir, "launches.jsonl");
    const lines = fs.existsSync(file) ? fs.readFileSync(file, "utf8").split("\n") : [];
    // A line being written is read next time.
    return lines.slice(0, -1).filter(Boolean).map((l) => JSON.parse(l));
  }
  /** The nth launch of claude (from 1), once it has started. */
  async launch(n: number): Promise<Launch> {
    return (await this.untilCore(() => this.launches(), (l) => l.length >= n, `launch ${n}`))[n - 1];
  }
  /** The next answers of the folder picker (a path) and of a yes/no question ("Yes" or "No"). */
  async answer(a: { open?: string; message?: string }) {
    await fetch(this.url("/dialog"), { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(a) });
  }
  async asked(): Promise<any[]> {
    return (await fetch(this.url("/asked"), { signal: AbortSignal.timeout(10000) })).json();
  }
  read(file: string): string {
    return fs.readFileSync(file, "utf8");
  }

  // The page.
  async js<T = any>(expression: string): Promise<T> {
    const r = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`${expression}: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
    return r.result.value;
  }

  /** Waits until `expression` is true in the page. */
  async until(expression: string, what = expression, ms = 8000) {
    ms *= PATIENCE;
    const end = Date.now() + ms;
    let last: unknown;
    while (Date.now() < end) {
      try {
        if ((last = await this.js(`!!(${expression})`))) return;
      } catch (e) {
        last = e;
      }
      await sleep(40);
    }
    throw new Error(`waited ${ms} ms for: ${what} (last: ${last})`);
  }

  /** Waits until `check` holds for what the core says. */
  async untilCore<T>(get: () => Promise<T>, check: (v: T) => boolean, what: string, ms = 8000): Promise<T> {
    ms *= PATIENCE;
    const end = Date.now() + ms;
    let v = await get();
    while (!check(v)) {
      if (Date.now() > end) throw new Error(`waited ${ms} ms for: ${what} (last: ${JSON.stringify(v)})`);
      await sleep(50);
      v = await get();
    }
    return v;
  }

  /** The element: a CSS selector, and optionally the text it must contain. Marks it for a click. */
  private async find(sel: string, text?: string): Promise<string> {
    const mark = `m${Math.random().toString(36).slice(2)}`;
    const q = JSON.stringify(sel);
    const t = JSON.stringify(text ?? null);
    const end = Date.now() + 4000;
    for (;;) {
      const ok = await this.js(`(() => {
        const el = [...document.querySelectorAll(${q})].find((e) => ${t} === null || e.textContent.replace(/\\s+/g, " ").includes(${t}));
        if (!el) return false;
        const r = el.getBoundingClientRect();
        if (!r.height) return false;
        el.setAttribute("data-drive", ${JSON.stringify(mark)});
        return true;
      })()`);
      if (ok) return `[data-drive="${mark}"]`;
      if (Date.now() > end) {
        // FAIL_SHOTS=<folder>: what the window looked like, and what the last press landed on.
        if (process.env.FAIL_SHOTS) await this.shot(path.join(process.env.FAIL_SHOTS, `${Date.now()}.png`));
        throw new Error(`nothing to click: ${sel}${text ? ` with "${text}"` : ""} (last pressed: ${await this.js("window.__pressed")})`);
      }
      await sleep(40);
    }
  }

  private async centre(sel: string): Promise<{ x: number; y: number }> {
    return this.js(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); el.scrollIntoView({ block: "nearest" }); const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  }

  private async mouse(type: string, x: number, y: number, button = "left", clickCount = 1, buttons = 0) {
    await this.send("Input.dispatchMouseEvent", { type, x, y, button, clickCount, buttons });
  }

  async click(sel: string, text?: string, opts: { button?: "left" | "right"; count?: number } = {}) {
    const { x, y } = await this.centre(await this.find(sel, text));
    const button = opts.button ?? "left";
    const pressed = button === "left" ? 1 : 2;
    await this.mouse("mouseMoved", x, y, "none");
    for (let c = 1; c <= (opts.count ?? 1); c++) {
      await this.mouse("mousePressed", x, y, button, c, pressed);
      await this.mouse("mouseReleased", x, y, button, c);
    }
  }

  async rightClick(sel: string, text?: string) {
    await this.click(sel, text, { button: "right" });
  }

  async doubleClick(sel: string, text?: string) {
    await this.click(sel, text, { count: 2 });
  }

  /** Drags an element sideways by `dx` pixels. */
  async drag(sel: string, dx: number) {
    const { x, y } = await this.centre(await this.find(sel));
    await this.mouse("mouseMoved", x, y, "none");
    await this.mouse("mousePressed", x, y, "left", 1, 1);
    for (let i = 1; i <= 6; i++) await this.mouse("mouseMoved", x + (dx * i) / 6, y, "left", 0, 1);
    await this.mouse("mouseReleased", x + dx, y, "left", 1);
  }

  /** Types into what has the focus. */
  async type(text: string) {
    await this.send("Input.insertText", { text });
  }

  /** A key, with Ctrl or Shift held: "Enter", "Escape", "Ctrl+N", "Ctrl+Shift+Tab". */
  async press(combo: string) {
    const parts = combo.split("+");
    const key = parts.pop()!;
    const mods = (parts.includes("Alt") ? 1 : 0) | (parts.includes("Ctrl") ? 2 : 0) | (parts.includes("Shift") ? 8 : 0);
    const [k, code, text] = KEYS[key] ?? [key.length === 1 ? key.toLowerCase() : key, key.toUpperCase().charCodeAt(0)];
    const keyCode = key.length === 1 && /[0-9]/.test(key) ? `Digit${key}` : key.length === 1 ? `Key${key.toUpperCase()}` : k;
    const base = { key: k, code: keyCode, windowsVirtualKeyCode: code, nativeVirtualKeyCode: code, modifiers: mods };
    await this.send("Input.dispatchKeyEvent", { type: text && !mods ? "keyDown" : "rawKeyDown", ...base, text: mods ? undefined : text });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  }

  /**
   * A key the browser keeps for itself when it comes from the keyboard (Ctrl+Tab, Ctrl+W, Ctrl+N
   * work the browser's tabs and windows): sent to the page as the event the app would get in Shell's window.
   */
  async pressInPage(combo: string) {
    const parts = combo.split("+");
    const key = parts.pop()!;
    await this.js(`document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, ctrlKey: ${parts.includes("Ctrl")}, shiftKey: ${parts.includes("Shift")}, bubbles: true, cancelable: true }))`);
  }

  /** Clicks a field, clears it and types. */
  async fill(sel: string, text: string) {
    await this.click(sel);
    await this.js(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); el.focus(); el.select?.(); })()`);
    await this.press("Ctrl+A");
    await this.press("Backspace");
    await this.type(text);
  }

  async text(sel: string): Promise<string> {
    return this.js(`(document.querySelector(${JSON.stringify(sel)})?.textContent ?? "").replace(/\\s+/g, " ").trim()`);
  }

  async texts(sel: string): Promise<string[]> {
    return this.js(`[...document.querySelectorAll(${JSON.stringify(sel)})].map((e) => e.textContent.replace(/\\s+/g, " ").trim())`);
  }

  async count(sel: string): Promise<number> {
    return this.js(`document.querySelectorAll(${JSON.stringify(sel)}).length`);
  }

  async width(sel: string): Promise<number> {
    return this.js(`Math.round(document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect().width)`);
  }

  async style(sel: string, prop: string): Promise<string> {
    return this.js(`getComputedStyle(document.querySelector(${JSON.stringify(sel)})).${prop}`);
  }

  /** The sidebar's rows, as shown: the thread titles. */
  async rows(): Promise<string[]> {
    return this.js(`[...document.querySelectorAll(".threads .row .name")].map((e) => e.textContent.trim())`);
  }

  /** The thread shown in the page (its header's name). */
  async shown(): Promise<string> {
    return this.text(".head .title");
  }

  // Workflows used by many tests.

  /** Shows the threads: a phone's first page; on the desktop they are always beside the page. */
  async list() {
    if (await this.count("aside.side")) return;
    while (await this.count(".head .back")) await this.click(".head .back");
    await this.click('.bottom [data-page="chats"]');
  }

  /** The Orchestrator or the Evaluator, from anywhere: a row of the list, or a phone's own page. */
  async tab(id: "orchestrator" | "evaluator") {
    await this.list();
    if (id === "evaluator" && !(await this.count("aside.side"))) return this.click('.bottom [data-page="evaluator"]');
    await this.click(`[data-seat-row="${id}"]`);
  }

  /** Picks one of the message box's choices: `choose("model", "sonnet")`. With little room they are all behind the model. */
  async choose(what: "model" | "effort" | "account" | "access" | "context", id: string) {
    await this.click((await this.count(`[data-control="${what}"]`)) ? `[data-control="${what}"]` : '[data-control="model"]');
    await this.click(`.menu [data-${what}="${id}"]`);
    if (await this.count(".menu")) await this.press("Escape");
    await this.until(`!document.querySelector(".menu")`, "the choices closed");
  }

  /** Writes in the message box of the chat shown and sends it. */
  async say(text: string) {
    await this.click(".composer textarea");
    await this.type(text);
    await this.click(".composer .send:not(:disabled)");
  }

  /** A new chat with its first message, on an account when one is named. */
  async newThread(o: { text: string; account?: "main" | "sub" }): Promise<Thread> {
    const before = Math.max(0, ...(await this.threads()).map((t) => t.id));
    await this.list();
    await this.click(".side .new, .fab");
    await this.until(`document.querySelector(".new-thread")`, "the New Thread page");
    if (o.account) await this.choose("account", o.account);
    await this.say(o.text);
    const list = await this.untilCore(() => this.threads(), (l) => l.some((t) => t.id > before), "the new thread");
    const t = list.reduce((a, b) => (b.id > a.id ? b : a));
    await this.until(`document.querySelector(".chat[data-thread='${t.id}'][data-loaded='true']")`, `${t.title} shown`);
    return t;
  }

  /** The thread by its title, once it is in this state. */
  async when(title: string | RegExp, status: string): Promise<Thread> {
    return this.untilCore(() => this.thread(title), (t) => t.status === status, `${title} is ${status}`);
  }

  /** Opens the thread's ⋮ menu from the header and picks an entry. */
  async menu(entry: string) {
    await this.click('.head [title="More"]');
    await this.click(".menu button", entry);
  }

  /** Picks a project in the left pane's menu. */
  async switchTo(name: string) {
    await this.click(".side .project");
    await this.click(".menu.projects button", name);
    await this.until(`document.querySelector(".side .project .name").textContent === ${JSON.stringify(name)}`, `the project ${name}`);
  }
}
