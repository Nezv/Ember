// Light (the default, as in Panel UI), dark, or the system's.
export type ThemeChoice = "dark" | "light" | "system";
export type Resolved = "dark" | "light";

const media = window.matchMedia("(prefers-color-scheme: dark)");

export function resolve(choice: ThemeChoice): Resolved {
  if (choice === "system") return media.matches ? "dark" : "light";
  return choice;
}

/** Calls `cb` when the system theme flips. */
export function onSystemChange(cb: () => void): () => void {
  media.addEventListener("change", cb);
  return () => media.removeEventListener("change", cb);
}
