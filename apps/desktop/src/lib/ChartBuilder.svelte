<script lang="ts">
  // Chart builder: plot any of the plan's yearly figures, then keep the chart by name.
  import type { YearPoint } from "./api";
  import { formatCents, formatPercent } from "./money";
  import { SERIES, STARTER_CHARTS, chartCsv, layout, loadCharts, removeChart, sameKind, saveCharts, seriesByKey, shortMoney, upsertChart, type ChartType, type SavedChart } from "./planCharts";

  let { years }: { years: YearPoint[] } = $props();
  const COLORS = ["var(--s1)", "var(--s2)", "var(--s3)", "var(--accent)", "var(--danger)", "var(--muted)"];
  const W = 720;
  const H = 260;

  let keys = $state<string[]>([...STARTER_CHARTS[0].keys]);
  let type = $state<ChartType>(STARTER_CHARTS[0].type);
  let name = $state("");
  let saved = $state<SavedChart[]>(loadCharts());
  let table = $state(false);
  let hover = $state<number | null>(null);
  let note = $state("");

  let kind = $derived(seriesByKey(keys[0] ?? "")?.kind ?? "money");
  let geo = $derived(layout(years, keys, type, W, H));
  const color = (k: string) => COLORS[Math.max(0, keys.indexOf(k)) % COLORS.length];
  const fmt = (v: number) => (kind === "rate" ? formatPercent(v, 1) : formatCents(v, { whole: true }));
  const axis = (v: number) => (kind === "rate" ? formatPercent(v, 0) : shortMoney(v));

  function toggle(k: string) {
    const s = seriesByKey(k);
    if (!s) return;
    if (keys.includes(k)) {
      keys = keys.filter((x) => x !== k);
      return;
    }
    // Money and rates need different axes: picking the other kind starts a new chart.
    keys = s.kind === kind || keys.length === 0 ? [...keys, k] : [k];
    if (s.kind === "rate" && type === "stacked") type = "line";
  }
  function open(c: SavedChart) {
    keys = sameKind(c.keys);
    type = c.type;
    name = c.name;
    note = "";
  }
  function save() {
    const n = name.trim();
    if (!n) { note = "Give the chart a name first."; return; }
    if (!keys.length) { note = "Pick at least one figure."; return; }
    saved = upsertChart(saved, { name: n, keys, type });
    saveCharts(saved);
    note = `Saved "${n}".`;
  }
  async function copyCsv() {
    try {
      await navigator.clipboard.writeText(chartCsv(years, keys));
      note = "Copied the figures as CSV. Paste them into a spreadsheet.";
    } catch {
      note = "Could not reach the clipboard.";
    }
  }
  function remove(n: string) {
    saved = removeChart(saved, n);
    saveCharts(saved);
  }
  function pointAt(e: MouseEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const x = ((e.clientX - r.left) / Math.max(1, r.width)) * W;
    const plot = W - 80;
    const i = Math.round(((x - 56) / Math.max(1, plot)) * Math.max(1, years.length - 1));
    hover = years.length ? Math.min(years.length - 1, Math.max(0, i)) : null;
  }
</script>

