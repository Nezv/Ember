// Turns a conversation's events (Claude Code's stream-json, and Codex's and Gemini's put into the
// same shape by the core) into what the chat shows: what was sent, what was written (live while it
// streams), the steps with their results, questions, the end of each turn; and the state beside
// it: the task list, the work in the background, what it is doing right now.
import { cardOf, notice } from "./dispatch";
import { galleryIn, PASTED, picturesIn, type Gallery, type Shot } from "./pictures";

export interface Tool {
  kind: "tool";
  key: string;
  id: string;
  name: string;
  input: any;
  result?: string;
  error?: boolean;
  /** What a subagent did, under its Task call. */
  steps: Step[];
  pictures?: Shot[];
  gallery?: Gallery;
  /** The Dispatch Card it made. */
  card?: number | null;
  at: number;
}

export interface Ask {
  kind: "ask";
  key: string;
  ask: string;
  tool: string;
  input: any;
  title?: string;
  why?: string;
  /** Answered: what was said; null = taken back. Undefined = it waits. */
  said?: { allow?: boolean; answers?: Record<string, string>; message?: string } | null;
}

export type Item =
  | { kind: "user"; key: string; text: string; pictures: Shot[]; history?: boolean }
  | { kind: "notice"; key: string; head: string; body: string }
  | { kind: "text"; key: string; text: string; live: boolean }
  | { kind: "thinking"; key: string; text: string; live: boolean }
  | Tool
  | Ask
  | { kind: "turn"; key: string; error: boolean; text: string; ms?: number; cost?: number }
  | { kind: "note"; key: string; text: string; mark?: "switch" | "compact" };

/** One step a subagent took, or something it wrote. */
export interface Step {
  name: string;
  summary: string;
}

export interface Task {
  id: string;
  subject: string;
  status: "pending" | "in_progress" | "completed";
  active?: string;
}

export interface Background {
  id: string;
  what?: string;
  kind?: string;
  last?: string;
  summary?: string;
  since: number;
  usage?: { total_tokens: number; tool_uses: number; duration_ms: number };
}

export interface Command {
  name: string;
  about?: string;
  hint?: string;
}

/** What it is doing right now, and since when. */
export interface Now {
  what: string;
  since: number;
}

export class Chat {
  items = $state<Item[]>([]);
  tasks = $state<Task[]>([]);
  background = $state<Background[]>([]);
  commands = $state.raw<Command[]>([]);
  now = $state<Now | null>(null);
  /** Tokens it has thought so far in this stretch. */
  thought = $state(0);
  /** The number of the first event it was given, and of the first there is. */
  from = 0;
  first = 0;
  /** The kept events, to draw them again with earlier ones in front. */
  raw: any[] = [];
  private n = 0;
  private tools = new Map<string, Tool>();
  private asks = new Map<string, Ask>();
  /** Blocks streaming now, by message id, in order. */
  private live = new Map<string, Extract<Item, { kind: "text" | "thinking" }>[]>();
  private currentMsg = "";

  /** The same conversation with earlier events in front of it. */
  withEarlier(from: number, events: any[]): Chat {
    const c = new Chat();
    for (const v of [...events, ...this.raw]) c.feed(v);
    c.from = from;
    c.first = this.first;
    c.tasks = this.tasks;
    c.background = this.background;
    c.commands = this.commands;
    c.now = this.now;
    return c;
  }

  private key() {
    return `i${this.n++}`;
  }

  /** Adds an item and returns the stored (reactive) copy, the one to change later. */
  private add<T extends Item>(i: T): T {
    this.items.push(i);
    return this.items[this.items.length - 1] as T;
  }

  private doing(what: string | null) {
    if (what === null) this.now = null;
    else if (this.now?.what !== what) this.now = { what, since: Date.now() };
  }

