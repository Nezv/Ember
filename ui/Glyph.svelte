<script module lang="ts">
  // Ember's own line shapes, 26 x 26 around the middle: its pages, a report, the shield of the access.
  const SHAPES = {
    chats: "M-6,-8 H6 A3,3 0 0 1 9,-5 V2 A3,3 0 0 1 6,5 H-4 L-9,9 V-5 A3,3 0 0 1 -6,-8 Z",
    orchestrator: "M0,-9 V0 M0,0 L-7.5,6 M0,0 V6 M0,0 L7.5,6 M-7.5,9.5 V9.5 M0,9.5 V9.5 M7.5,9.5 V9.5",
    evaluator: "M-8,1 L-2.5,6.5 L9,-6",
    reports: "M-5,-10 H5 A3,3 0 0 1 8,-7 V7 A3,3 0 0 1 5,10 H-5 A3,3 0 0 1 -8,7 V-7 A3,3 0 0 1 -5,-10 Z M-4,-4 H4 M-4,0 H4 M-4,4 H1",
    usage: "M-7,8 V1 M0,8 V-8 M7,8 V-3",
    shield: "M0,-10 L8,-7 V0 C8,5 4,8.5 0,10 C-4,8.5 -8,5 -8,0 V-7 Z",
  };
  export type GlyphName = keyof typeof SHAPES;
</script>

<script lang="ts">
  let { name, size = 22 }: { name: GlyphName; size?: number } = $props();
</script>

<svg viewBox="-13 -13 26 26" width={size} height={size} fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={SHAPES[name]} /></svg>
