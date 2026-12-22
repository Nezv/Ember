<script lang="ts">
  // The mark of Ember, the agentic-coding module (threads and chat): a burst of rounded rays in the clay accent, each a little uneven, as drawn by hand.
  // The geometry is in burst.json, which tools/icon.py draws its close-up from too.
  import burst from "./burst.json";

  // The mark keeps its clay colour (the icons are the one exception to the black/white/grey theme, D19).
  let { size = 18, color = "#c6613f" }: { size?: number; color?: string } = $props();

  // Each ray narrow at the middle, widest a third of the way out, rounded at the tip.
  const rays = burst.lengths.map((len, i) => {
    const a = ((i * 30 + burst.jitter[i] - 90) * Math.PI) / 180;
    const c = Math.cos(a);
    const s = Math.sin(a);
    const at = (r: number, w: number) => [12 + r * c - w * s, 12 + r * s + w * c];
    // profile: [fixed distance, share of the ray's length, half width] from the middle outwards.
    const side = burst.profile.map(([r0, share, w]) => [r0 * 10 + share * len, w]);
    const pts = [...side.map(([r, w]) => at(r, w)), ...side.reverse().map(([r, w]) => at(r, -w))];
    return "M" + pts.map((p) => p.map((n) => n.toFixed(2)).join(" ")).join("L") + "Z";
  });
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  {#each rays as d, i (i)}
    <path {d} fill={color} stroke={color} stroke-width={burst.stroke} stroke-linejoin="round" />
  {/each}
</svg>