  feed(v: any) {
    switch (v?.type) {
      case "window":
        this.from = v.from;
        this.first = v.first;
        return;
      case "stream_event":
        this.stream(v.event);
        return;
      case "tasks":
        this.tasks = v.items ?? [];
        return;
      case "background":
        this.background = v.items ?? [];
        return;
      case "commands":
        this.commands = v.items ?? [];
        return;
      case "thinking_tokens":
        this.thought = v.tokens ?? 0;
        return;
      case "status":
        if (v.what === "requesting") this.doing("Waiting for the model");
        else if (v.what === "compacting") this.doing("Compacting the conversation");
        else if (v.what === "retry") this.doing(`Trying again: ${v.why}${v.attempt ? ` (${v.attempt} of ${v.of})` : ""}`);
        return;
    }
    this.raw.push(v);
    switch (v?.type) {
      case "assistant":
        this.assistant(v.message);
        break;
      case "user":
        this.user(v.message, !!v.history);
        break;
      case "ask": {
        const a = this.add({ kind: "ask", key: this.key(), ask: v.ask, tool: v.tool, input: v.input ?? {}, title: v.title ?? undefined, why: v.why ?? undefined } as Ask);
        this.asks.set(v.ask, a);
        this.doing("Waiting for you");
        break;
      }
      case "answered": {
        const a = this.asks.get(v.ask);
        if (a) a.said = v.said ?? null;
        break;
      }
      case "result":
        this.settleLive();
        this.doing(null);
        this.thought = 0;
        if (v.subtype === "error_during_execution" && !v.result) {
          this.add({ kind: "note", key: this.key(), text: "Stopped." });
          break;
        }
        this.add({ kind: "turn", key: this.key(), error: !!v.is_error, text: v.is_error ? String(v.result ?? v.subtype ?? "error") : "", ms: v.duration_ms, cost: v.total_cost_usd });
        break;
      case "sub": {
        const t = this.tools.get(v.parent);
        if (!t) break;
        for (const s of v.tools ?? []) t.steps.push({ name: String(s.name), summary: String(s.summary ?? "") });
        if (v.text) t.steps.push({ name: "", summary: String(v.text) });
        break;
      }
      case "tandem":
        this.settleLive();
        if (v.kind === "exited") this.doing(null);
        // A session that ended as it should needs no word: the next message starts it again.
        if (v.kind === "exited" && v.text === "The session ended.") break;
        this.add({ kind: "note", key: this.key(), text: String(v.text ?? ""), mark: v.kind === "switch" || v.kind === "compact" ? v.kind : undefined });
        break;
    }
  }

  private stream(ev: any) {
    if (!ev) return;
    if (ev.type === "message_start") {
      this.currentMsg = ev.message?.id ?? "";
      return;
    }
    const kind = ev.content_block?.type;
    if (ev.type === "content_block_start" && (kind === "text" || kind === "thinking")) {
      const item = this.add({ kind, key: this.key(), text: ev.content_block[kind] ?? "", live: true } as Extract<Item, { kind: "text" | "thinking" }>);
      this.live.set(this.currentMsg, [...(this.live.get(this.currentMsg) ?? []), item]);
      this.doing(kind === "text" ? "Writing" : "Thinking");
    } else if (ev.type === "content_block_delta") {
      const d = ev.delta;
      const of = d?.type === "text_delta" ? "text" : d?.type === "thinking_delta" ? "thinking" : "";
      const item = [...(this.live.get(this.currentMsg) ?? [])].reverse().find((i) => i.kind === of && i.live);
      if (item) item.text += d.text ?? d.thinking ?? "";
    }
  }

  private assistant(m: any) {
    const blocks: any[] = Array.isArray(m?.content) ? m.content : [];
    for (const b of blocks) {
      if (b.type === "text" || b.type === "thinking") {
        const text: string = b[b.type] ?? "";
        const item = this.live.get(m.id ?? "")?.find((i) => i.live && i.kind === b.type);
        if (item) {
          item.text = text || item.text;
          item.live = false;
        } else if (text.trim()) {
          this.add({ kind: b.type, key: this.key(), text, live: false });
        }
      } else if (b.type === "tool_use") {
        // Claude Code looking up its own tools: nothing was done.
        if (b.name === "ToolSearch") continue;
        const item = this.add({ kind: "tool", key: this.key(), id: b.id, name: b.name, input: b.input ?? {}, steps: [], at: Date.now() } as Tool);
        this.tools.set(b.id, item);
        const line = toolLine(b.name, b.input);
        this.doing(line.what ? `${line.verb} ${line.what}` : line.verb);
      }
    }
  }

  private user(m: any, history: boolean) {
    const c = m?.content;
    const texts: string[] = [];
    for (const b of typeof c === "string" ? [{ type: "text", text: c }] : Array.isArray(c) ? c : []) {
      if (b.type === "text") {
        // A pasted picture's file line is for the agent; the chat shows the picture.
        if (!String(b.text).startsWith(PASTED)) texts.push(b.text ?? "");
      } else if (b.type === "tool_result") {
        const t = this.tools.get(b.tool_use_id);
        if (!t) continue;
        t.result = resultText(b.content);
        t.error = !!b.is_error;
        t.pictures = picturesIn(b.content);
        // By what they answer: the tools had other names in older chats.
        if (!t.error && t.name.endsWith("__show_images")) t.gallery = galleryIn(t.result);
        if (!t.error && /__(start_threads|propose_workers)$/.test(t.name)) t.card = cardOf(t.result);
      }
    }
    const text = texts.join("\n").trim();
    if (this.local(text)) return;
    const told = notice(text);
    if (told) {
      this.add({ kind: "notice", key: this.key(), ...told });
      return;
    }
    const pictures = Array.isArray(c) ? picturesIn(c) : [];
    if (text || pictures.length) this.add({ kind: "user", key: this.key(), text, pictures, history });
  }

