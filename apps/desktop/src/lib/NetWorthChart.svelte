<script lang="ts">
  import { formatCents } from "./money";
  import { ASSET_COLORS, DEBT_COLORS, markerSlots, shortDollars, ticks, type Marker, type NwRow } from "./netWorthView";

  let {
    rows,
    assetClasses,
    debtClasses,
    markers = [],
    selected = $bindable(0),
    height = 340,
  }: {
    rows: NwRow[];
    assetClasses: string[];
    debtClasses: string[];
    markers?: Marker[];
    selected?: number;
    height?: number;
  } = $props();

  let width = $state(760);
  let hovering = $state(false);
  const PL = 58;
  const PR = 12;
  const PT = 34;
  const PB = 26;

  const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
  let slots = $derived(markerSlots(rows, markers));
  /** Each marker's spot: above its bar, raised a level when it would touch a neighbour. */
  let placed = $derived.by(() => {
    const out: { m: Marker; i: number; level: number }[] = [];
    const lastX: number[] = [];
    for (const [i, list] of [...slots].sort((a, b) => a[0] - b[0])) {
      for (const m of list) {
        let level = 0;
        while (lastX[level] !== undefined && x(i) - lastX[level] < 21) level++;
        lastX[level] = x(i);
        out.push({ m, i, level });
      }
    }
    return out;
  });
  /** Nothing to draw: every period is zero. Only the $0 line shows, so the axis can't suggest an
   *  amount the person never entered. */
  let blank = $derived(rows.every((r) => !r.netWorthCents && !sum(r.assets) && !sum(r.debts) && !r.highCents && !r.lowCents));
  let range = $derived.by(() => {
    let lo = 0;
    let hi = 0;
    for (const r of rows) {
      hi = Math.max(hi, sum(r.assets), r.netWorthCents);
      lo = Math.min(lo, -sum(r.debts), r.netWorthCents);
    }
    // The shaded range may reach past the bars, but never so far that it flattens them.
    const room = (hi - lo) * 0.35;
    const [top, bottom] = [hi + room, lo - room];
    for (const r of rows) {
      hi = Math.max(hi, Math.min(r.highCents ?? 0, top));
      lo = Math.min(lo, Math.max(r.lowCents ?? 0, bottom));
    }
    if (hi === lo) hi = lo + 100_000;
    const t = ticks(lo, hi);
    return { lo: Math.min(lo, t[0]), hi: Math.max(hi, t[t.length - 1]), ticks: t };
  });
  let plotW = $derived(Math.max(60, width - PL - PR));
  let plotH = $derived(height - PT - PB);
  let band = $derived(plotW / Math.max(1, rows.length));
  let barW = $derived(Math.max(2, Math.min(30, band * 0.64)));
  const y = (c: number) => PT + ((range.hi - c) / (range.hi - range.lo)) * plotH;
  const x = (i: number) => PL + band * i + band / 2;
  let zero = $derived(y(0));

  /** Stacked segments for one row: assets up from zero, debts down from zero. */
  function segments(r: NwRow) {
    const out: { y: number; h: number; fill: string; name: string; cents: number }[] = [];
    let top = 0;
    r.assets.forEach((c, k) => {
      if (c <= 0) return;
      out.push({ y: y(top + c), h: y(top) - y(top + c), fill: ASSET_COLORS[k], name: assetClasses[k], cents: c });
      top += c;
    });
    let bottom = 0;
    r.debts.forEach((c, k) => {
      if (c <= 0) return;
      out.push({ y: y(bottom), h: y(bottom - c) - y(bottom), fill: DEBT_COLORS[k], name: debtClasses[k], cents: c });
      bottom -= c;
    });
    return out;
  }

  let seam = $derived(rows.findIndex((r) => r.projected));
  function path(from: number, to: number) {
    let d = "";
    for (let i = from; i < to; i++) d += `${d ? "L" : "M"}${x(i).toFixed(1)},${y(rows[i].netWorthCents).toFixed(1)}`;
    return d;
  }
  let pastEnd = $derived(seam < 0 ? rows.length : seam);
  let pastLine = $derived(path(0, pastEnd));
  // The projected line starts at today so the two read as one.
  let planLine = $derived(seam < 0 ? "" : path(Math.max(0, seam - 1), rows.length));
  let bandPath = $derived.by(() => {
    if (seam < 0) return "";
    const idx = rows.map((_, i) => i).filter((i) => i >= seam && rows[i].lowCents !== undefined && rows[i].highCents !== undefined);
    if (idx.length < 2) return "";
    const up = idx.map((i) => `${x(i).toFixed(1)},${y(rows[i].highCents!).toFixed(1)}`);
    const down = idx.reverse().map((i) => `${x(i).toFixed(1)},${y(rows[i].lowCents!).toFixed(1)}`);
    return `M${up.join("L")}L${down.join("L")}Z`;
  });
  /** Show every k-th axis label so they never overlap. */
  let every = $derived(Math.max(1, Math.ceil(46 / band)));

  function pick(e: PointerEvent) {
    const svg = e.currentTarget as SVGElement;
    const box = svg.getBoundingClientRect();
    const px = ((e.clientX - box.left) / box.width) * width;
    const i = Math.floor((px - PL) / band);
    if (i >= 0 && i < rows.length) selected = i;
  }
  function key(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      selected = Math.max(0, Math.min(rows.length - 1, selected + (e.key === "ArrowLeft" ? -1 : 1)));
    } else if (e.key === "Home") selected = 0;
    else if (e.key === "End") selected = rows.length - 1;
  }
  let sel = $derived(rows[Math.min(selected, rows.length - 1)]);
