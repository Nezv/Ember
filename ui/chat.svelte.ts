// Turns the CLI's stream-json events into the chat's items: what was sent, what Claude wrote
// (live while it streams), its tool calls with their results, the end of each turn, and the
// pictures among them.
import { galleryIn, PASTED, picturesIn, type Gallery, type Shot } from "./pictures";

export type Item =
  | { kind: "user"; key: string; text: string; pictures: Shot[]; history?: boolean }
  | { kind: "text"; key: string; text: string; live: boolean }
  | { kind: "thinking"; key: string; text: string }
  | { kind: "tool"; key: string; id: string; name: string; input: any; result?: string; error?: boolean; steps: Step[]; pictures?: Shot[]; gallery?: Gallery }
  | { kind: "turn"; key: string; error: boolean; text: string; ms?: number; cost?: number }
  | { kind: "note"; key: string; text: string };

/** One step a subagent took, shown under its Task call. */
export interface Step {
  name: string;
  summary: string;
}

export interface Todo {
  content: string;
  status: "pending" | "in_progress" | "completed";
  activeForm?: string;
}

export class Chat {
  items = $state<Item[]>([]);
  model = $state("");
  /** The latest to-do list Claude wrote (TodoWrite). */
  todos = $state<Todo[]>([]);
  private n = 0;
  private tools = new Map<string, Extract<Item, { kind: "tool" }>>();
  /** Text blocks streaming now, by message id, in order. */
  private live = new Map<string, Extract<Item, { kind: "text" }>[]>();
  private currentMsg = "";

  private key() {
    return `i${this.n++}`;
  }

  /** Adds an item and returns the stored (reactive) copy, the one to change later. */
  private add<T extends Item>(i: T): T {
    this.items.push(i);
    return this.items[this.items.length - 1] as T;
  }

  feed(v: any) {
    switch (v?.type) {
      case "system":
        if (v.subtype === "init" && v.model) this.model = v.model;
        break;
      case "stream_event":
        this.stream(v.event);
        break;
      case "assistant":
        this.assistant(v.message);
        break;
      case "user":
        this.user(v.message, !!v.history);
        break;
      case "result":
        this.settleLive();
        if (v.subtype === "error_during_execution" && !v.result) {
          // Stopped by the person (an interrupt).
          this.add({ kind: "note", key: this.key(), text: "Stopped." });
          break;
        }
        this.add({
          kind: "turn",
          key: this.key(),
          error: !!v.is_error,
          text: v.is_error ? String(v.result ?? v.subtype ?? "error") : "",
          ms: v.duration_ms,
          cost: v.total_cost_usd,
        });
        break;
      case "sub": {
        const t = this.tools.get(v.parent);
        if (t) for (const s of v.tools ?? []) t.steps.push({ name: String(s.name), summary: String(s.summary ?? "") });
        break;
      }
      case "tandem":
        this.settleLive();
        this.add({ kind: "note", key: this.key(), text: String(v.text ?? "") });
        break;
    }
  }

  private stream(ev: any) {
    if (!ev) return;
    if (ev.type === "message_start") {
      this.currentMsg = ev.message?.id ?? "";
    } else if (ev.type === "content_block_start" && ev.content_block?.type === "text") {
      const item = this.add({ kind: "text" as const, key: this.key(), text: ev.content_block.text ?? "", live: true });
      const list = this.live.get(this.currentMsg) ?? [];
      list.push(item);
      this.live.set(this.currentMsg, list);
    } else if (ev.type === "content_block_delta" && ev.delta?.type === "text_delta") {
      const list = this.live.get(this.currentMsg);
      const item = list?.[list.length - 1];
      if (item) item.text += ev.delta.text ?? "";
    }
  }

  private assistant(m: any) {
    const blocks: any[] = Array.isArray(m?.content) ? m.content : [];
    for (const b of blocks) {
      if (b.type === "text") {
        const list = this.live.get(m.id ?? "");
        const item = list?.find((i) => i.live);
        if (item) {
          item.text = b.text;
          item.live = false;
        } else if (b.text?.trim()) {
          this.add({ kind: "text" as const, key: this.key(), text: b.text, live: false });
        }
      } else if (b.type === "tool_use") {
        const item = this.add({ kind: "tool", key: this.key(), id: b.id, name: b.name, input: b.input ?? {}, steps: [] } as Extract<Item, { kind: "tool" }>);
        if (b.name === "TodoWrite" && Array.isArray(b.input?.todos)) this.todos = b.input.todos;
        this.tools.set(b.id, item);
      } else if (b.type === "thinking" && b.thinking?.trim()) {
        this.add({ kind: "thinking", key: this.key(), text: b.thinking });
      }
    }
  }

  private user(m: any, history: boolean) {
    const c = m?.content;
    if (typeof c === "string") {
      if (this.local(c.trim())) return;
      if (c.trim()) this.add({ kind: "user", key: this.key(), text: c, pictures: [], history });
      return;
    }
    const texts: string[] = [];
    for (const b of Array.isArray(c) ? c : []) {
      // A pasted picture's file line is for the agent; the chat shows the picture.
      if (b.type === "text") {
        if (!String(b.text).startsWith(PASTED)) texts.push(b.text ?? "");
      }
      else if (b.type === "tool_result") {
        const t = this.tools.get(b.tool_use_id);
        if (t) {
          t.result = resultText(b.content);
          t.error = !!b.is_error;
          t.pictures = picturesIn(b.content);
          if (t.name === "mcp__tandem__show_images" && !t.error) t.gallery = galleryIn(t.result);
        }
      }
    }
    const text = texts.join("\n").trim();
    if (this.local(text)) return;
    const pictures = picturesIn(c);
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
    return /^<(command-name|command-message|local-command-caveat|system-reminder)>/.test(text);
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

/** One line about a tool call: its command, file or pattern. */
export function toolSummary(name: string, input: any): string {
  if (!input) return "";
  for (const k of ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt", "skill"]) {
    if (typeof input[k] === "string") return input[k].split("\n")[0];
  }
  if (name === "TodoWrite" && Array.isArray(input.todos)) return `${input.todos.length} items`;
  return "";
}