  /** Claude Code's own lines (a slash command, a model switch): a note, or nothing. */
  private local(text: string): boolean {
    if (!text.startsWith("<")) return false;
    const out = /^<local-command-(?:stdout|stderr)>([\s\S]*?)<\/local-command-(?:stdout|stderr)>/.exec(text);
    if (out) {
      if (out[1].trim()) this.add({ kind: "note", key: this.key(), text: out[1].trim() });
      return true;
    }
    return /^<(command-name|command-message|local-command-caveat|system-reminder|task-notification)>/.test(text);
  }

  /** A turn ended or the process went away: nothing is streaming any more. */
  private settleLive() {
    for (const list of this.live.values()) for (const i of list) i.live = false;
    this.live.clear();
  }
}

function resultText(c: any): string {
  if (typeof c === "string") return c;
  if (Array.isArray(c))
    return c
      .map((b) => (b.type === "text" ? b.text : b.type === "image" ? "[image]" : ""))
      .filter(Boolean)
      .join("\n");
  return "";
}

const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;

/** What a step did, the way a person says it: "Read parser.rs", "Ran npm test". */
export function toolLine(name: string, input: any): { verb: string; what: string } {
  const i = input ?? {};
  const s = (k: string) => (typeof i[k] === "string" ? (i[k] as string).split("\n")[0] : "");
  const file = s("file_path") ? base(s("file_path")) : s("notebook_path") ? base(s("notebook_path")) : "";
  switch (name) {
    case "Bash":
    case "PowerShell":
      // Its own words for a command say it better than the command.
      return s("description") ? { verb: s("description"), what: "" } : { verb: "Run", what: s("command") };
    case "Read":
      return { verb: "Read", what: file || base(s("path")) };
    case "Write":
      return { verb: "Write", what: file };
    case "Edit":
    case "NotebookEdit":
      return { verb: "Edit", what: file || s("path") };
    case "Grep":
    case "Glob":
      return { verb: "Search", what: s("pattern") || s("query") || s("path") };
    case "WebSearch":
      return { verb: "Search the web", what: s("query") };
    case "WebFetch":
      return { verb: "Open", what: s("url") };
    case "Task":
    case "Agent":
      return { verb: s("subagent_type") || "Subagent", what: s("description") };
    case "Skill":
      return { verb: "Use the skill", what: s("skill") };
    case "TaskCreate":
      return { verb: "Plan", what: s("subject") };
    case "TaskUpdate":
      return { verb: i.status === "completed" ? "Finish a task" : i.status === "in_progress" ? "Start a task" : "Change a task", what: s("subject") };
    case "TodoWrite":
      return { verb: "Plan", what: `${(i.todos ?? []).length} steps` };
  }
  const short = name.split("__").pop() ?? name;
  const words = short.replace(/[_-]+/g, " ");
  return { verb: words[0].toUpperCase() + words.slice(1), what: s("description") || s("query") || s("title") || s("path") || s("prompt") };
}

/** A run of steps in a few words: "Read 3 files, ran 2 commands, edited 1 file". */
export function stepsLine(tools: Tool[]): string {
  const counts = new Map<string, number>();
  const kind = (n: string) => {
    if (["Bash", "PowerShell"].includes(n)) return "ran|command";
    if (n === "Read") return "read|file";
    if (["Edit", "Write", "NotebookEdit"].includes(n)) return "edited|file";
    if (["Grep", "Glob", "WebSearch", "WebFetch"].includes(n)) return "searched|time";
    if (["Task", "Agent"].includes(n)) return "used|subagent";
    if (/^(Task|Todo)/.test(n)) return "";
    return "used|tool";
  };
  for (const t of tools) {
    const k = kind(t.name);
    if (k) counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  const parts = [...counts].map(([k, n]) => {
    const [verb, what] = k.split("|");
    return `${verb} ${n} ${what}${n === 1 ? "" : "s"}`;
  });
  const said = parts.join(", ") || "updated its plan";
  return said[0].toUpperCase() + said.slice(1);
}