<div class="cb" data-testid="chart-builder">
  <div class="lib">
    <span class="muted">Charts:</span>
    {#each STARTER_CHARTS as c}
      <button type="button" class="chip" onclick={() => open(c)}>{c.name}</button>
    {/each}
    {#each saved as c}
      <span class="mine">
        <button type="button" class="chip" onclick={() => open(c)}>{c.name}</button>
        <button type="button" class="x" aria-label={`Delete chart ${c.name}`} onclick={() => remove(c.name)}>×</button>
      </span>
    {/each}
  </div>

  <div class="body">
    <fieldset class="pick" aria-label="Figures to chart">
      <legend>Figures</legend>
      {#each SERIES as s}
        <label class:off={keys.length > 0 && s.kind !== kind}>
          <input type="checkbox" checked={keys.includes(s.key)} onchange={() => toggle(s.key)} />
          {s.label}{#if s.kind === "rate"} <small>(rate)</small>{/if}
        </label>
      {/each}
    </fieldset>

    <div class="main">
      <div class="tb-seg" role="group" aria-label="Chart type">
        <button type="button" aria-pressed={type === "line"} onclick={() => (type = "line")}>Lines</button>
        <button type="button" aria-pressed={type === "bars"} onclick={() => (type = "bars")}>Bars</button>
        <button type="button" aria-pressed={type === "stacked"} disabled={kind === "rate"} onclick={() => (type = "stacked")}>Stacked</button>
        <button type="button" aria-pressed={table} onclick={() => (table = !table)}>Table</button>
      </div>

      {#if keys.length === 0}
        <p class="hint">Pick one or more figures on the left.</p>
      {:else}
        <div class="tb-legend" data-testid="cb-legend">
          {#each keys as k}<span><i style={`background:${color(k)}`}></i>{seriesByKey(k)?.label}</span>{/each}
        </div>
        <div class="tb-chart">
          <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`Chart of ${keys.map((k) => seriesByKey(k)?.label).join(", ")} by year`} onmousemove={pointAt} onmouseleave={() => (hover = null)}>
            {#each geo.ticks as t}
              <line x1="56" x2={W} y1={t.y} y2={t.y} stroke="var(--grid)" />
              <text x="50" y={t.y + 4} text-anchor="end" class="ax">{axis(t.value)}</text>
            {/each}
            {#each geo.bars as b}
              <rect x={b.x} y={b.y} width={b.w} height={Math.max(0, b.h)} fill={color(b.key)} rx="1" />
            {/each}
            {#each geo.lines as l}
              <polyline points={l.points} fill="none" stroke={color(l.key)} stroke-width="2" />
            {/each}
            {#each geo.xLabels as x}
              <text x={x.x} y={H - 2} text-anchor="middle" class="ax">{x.year}</text>
            {/each}
          </svg>
          {#if hover !== null && years[hover]}
            <div class="tb-tip tip" data-testid="cb-tip">
              <div class="tb-tip-h">{years[hover].year} · age {years[hover].age}</div>
              {#each keys as k}
                <div class="tb-tip-r"><span class="tb-key" style={`background:${color(k)}`}></span>{seriesByKey(k)?.label} <b>{fmt(seriesByKey(k)!.get(years[hover]))}</b></div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      {#if table && keys.length}
        <div class="tb-tablewrap">
          <table class="tb-table" data-testid="cb-table">
            <thead><tr><th>Year</th><th>Age</th>{#each keys as k}<th>{seriesByKey(k)?.label}</th>{/each}</tr></thead>
            <tbody>
              {#each years as y}
                <tr><td>{y.year}</td><td>{y.age}</td>{#each keys as k}<td>{fmt(seriesByKey(k)!.get(y))}</td>{/each}</tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}

      <div class="save">
        <input placeholder="Chart name" aria-label="Chart name" bind:value={name} />
        <button type="button" onclick={save}>Save chart</button>
        <button type="button" disabled={!keys.length} onclick={copyCsv}>Copy as CSV</button>
        {#if note}<span class="muted" role="status">{note}</span>{/if}
      </div>
    </div>
  </div>
</div>

<style>
  .cb { display: grid; gap: 12px; }
  .lib { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .mine { display: inline-flex; align-items: center; }
  .x { border: none; background: none; padding: 0 4px; color: var(--muted); }
  .body { display: grid; grid-template-columns: 230px 1fr; gap: 16px; align-items: start; }
  .pick { border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px 10px; display: grid; gap: 4px; margin: 0; }
  .pick legend { font-size: 11px; color: var(--muted); padding: 0 4px; }
  .pick label { font-size: 12.5px; display: flex; gap: 6px; align-items: center; }
  .pick label.off { color: var(--muted); }
  .main { display: grid; gap: 10px; min-width: 0; }
  .ax { font-size: 10px; fill: var(--muted); }
  .tip { top: 8px; right: 8px; }
  .save { display: flex; gap: 8px; align-items: center; }
  .muted { color: var(--muted); font-size: 12px; }
  .hint { color: var(--muted); }
</style>
