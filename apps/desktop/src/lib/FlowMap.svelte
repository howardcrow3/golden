<script lang="ts">
  // Money in by category flows into one bar, then out to each use. Hover a box or ribbon to follow it.
  import { formatCents } from "./money";
  import { PALETTE, OTHER_COLOR, threeColumn, type categoryFlow } from "./reportsData";

  let { flow }: { flow: ReturnType<typeof categoryFlow> } = $props();
  const W = 820;
  const H = 340;
  const PAD = 150;
  let layout = $derived(threeColumn(flow, W - PAD * 2, H));
  let hover = $state("");
  const colorOf = (key: string, i: number) =>
    key === "saved" ? "var(--s3)" : key === "drawn" ? "var(--s2)" : key.endsWith("Everything else") ? OTHER_COLOR : PALETTE[i % PALETTE.length];
  let colors = $derived(new Map<string, string>([["mid", "var(--s1)"], ...layout.left.map((b, i) => [b.key, colorOf(b.key, i + 3)] as [string, string]), ...layout.right.map((b, i) => [b.key, colorOf(b.key, i)] as [string, string])]));
  const on = (k: string) => !hover || hover === k;
  const name = (k: string) => k.replace(/^(in|out):/, "");
</script>

<svg viewBox={`0 -4 ${W} ${layout.bottom + 12}`} role="img" aria-label="Money in and money out by category" data-testid="flow-map">
  <g transform={`translate(${PAD},0)`}>
    {#each layout.ribbons as r, i}
      {@const k = r.from === "mid" ? r.to : r.from}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <path d={r.path} fill={colors.get(k)} class="rib" class:dim={!on(k)} class:hot={hover === k} style={`animation-delay:${i * 18}ms`} onmouseenter={() => (hover = k)} onmouseleave={() => (hover = "")}><title>{`${name(k)}: ${formatCents(r.cents, { whole: true })}`}</title></path>
    {/each}
    <rect x={layout.middle.x} y="0" width="12" height={layout.middle.h} rx="3" fill="var(--s1)" />
    {#each layout.left as b}
      <rect x={b.x} y={b.y} width="12" height={b.h} rx="3" fill={colors.get(b.key)} class:dim={!on(b.key)} />
      <text x={b.x - 8} y={b.labelY} text-anchor="end" dominant-baseline="middle" class:dim={!on(b.key)}>{b.label} <tspan class="amt num">{formatCents(b.cents, { whole: true })}</tspan></text>
    {/each}
    {#each layout.right as b}
      <rect x={b.x} y={b.y} width="12" height={b.h} rx="3" fill={colors.get(b.key)} class:dim={!on(b.key)} />
      <text x={b.x + 20} y={b.labelY} dominant-baseline="middle" class:dim={!on(b.key)}>{b.label} <tspan class="amt num">{formatCents(b.cents, { whole: true })}</tspan></text>
    {/each}
  </g>
</svg>

<style>
  svg { width: 100%; height: auto; display: block; }
  .rib { opacity: .3; transition: opacity 140ms ease; animation: fade 500ms ease both; }
  .rib.hot { opacity: .6; }
  .rib.dim, rect.dim { opacity: .12; }
  text.dim { opacity: .4; }
  rect { transition: opacity 140ms ease; }
  @keyframes fade { from { opacity: 0; } }
  text { font-size: 12px; fill: var(--body); }
  .amt { fill: var(--muted); }
  @media (prefers-reduced-motion: reduce) { .rib { animation: none; transition: none; } }
</style>
