// Pictures in the chat: reading them out of the CLI's events, getting a kept one from the core by
// its name, and making a pasted one ready to send.
import { moduleCall } from "@shell/shell.svelte";

/** Starts the line that tells the agent where a pasted picture was saved (core/src/images.rs). */
export const PASTED = "[Pasted picture saved at ";
/** Starts the line of `show_images`' answer that names what the chat shows (core/src/images.rs). */
const GALLERY = "ember-gallery ";

/** One picture: the name the core keeps it under, its file's own name and what to look at. */
export interface Shot {
  file: string;
  name: string;
  caption: string;
}

export interface Gallery {
  title: string;
  images: Shot[];
}

export const shot = (file: string, name = ""): Shot => ({ file, name, caption: "" });

/** The kept pictures among a message's or a tool result's blocks. */
export function picturesIn(content: unknown): Shot[] {
  if (!Array.isArray(content)) return [];
  return content.filter((b) => b?.type === "image" && typeof b.file === "string").map((b) => shot(b.file));
}

/** What `show_images` answered, when the text holds it. */
export function galleryIn(text: string): Gallery | undefined {
  const line = text.split("\n").find((l) => l.startsWith(GALLERY));
  if (!line) return;
  try {
    const g = JSON.parse(line.slice(GALLERY.length));
    if (Array.isArray(g.images) && g.images.length) return { title: String(g.title ?? ""), images: g.images };
  } catch {
    // Cut or not ours: the step shows as it is.
  }
}

const loaded = new Map<string, Promise<string>>();

/** A kept picture as a `data:` address, asked for once. */
export function pictureUrl(file: string): Promise<string> {
  let url = loaded.get(file);
  if (!url) {
    url = moduleCall("ember", "image_data", { name: file }) as Promise<string>;
    loaded.set(file, url);
    url.catch(() => loaded.delete(file));
  }
  return url;
}

/** A pasted picture waiting in the message box. */
export interface Attached {
  mediaType: string;
  data: string;
  url: string;
}

/** The longest side and the most base64 text a picture is sent with: the API refuses larger ones,
 * and a refused picture would stay in the conversation. */
const SIDE = 2000;
const CHARS = 4_500_000;
const SENDABLE = ["image/png", "image/jpeg", "image/gif", "image/webp"];

const dataUrl = (blob: Blob) =>
  new Promise<string>((ok, no) => {
    const r = new FileReader();
    r.onload = () => ok(String(r.result));
    r.onerror = () => no(r.error);
    r.readAsDataURL(blob);
  });

const attached = (url: string): Attached => ({ url, mediaType: url.slice(5, url.indexOf(";")), data: url.slice(url.indexOf(",") + 1) });

/** A clipboard picture as it will be sent: as it is when it fits, else drawn smaller. */
export async function prepare(file: File): Promise<Attached> {
  const bitmap = await createImageBitmap(file);
  let scale = Math.min(1, SIDE / Math.max(bitmap.width, bitmap.height));
  if (scale === 1 && SENDABLE.includes(file.type)) {
    const url = await dataUrl(file);
    if (url.length <= CHARS) return attached(url);
  }
  for (let type = "image/png"; ; ) {
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    canvas.getContext("2d")!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    const url = canvas.toDataURL(type, 0.9);
    if (url.length <= CHARS) return attached(url);
    if (type === "image/png") type = "image/jpeg";
    else scale *= 0.75;
  }
}

/** What a new line after `line` starts with, when that line is an item of a list: the next number,
 * the same bullet, an open box. "" ends the list: Enter on an item with nothing in it. */
export function nextItem(line: string): string | null {
  const m = /^(\s*)(?:(\d+)([.)])|([-*•])( \[[ xX]\])?)( +)(.*)$/.exec(line);
  if (!m) return null;
  if (!m[7].trim()) return "";
  return m[1] + (m[2] ? `${Number(m[2]) + 1}${m[3]}` : `${m[4]}${m[5] ? " [ ]" : ""}`) + " ";
}
