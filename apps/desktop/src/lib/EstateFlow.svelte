<script lang="ts">
  // The estate flow: gross estate, then each kind of asset, then where it goes, then each heir.
  // Hover a node or ribbon to follow it.
  import type { EstateReport } from "./api";
  import { estateColumns, layoutColumns, shortMoney } from "./estateFlow";

  let { report }: { report: EstateReport } = $props();
  const W = 860;
  const H = 400;
  const PADL = 8;
  const PADR = 8;
  let cols = $derived(estateColumns(report));
  let layout = $derived(layoutColumns(cols.columns, cols.links, W - PADL - PADR, H));
  let last = $derived(cols.columns.length - 1);
  let hover = $state("");
  const touches = (k: string, from: string, to: string) => k === from || k === to;
  const onNode = (k: string) =>
    !hover || hover === k || layout.ribbons.some((r) => touches(hover, r.from, r.to) && touches(k, r.from, r.to));
  const onLink = (from: string, to: string) => !hover || touches(hover, from, to);
</script>

<svg viewBox={`0 -6 ${W} ${layout.bottom + 12}`} role="img" aria-label="Estate flow: where the estate goes" data-testid="estate-flow">
  <g transform={`translate(${PADL},0)`}>
    {#each layout.ribbons as r, i (r.from + r.to)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <path d={r.path} fill={r.color} class="rib" class:dim={!onLink(r.from, r.to)} class:hot={!!hover && onLink(r.from, r.to)} style={`animation-delay:${i * 15}ms`} onmouseenter={() => (hover = r.to)} onmouseleave={() => (hover = "")}><title>{`${r.from === "gross" ? "Gross estate" : r.from} → ${r.to}: ${shortMoney(r.cents)}`}</title></path>
    {/each}
    {#each layout.nodes as n (n.key)}
      {@const right = n.col === last && n.col > 0}
      {@const before = n.col === 2 && last === 3}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <g class="node" class:dim={!onNode(n.key)} onmouseenter={() => (hover = n.key)} onmouseleave={() => (hover = "")}>
        <rect x={n.x} y={n.y} width="12" height={n.h} rx="4" fill={n.color} />
        {#if right || before}
          <text x={n.x - 8} y={n.labelY - 7} text-anchor="end" class="lbl">{n.label}</text>
          <text x={n.x - 8} y={n.labelY + 9} text-anchor="end" class="amt num">{shortMoney(n.cents)}</text>
        {:else}
          <text x={n.x + 20} y={n.labelY - 7} class="lbl">{n.label}</text>
          <text x={n.x + 20} y={n.labelY + 9} class="amt num">{shortMoney(n.cents)}</text>
        {/if}
      </g>
    {/each}
  </g>
</svg>

<style>
  svg { width: 100%; height: auto; display: block; }
  .rib { opacity: .26; transition: opacity 140ms ease; animation: fade 500ms ease both; }
  .rib.hot { opacity: .55; }
  .rib.dim { opacity: .08; }
  .node { transition: opacity 140ms ease; }
  .node.dim { opacity: .35; }
  @keyframes fade { from { opacity: 0; } }
  .lbl { font-size: 12px; fill: var(--body); }
  .amt { font-size: 13px; font-weight: 600; fill: var(--ink); }
  @media (prefers-reduced-motion: reduce) { .rib { animation: none; transition: none; } }
</style>
