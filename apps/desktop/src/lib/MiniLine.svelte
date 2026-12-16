<script lang="ts">
  import { amountsHidden, formatCents } from "./money";

  /** A small line chart in cents. Series may be shorter than `count` (this month so far). */
  type Line = { name: string; values: number[]; color: string; dashed?: boolean };
  let { lines, count, labels, heads, label, height = 170, zero = true }: {
    lines: Line[];
    count: number;
    /** A few x labels: index → text. */
    labels: { i: number; text: string }[];
    /** The hover heading for each index. */
    heads: string[];
    label: string;
    height?: number;
    /** Start the axis at zero; off, it fits the lines (for net worth, which rarely nears zero). */
    zero?: boolean;
  } = $props();

  let width = $state(400);
  let hover = $state<number | null>(null);
  const pl = 52, pr = 10, pt = 8, pb = 22;
  let hidden = amountsHidden();

  function nice(min: number, max: number): number[] {
    if (max <= min) return [min, min + 1];
    const raw = (max - min) / 3, mag = 10 ** Math.floor(Math.log10(raw)), r = raw / mag;
    const st = (r < 1.5 ? 1 : r < 3 ? 2 : r < 7 ? 5 : 10) * mag;
    const out = [];
    for (let v = Math.floor(min / st) * st; v <= max + st / 2; v += st) out.push(v);
    if (out[out.length - 1] < max) out.push(out[out.length - 1] + st);
    return out;
  }
  let all = $derived(lines.flatMap((l) => l.values));
  let ticks = $derived(zero ? nice(Math.min(0, ...all), Math.max(0, ...all)) : nice(Math.min(...all), Math.max(...all)));
  let lo = $derived(ticks[0]);
  let top = $derived(ticks[ticks.length - 1] || 1);
  let iw = $derived(Math.max(10, width - pl - pr));
  let ih = $derived(height - pt - pb);
  const x = (i: number) => pl + (count > 1 ? (i / (count - 1)) * iw : iw / 2);
  const y = (v: number) => pt + ih - ((v - lo) / (top - lo || 1)) * ih;
  const path = (vs: number[]) => vs.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const axis = (c: number) => {
    const d = Math.abs(c / 100);
    const sign = c < 0 ? "-" : "";
    if (d >= 1e6) return `${sign}$${(d / 1e6).toFixed(1).replace(/\.0$/, "")}M`;
    if (d >= 1000) return `${sign}$${(d / 1000).toFixed(d % 1000 ? 1 : 0).replace(/\.0$/, "")}K`;
    return `${sign}$${Math.round(d)}`;
  };

  /** Follows the box's width; without ResizeObserver (tests) it keeps the first width. */
  function measure(node: HTMLElement) {
    width = node.clientWidth || width;
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => (width = node.clientWidth || width));
    ro.observe(node);
    return { destroy: () => ro.disconnect() };
  }

  function move(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const i = Math.round(((e.clientX - r.left - pl) / iw) * (count - 1));
    hover = Math.max(0, Math.min(count - 1, i));
  }
</script>

<div class="mini" use:measure>
  <svg {width} {height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label} onpointermove={move} onpointerleave={() => (hover = null)}>
    {#each ticks as t}
      <line x1={pl} x2={width - pr} y1={y(t)} y2={y(t)} class="grid" />
      {#if !hidden}<text x={pl - 8} y={y(t) + 4} text-anchor="end" class="tick">{axis(t)}</text>{/if}
    {/each}
    {#each labels as l}
      <text x={x(l.i)} y={height - 6} text-anchor={l.i === 0 ? "start" : l.i === count - 1 ? "end" : "middle"} class="tick">{l.text}</text>
    {/each}
    {#each lines as l}
      {#if l.values.length}
        <path d={path(l.values)} class="line" class:dashed={l.dashed} style={`stroke:${l.color}`} />
        <circle cx={x(l.values.length - 1)} cy={y(l.values[l.values.length - 1])} r="3.5" style={`fill:${l.color}`} class="end" />
      {/if}
    {/each}
    {#if hover !== null}
      <line x1={x(hover)} x2={x(hover)} y1={pt} y2={pt + ih} class="cross" />
      {#each lines as l}
        {#if hover < l.values.length}<circle cx={x(hover)} cy={y(l.values[hover])} r="3.5" style={`fill:${l.color}`} class="end" />{/if}
      {/each}
    {/if}
  </svg>
  {#if hover !== null}
    <div class="tip" style={`left:${Math.min(Math.max(x(hover), 70), width - 70)}px`} role="status">
      <b>{heads[hover]}</b>
      {#each lines as l}
        {#if hover < l.values.length}<span><i style={`background:${l.color}`}></i>{l.name} {formatCents(l.values[hover], { whole: true })}</span>{/if}
      {/each}
    </div>
  {/if}
  <div class="legend">
    {#each lines as l}<span><i class:dashed={l.dashed} style={`background:${l.color}`}></i>{l.name}</span>{/each}
  </div>
</div>

<style>
  .mini { position: relative; width: 100%; }
  svg { display: block; overflow: visible; touch-action: none; }
  .grid { stroke: var(--grid); stroke-width: 1; }
  .tick { font-size: 11px; fill: var(--muted); font-variant-numeric: tabular-nums; }
  .line { fill: none; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .line.dashed { stroke-dasharray: 4 4; stroke-width: 1.5; }
  .end { stroke: var(--surface); stroke-width: 2; }
  .cross { stroke: var(--axis); stroke-width: 1; }
  .tip { position: absolute; top: 0; transform: translateX(-50%); background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-sm); box-shadow: var(--shadow-pop); padding: 6px 8px; font-size: 12px; display: grid; gap: 2px; pointer-events: none; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .tip i, .legend i { display: inline-block; width: 10px; height: 2px; vertical-align: middle; margin-right: 6px; border-radius: 1px; }
  .legend { display: flex; gap: 16px; justify-content: center; font-size: 12px; color: var(--muted); margin-top: 4px; }
  .legend i.dashed { background: repeating-linear-gradient(90deg, currentColor 0 3px, transparent 3px 6px) !important; }
</style>
