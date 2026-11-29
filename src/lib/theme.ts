// The app's two themes: CSS variables for the chrome (app.css) and matching xterm.js palettes.
import type { ITheme } from "@xterm/xterm";

export type ThemeChoice = "dark" | "light" | "system";
export type Resolved = "dark" | "light";

export const terminalThemes: Record<Resolved, ITheme> = {
  dark: {
    background: "#14161b",
    foreground: "#d8dbe2",
    cursor: "#e8c28a",
    cursorAccent: "#14161b",
    selectionBackground: "#3a4152",
    black: "#1d2028",
    red: "#e06c75",
    green: "#98c379",
    yellow: "#e5c07b",
    blue: "#61afef",
    magenta: "#c678dd",
    cyan: "#56b6c2",
    white: "#c8ccd4",
    brightBlack: "#5c6370",
    brightRed: "#ef8a92",
    brightGreen: "#b5dc95",
    brightYellow: "#f0d49a",
    brightBlue: "#86c3f7",
    brightMagenta: "#d79ce8",
    brightCyan: "#7fcdd8",
    brightWhite: "#f2f4f8",
  },
  light: {
    background: "#fbfaf7",
    foreground: "#2b2e35",
    cursor: "#b26a1d",
    cursorAccent: "#fbfaf7",
    selectionBackground: "#d6dbe6",
    black: "#2b2e35",
    red: "#c0392b",
    green: "#3d8b37",
    yellow: "#9a6c00",
    blue: "#2860c4",
    magenta: "#8e44ad",
    cyan: "#16818f",
    white: "#c9ccd2",
    brightBlack: "#7a7f8a",
    brightRed: "#d8574a",
    brightGreen: "#53a64c",
    brightYellow: "#b5850f",
    brightBlue: "#4479d9",
    brightMagenta: "#a35fc2",
    brightCyan: "#2a9aa8",
    brightWhite: "#ffffff",
  },
};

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
