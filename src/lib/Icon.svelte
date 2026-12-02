<script lang="ts">
  // Panel UI's icons: 24 x 24, drawn with the current colour.
  let { name, size = 18 }: { name: string; size?: number } = $props();

  const paths: Record<string, string> = {
    menu: "M4 7h16M4 12h16M4 17h16",
    left: "M4 5h16v14H4zM9.5 5v14",
    right: "M4 5h16v14H4zM14.5 5v14",
    plus: "M12 5v14M5 12h14",
    close: "M6 6l12 12M18 6L6 18",
    chevron: "M7 10l5 5 5-5",
    folder: "M3.5 6.5h6l2 2h9v10h-17z",
    send: "M12 19V6M6.5 11.5L12 6l5.5 5.5",
    stop: "M8 8h8v8H8z",
    gear: "M12 9.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6zM12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8",
    copy: "M9 9h10v10H9zM5 15V5h10",
    resume: "M8 6v12l10-6z",
    move: "M5 9h12l-3-3M19 15H7l3 3",
    tool: "M14.5 6.5a3.5 3.5 0 0 0-4.6 4.6L5 16l3 3 4.9-4.9a3.5 3.5 0 0 0 4.6-4.6l-2.2 2.2-2.1-.5-.5-2.1z",
    check: "M5 12.5l4.5 4.5L19 7.5",
    sun: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4",
    moon: "M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z",
  };
</script>

<svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name] ?? "M5 5h14v14H5z"} />
</svg>
