<script lang="ts">
  // Claude's mark: a burst of rounded rays in the clay accent, each a little uneven, as drawn by hand.
  let { size = 18, color = "var(--accent)" }: { size?: number; color?: string } = $props();

  const jitter = [0, 5, -4, 3, -5, 4, -2, 5, -4, 2, -5, 3];
  const lengths = [10, 7.6, 9.2, 8, 10.2, 7.2, 9.6, 8.2, 9, 7.6, 10, 8];

  // Each ray narrow at the middle, widest a third of the way out, rounded at the tip.
  const rays = lengths.map((len, i) => {
    const a = ((i * 30 + jitter[i] - 90) * Math.PI) / 180;
    const c = Math.cos(a);
    const s = Math.sin(a);
    const at = (r: number, w: number) => [12 + r * c - w * s, 12 + r * s + w * c];
    const pts = [at(1.4, 0.35), at(len * 0.38, 1.25), at(len, 0.55), at(len, -0.55), at(len * 0.38, -1.25), at(1.4, -0.35)];
    return "M" + pts.map((p) => p.map((n) => n.toFixed(2)).join(" ")).join("L") + "Z";
  });
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-label="Claude" role="img">
  {#each rays as d, i (i)}
    <path {d} fill={color} stroke={color} stroke-width="0.9" stroke-linejoin="round" />
  {/each}
</svg>
