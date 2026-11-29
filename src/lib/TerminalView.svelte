<script lang="ts">
  // One thread's terminal. It stays mounted while hidden, so its screen and scrollback are kept.
  import { onDestroy, onMount } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { WebglAddon } from "@xterm/addon-webgl";
  import { WebLinksAddon } from "@xterm/addon-web-links";
  import { Unicode11Addon } from "@xterm/addon-unicode11";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import "@xterm/xterm/css/xterm.css";
  import { api, attach, type ThreadInfo } from "./ipc";
  import { app } from "./store.svelte";
  import { terminalThemes } from "./theme";

  let { thread, visible }: { thread: ThreadInfo; visible: boolean } = $props();

  let el: HTMLDivElement;
  let term: Terminal;
  let fit: FitAddon;
  let observer: ResizeObserver;
  let attachedLaunch = -1;
  let endedLaunch = -1;
  let mounted = $state(false);
  let lastSize = "";

  // Keys the app uses itself (pane switching) never reach the terminal.
  function appKey(e: KeyboardEvent): boolean {
    return e.ctrlKey && !e.shiftKey && !e.altKey && ["1", "2", "3"].includes(e.key);
  }

  onMount(() => {
    term = new Terminal({
      fontFamily: '"Cascadia Mono", "Cascadia Code", Consolas, monospace',
      fontSize: 13,
      lineHeight: 1.1,
      cursorBlink: true,
      scrollback: 10000,
      allowProposedApi: true,
      theme: terminalThemes[app.theme],
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.loadAddon(new WebLinksAddon((_e, uri) => openUrl(uri)));
    const unicode = new Unicode11Addon();
    term.loadAddon(unicode);
    term.unicode.activeVersion = "11";
    term.open(el);
    try {
      const gl = new WebglAddon();
      gl.onContextLoss(() => gl.dispose());
      term.loadAddon(gl);
    } catch {
      // The DOM renderer takes over.
    }

    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown") return true;
      if (appKey(e)) return false;
      // Copy when something is selected; otherwise Ctrl+C goes to Claude (interrupt).
      if (e.ctrlKey && (e.key === "c" || e.key === "C") && term.hasSelection()) {
        navigator.clipboard.writeText(term.getSelection());
        term.clearSelection();
        return false;
      }
      // Let the browser paste (xterm turns it into a bracketed paste).
      if (e.ctrlKey && (e.key === "v" || e.key === "V")) return false;
      // Shift+Enter: a new line in Claude Code's prompt.
      if (e.key === "Enter" && e.shiftKey && !e.ctrlKey && !e.altKey) {
        api.write(thread.id, "\x1b\r");
        return false;
      }
      return true;
    });
    term.onData((d) => api.write(thread.id, d).catch(() => {}));

    observer = new ResizeObserver(() => refit());
    observer.observe(el);
    mounted = true;
  });

  onDestroy(() => {
    observer?.disconnect();
    term?.dispose();
  });

  function refit() {
    if (!term || el.clientWidth < 50 || el.clientHeight < 30) return;
    fit.fit();
    const size = `${term.cols}x${term.rows}`;
    if (size !== lastSize) {
      lastSize = size;
      api.resize(thread.id, term.cols, term.rows).catch(() => {});
    }
  }

  // (Re)attach whenever the thread is launched: a resume or a move is a new process.
  $effect(() => {
    const launch = thread.launch;
    const running = thread.status !== "exited";
    if (!mounted || !running || launch === attachedLaunch) return;
    if (attachedLaunch !== -1) term.reset();
    attachedLaunch = launch;
    lastSize = "";
    attach(thread.id, (b) => term.write(b))
      .then(() => refit())
      .catch((e) => term.write(`\r\n\x1b[90m[${e}]\x1b[0m\r\n`));
  });

  $effect(() => {
    if (thread.status === "exited" && mounted && attachedLaunch !== -1 && endedLaunch !== attachedLaunch) {
      endedLaunch = attachedLaunch;
      term.write("\r\n\x1b[90m── process ended · right-click the thread › Resume ──\x1b[0m\r\n");
    }
  });

  $effect(() => {
    const theme = terminalThemes[app.theme];
    if (mounted) term.options.theme = theme;
  });

  $effect(() => {
    if (visible && mounted) {
      requestAnimationFrame(() => {
        refit();
        term.focus();
      });
    }
  });
</script>

<div class="term" class:hidden={!visible} bind:this={el}></div>

<style>
  .term {
    position: absolute;
    inset: 6px 4px 4px 10px;
  }
  .hidden {
    visibility: hidden;
    pointer-events: none;
  }
</style>