</script>

<div class="nwc" bind:clientWidth={width}>
  <svg
    viewBox={`0 0 ${width} ${height}`}
    {height}
    role="slider"
    tabindex="0"
    aria-label="Net worth by period"
    aria-valuemin={0}
    aria-valuemax={Math.max(0, rows.length - 1)}
    aria-valuenow={selected}
    aria-valuetext={sel ? `${sel.head}: ${formatCents(sel.netWorthCents, { whole: true })}` : ""}
    data-testid="nw-chart"
    class:scrub={hovering}
    onpointermove={pick}
    onpointerdown={pick}
    onpointerenter={() => (hovering = true)}
    onpointerleave={() => (hovering = false)}
    onkeydown={key}
  >
    <defs><clipPath id="nw-plot"><rect x={PL} y={PT - 8} width={plotW} height={plotH + 8} /></clipPath></defs>
    {#each blank ? [0] : range.ticks as t}
      <line x1={PL} x2={width - PR} y1={y(t)} y2={y(t)} class="grid" class:zero={t === 0} />
      <text x={PL - 8} y={y(t) + 4} class="ylab">{shortDollars(t)}</text>
    {/each}

    {#if seam > 0}
      <rect x={x(seam) - band / 2} y={PT - 8} width={width - PR - (x(seam) - band / 2)} height={plotH + 8} class="future" />
      <line x1={x(seam) - band / 2} x2={x(seam) - band / 2} y1={PT - 14} y2={PT + plotH} class="seam" />
      <text x={x(seam) - band / 2 + 6} y={PT - 18} class="seamlab">Plan →</text>
      <text x={x(seam) - band / 2 - 6} y={PT - 18} class="seamlab end">Today</text>
    {/if}

    {#key rows}
      <g class="bars" style={`--zero:${zero}px`}>
        {#each rows as r, i (r.key)}
          <g class="bar" class:proj={r.projected} class:dim={hovering && i !== selected} style={`--i:${Math.min(i, 60)}`}>
            {#each segments(r) as s}
              <rect x={x(i) - barW / 2} y={s.y} width={barW} height={Math.max(0, s.h - 1)} rx={Math.min(3, barW / 4)} fill={s.fill}>
                <title>{r.head}, {s.name}: {formatCents(s.cents, { whole: true })}</title>
              </rect>
            {/each}
          </g>
        {/each}
      </g>
      {#if bandPath}<path d={bandPath} class="range" clip-path="url(#nw-plot)" />{/if}
      {#if pastLine}<path d={pastLine} class="nw" pathLength="1" />{/if}
      {#if planLine}<path d={planLine} class="nw plan" />{/if}
    {/key}

    {#each placed as { m, i, level } (m.key)}
      {@const top = Math.min(y(Math.max(0, sum(rows[i].assets))), y(rows[i].netWorthCents))}
      <g transform={`translate(${x(i)},${Math.max(12, top - 16 - level * 22)})`}>
        <g class="mk" class:warn={m.key === "depleted"} style={`--k:${level}`} data-testid={`nw-marker-${m.key}`}>
          <circle r="9" />
          <text y="3.5">{m.glyph}</text>
          <title>{rows[i].year}: {m.label}</title>
        </g>
      </g>
    {/each}

    {#if sel}
      <line x1={x(selected)} x2={x(selected)} y1={PT - 6} y2={PT + plotH} class="cursor" />
      <circle cx={x(selected)} cy={y(sel.netWorthCents)} r="5" class="dot" />
    {/if}

    {#each rows as r, i (r.key)}
      {#if i % every === 0 || (i === rows.length - 1 && i % every >= every / 2)}
        <text x={x(i)} y={height - 8} class="xlab" class:on={i === selected}>{r.label}</text>
      {/if}
    {/each}
  </svg>
</div>

<style>
  .nwc { position: relative; min-width: 0; }
  svg { display: block; width: 100%; outline: none; touch-action: none; cursor: crosshair; user-select: none; }
  svg:focus-visible { box-shadow: 0 0 0 2px var(--accent); border-radius: var(--r-sm); }
  .grid { stroke: var(--grid); stroke-width: 1; }
  .grid.zero { stroke: var(--axis); }
  .ylab { font-size: 11px; fill: var(--muted); text-anchor: end; font-variant-numeric: tabular-nums; }
  .xlab { font-size: 11px; fill: var(--muted); text-anchor: middle; transition: fill 0.15s; }
  .xlab.on { fill: var(--ink); font-weight: 600; }
  .future { fill: var(--ink); opacity: 0.025; }
  .seam { stroke: var(--axis); stroke-dasharray: 3 3; }
  .seamlab { font-size: 11px; fill: var(--muted); }
  .seamlab.end { text-anchor: end; }
  /* Bars rise from the zero line, one after another, like a wave across the years. */
  .bar { transform-box: view-box; transform-origin: 0 var(--zero); animation: grow 0.52s cubic-bezier(0.2, 0.8, 0.2, 1) both; animation-delay: calc(var(--i) * 9ms); transition: opacity 0.18s ease; }
  .bar.proj { opacity: 0.62; }
  .bar.dim { opacity: 0.38; }
  .bar.proj.dim { opacity: 0.24; }
  @keyframes grow { from { transform: scaleY(0); } }
  .nw { fill: none; stroke: var(--ink); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .nw:not(.plan) { stroke-dasharray: 1; animation: draw 0.8s 0.15s cubic-bezier(0.3, 0.7, 0.2, 1) both; }
  .nw.plan { stroke-dasharray: 2 4; opacity: 0.85; animation: fade 0.5s 0.45s ease both; }
  .range { fill: var(--ink); opacity: 0.07; animation: fade 0.6s 0.4s ease both; }
  @keyframes draw { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
  @keyframes fade { from { opacity: 0; } }
  .cursor { stroke: var(--ink); stroke-width: 1; stroke-dasharray: 3 3; opacity: 0.55; transition: x1 0.12s ease, x2 0.12s ease; }
  .dot { fill: var(--accent); stroke: var(--surface); stroke-width: 2; transition: cx 0.12s ease, cy 0.12s ease; }
  .mk { animation: pop 0.35s cubic-bezier(0.3, 1.4, 0.5, 1) both; animation-delay: calc(0.5s + var(--k) * 60ms); }
  .mk circle { fill: var(--surface); stroke: var(--accent); stroke-width: 1.5; }
  .mk text { font-size: 10px; font-weight: 700; fill: var(--ink); text-anchor: middle; }
  .mk.warn circle { stroke: var(--danger); }
  .mk.warn text { fill: var(--danger); }
  @keyframes pop { from { opacity: 0; transform: translateY(6px) scale(0.6); } }
  @media (prefers-reduced-motion: reduce) {
    .bar, .nw, .range, .mk { animation: none !important; }
    .nw:not(.plan) { stroke-dasharray: none; }
  }
</style>
