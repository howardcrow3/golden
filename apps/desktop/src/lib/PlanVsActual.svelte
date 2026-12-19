<script lang="ts">
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { getPlanVsActual, savePlanVsActual, type Invoke, type PlanVsActual } from "./api";
  import { amountsHidden, formatCents, formatPercent } from "./money";
  import { band, chartPoints, headline, line, niceTicks, parseRate, scales, startReason } from "./planActual";
  import { shortMoney } from "./futuresView";
  import { Autosave } from "./autosave.svelte";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();

  let v = $state<PlanVsActual | null>(null);
  let error = $state("");
  let formError = $state("");
  let loading = $state(true);
  let startText = $state("");
  let inflationText = $state("");
  let editing = $state(false);
  let span = $state<"sofar" | "10" | "all" | null>(null);
  /** So far when there is history to look at, else the next ten years. */
  let shownSpan = $derived(span ?? (v && v.months.length > 1 ? "sofar" : "10"));
  let hover = $state(-1);

  async function load() {
    loading = true;
    error = "";
    try {
      v = await getPlanVsActual(invoke);
    } catch (e) {
      v = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  // Birth dates and other details saved in Settings > Family redraw this screen.
  $effect(() => {
    load();
    const again = () => void load();
    window.addEventListener("golden:household-saved", again);
    return () => window.removeEventListener("golden:household-saved", again);
  });

  function openForm() {
    if (!v) return;
    startText = v.startSource === "chosen" ? v.start : "";
    inflationText = v.inflation === v.defaultInflation ? "" : String(Math.round(v.inflation * 1000) / 10);
    formError = "";
    editing = true;
  }

  // The settings save as you edit (no Save button); Done closes them.
  const autosave = new Autosave(save);
  async function done() {
    if (autosave.pending) await autosave.flush();
    if (!formError) editing = false;
  }

  async function save() {
    formError = "";
    const inflation = parseRate(inflationText);
    if (Number.isNaN(inflation)) {
      formError = "Inflation: enter a yearly percent like 2.5, or leave it empty for the default.";
      return;
    }
    try {
      await savePlanVsActual({ start: startText.trim() || null, inflation }, invoke);
      await load();
    } catch (err) {
      formError = err instanceof Error ? err.message : String(err);
    }
  }

  async function useDefaults() {
    try {
      await savePlanVsActual({ start: null, inflation: null }, invoke);
      editing = false;
      await load();
    } catch (err) {
      formError = err instanceof Error ? err.message : String(err);
    }
  }

  const W = 760;
  const H = 260;
  let pts = $derived(v ? chartPoints(v, shownSpan === "sofar" ? 0 : shownSpan === "10" ? 10 : null) : []);
  let checkIns = $derived(v ? v.checkIns.map((c) => ({ t: Date.parse(`${c.date}T00:00:00Z`), v: c.savingsCents, c })) : []);
  let s = $derived(scales(pts, W, H, checkIns.map((c) => c.v)));
  let actual = $derived(pts.filter((p) => p.actual !== null).map((p) => ({ t: p.t, v: p.actual as number })));
  let todayX = $derived(actual.length ? s.x(actual[actual.length - 1].t) : 0);
  let ticks = $derived.by(() => {
    if (pts.length < 2) return [] as { x: number; label: string }[];
    const y0 = new Date(s.t0).getUTCFullYear();
    const y1 = new Date(s.t1).getUTCFullYear();
    const out: { x: number; label: string }[] = [];
    if (s.t1 - s.t0 < 3 * 365.25 * 864e5) {
      // Short spans: a tick every quarter.
      const MON = ["Jan", "Apr", "Jul", "Oct"];
      for (let y = y0; y <= y1; y++)
        for (let q = 0; q < 4; q++) {
          const t = Date.UTC(y, q * 3, 1);
          if (t > s.t0 && t <= s.t1) out.push({ x: s.x(t), label: `${MON[q]} ${y}` });
        }
      return out;
    }
    const step = Math.max(1, Math.ceil((y1 - y0 + 1) / 8));
    for (let y = y0 + 1; y <= y1; y += step) out.push({ x: s.x(Date.UTC(y, 0, 1)), label: String(y) });
    if (out.length === 0) out.push({ x: 0, label: String(y0) });
    return out;
  });
  let yTicks = $derived(niceTicks(s.max).map((c) => ({ y: s.y(c), label: amountsHidden() ? "•••" : shortMoney(c) })));
  let shown = $derived(hover >= 0 && hover < pts.length ? pts[hover] : actual.length ? pts[actual.length - 1] : pts[0]);

  function onMove(e: PointerEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    if (r.width === 0) return;
    const x = ((e.clientX - r.left) / r.width) * W;
    let best = 0;
    pts.forEach((p, i) => {
      if (Math.abs(s.x(p.t) - x) < Math.abs(s.x(pts[best].t) - x)) best = i;
    });
    hover = best;
  }
  const money = (c: number) => formatCents(c, { whole: true });
  const dateOf = (t: number) => new Date(t).toISOString().slice(0, 10);
</script>

<section class="pva" aria-label="Plan vs actual" data-testid="plan-vs-actual">
  <header class="top">
    <div>
      <h1>Plan vs actual</h1>
      <p class="sub">Your real savings, month by month, against the path your plan expected.</p>
      {#if v && v.status !== "no data"}
        <p class="fig" data-testid="pva-headline">
          {#if v.status === "on track"}
            <b>On track</b>
          {:else}
            <b class="num" class:good={v.status === "ahead"} class:bad={v.status === "behind"}>{money(Math.abs(v.aheadCents))}</b>
          {/if}
          <span class="muted">
            {v.status === "on track" ? "with the plan" : headline(v)}
            {#if v.status !== "on track"}({v.aheadShare >= 0 ? "+" : "−"}{formatPercent(Math.abs(v.aheadShare))}){/if}
            {v.withinRange ? "· inside the plan's usual range" : "· outside the plan's usual range"}
          </span>
        </p>
      {:else if v}
        <p class="muted" data-testid="pva-nodata">The plan's path is drawn below. Your actual line appears once Golden has balances to compare.</p>
      {/if}
    </div>
    {#if v}
      <div class="tb-seg" role="group" aria-label="How far ahead to show">
        {#if v.months.length > 1}<button type="button" aria-pressed={shownSpan === "sofar"} onclick={() => (span = "sofar")}>So far</button>{/if}
        <button type="button" aria-pressed={shownSpan === "10"} onclick={() => (span = "10")}>Next 10 years</button>
        <button type="button" aria-pressed={shownSpan === "all"} onclick={() => (span = "all")}>Whole plan</button>
      </div>
    {/if}
  </header>

  {#if v?.example}
    <p class="banner" data-testid="pva-example">
      The plan line is Golden's <b>example plan</b>, using default assumptions.
      <button type="button" class="link" onclick={() => onnavigate?.("Retirement")}>Enter your own household</button> to compare against yours.
    </p>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if loading && !v}<p class="muted">Comparing…</p>{/if}

  {#if v}
    <div class="card chartcard">
      <div class="chartcol">
        <TbPanelHead icon="chart-line-up" title="Your savings against the plan" sub="Cash, investments and retirement accounts" />
        <div class="legend">
          {#if actual.length}<span><svg class="key" viewBox="0 0 16 4" aria-hidden="true"><line x1="0" x2="16" y1="2" y2="2" class="actual" /></svg>Your savings</span>{/if}
          <span><svg class="key" viewBox="0 0 16 4" aria-hidden="true"><line x1="0" x2="16" y1="2" y2="2" class="plan" /></svg>The plan</span>
          <span><i class="sq"></i>Usual range (10th to 90th percentile)</span>
          {#if checkIns.length}<span><i class="dot"></i>Your check-ins</span>{/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <svg viewBox={`0 0 ${W} ${H + 22}`} role="img" aria-label="Your savings against the plan's path" onpointermove={onMove} onpointerleave={() => (hover = -1)}>
          {#each yTicks as t (t.label)}
            <line x1="0" x2={W} y1={t.y} y2={t.y} class="grid" />
            <text x="2" y={t.y - 3} class="axis">{t.label}</text>
          {/each}
          <polygon points={band(pts, s)} class="band" />
          <polyline points={line(pts.map((p) => ({ t: p.t, v: p.plan })), s)} class="plan" />
          {#if actual.length > 1}
            <polyline points={line(actual, s)} class="actual" data-testid="pva-actual" />
          {/if}
          {#each actual.slice(-1) as a (a.t)}<circle cx={s.x(a.t)} cy={s.y(a.v)} r="4" class="now" />{/each}
          {#each checkIns as c (c.c.date)}<circle cx={s.x(c.t)} cy={s.y(c.v)} r="3.5" class="check"><title>{c.c.date}: {money(c.v)}</title></circle>{/each}
          {#if actual.length}<line x1={todayX} x2={todayX} y1="0" y2={H} class="today" />{/if}
          {#if hover >= 0 && pts[hover]}<line x1={s.x(pts[hover].t)} x2={s.x(pts[hover].t)} y1="0" y2={H} class="scrub" />{/if}
          {#each ticks.filter((t) => t.x > 18 && t.x < W - 18) as t (t.label)}<text x={t.x} y={H + 16} class="axis" text-anchor="middle">{t.label}</text>{/each}
        </svg>
        <p class="note">
          Started {v.start}, {startReason(v.startSource)}, from {money(v.startSavingsCents)} of savings (cash, investments and retirement accounts).
          The plan's figures are grown by {formatPercent(v.inflation)} inflation a year to compare with real balances.
          <span class="tag">{v.startSource === "chosen" || v.inflation !== v.defaultInflation ? "Your settings" : "Default assumptions"}</span>
          <button type="button" class="link" onclick={openForm}>Change</button>
        </p>
      </div>
      <aside class="panel" aria-label="The selected date">
        {#if shown}
          <h3>{dateOf(shown.t)}</h3>
          <dl>
            {#if shown.actual !== null}<div><dt>Your savings</dt><dd class="num">{money(shown.actual)}</dd></div>{/if}
            <div><dt>The plan</dt><dd class="num">{money(shown.plan)}</dd></div>
            {#if shown.actual !== null}
              <div><dt>Difference</dt><dd class="num" class:good={shown.actual >= shown.plan} class:bad={shown.actual < shown.plan}>{shown.actual >= shown.plan ? "+" : "−"}{money(Math.abs(shown.actual - shown.plan))}</dd></div>
            {/if}
            <div><dt>Usual range</dt><dd class="num small">{money(shown.low)} to {money(shown.high)}</dd></div>
          </dl>
        {/if}
        {#if v.months.length === 0}
          <p class="muted small">To draw your line, import statements or add your accounts.</p>
          <div class="acts">
            <button type="button" onclick={() => onnavigate?.("Documents")}>Import statements</button>
            <button type="button" onclick={() => onnavigate?.("Net worth")}>Add accounts</button>
          </div>
        {/if}
      </aside>
    </div>

    {#if editing}
      <form class="card form" oninput={() => autosave.schedule()} onsubmit={(e) => { e.preventDefault(); void done(); }} aria-label="Plan vs actual settings">
        <label>Start date
          <input type="date" bind:value={startText} aria-label="Start date" />
          <span class="muted small">Empty uses {v.defaultStart} ({startReason(v.startSource === "chosen" ? "statements" : v.startSource)}).</span>
        </label>
        <label>Inflation a year (%)
          <input bind:value={inflationText} inputmode="decimal" placeholder={`${formatPercent(v.defaultInflation)} (default)`} aria-label="Inflation a year" />
        </label>
        <div class="acts">
          <button type="button" onclick={useDefaults}>Use defaults</button>
          <button type="submit">Done</button>
          <span class="muted small" data-testid="pva-save-state">{autosave.state === "saving" ? "Saving…" : autosave.state === "saved" && !formError ? "Saved" : ""}</span>
        </div>
        {#if formError}<p class="err" role="alert">{formError}</p>{/if}
      </form>
    {/if}

    {#if v.months.length > 1}
      <details class="card months">
        <summary>Month by month</summary>
        <table>
          <thead><tr><th>Month</th><th>Your savings</th><th>The plan</th><th>Difference</th><th>Net worth</th></tr></thead>
          <tbody>
            {#each [...v.months].reverse() as m (m.month)}
              <tr>
                <td>{m.month}</td>
                <td class="num">{money(m.actualCents)}</td>
                <td class="num">{money(m.planCents)}</td>
                <td class="num" class:good={m.actualCents >= m.planCents} class:bad={m.actualCents < m.planCents}>{m.actualCents >= m.planCents ? "+" : "−"}{money(Math.abs(m.actualCents - m.planCents))}</td>
                <td class="num">{money(m.netWorthCents)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </details>
    {/if}
  {/if}
</section>

<style>
  .pva { display: grid; gap: 14px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0 0 12px; }
  .fig { display: inline-flex; align-items: baseline; gap: 10px; margin: 0; flex-wrap: wrap; padding: 14px 18px; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .fig b { font-size: 30px; color: var(--ink); letter-spacing: -0.035em; font-weight: 600; }
  .fig b.good, .good { color: var(--ok); }
  .fig b.bad, .bad { color: var(--danger); }
  .muted { color: var(--muted); font-size: 12.5px; margin: 0; }
  .small { font-size: 12px; }
  .num { font-variant-numeric: tabular-nums; }
  .err { color: var(--danger); }
  .banner { margin: 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--ink); font-size: 13px; }
  .tag { font-size: 10.5px; font-weight: 500; padding: 1px 6px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); }
  .link { all: unset; color: var(--ink); text-decoration: underline; cursor: pointer; }
  .chartcard { display: grid; grid-template-columns: minmax(0, 1fr) 240px; gap: 16px; }
  @media (max-width: 860px) { .chartcard { grid-template-columns: 1fr; } }
  .chartcol { min-width: 0; }
  svg { width: 100%; height: auto; display: block; touch-action: none; }
  svg.key { width: 16px; height: 4px; display: inline-block; }
  .grid { stroke: var(--grid); stroke-width: 1; }
  .axis { font-size: 10.5px; fill: var(--muted); }
  .band { fill: var(--accent); opacity: 0.16; }
  .plan { fill: none; stroke: var(--muted); stroke-width: 1.8; stroke-dasharray: 5 4; }
  .actual { fill: none; stroke: var(--accent); stroke-width: 2.5; stroke-linejoin: round; filter: drop-shadow(0 4px 4px color-mix(in srgb, var(--accent) 30%, transparent)); }
  .now { fill: var(--accent); stroke: var(--surface); stroke-width: 2; }
  .check { fill: var(--surface); stroke: var(--ink); stroke-width: 1.5; }
  .today { stroke: var(--line); stroke-dasharray: 2 3; }
  .scrub { stroke: var(--ink); opacity: 0.25; }
  .legend { display: flex; flex-wrap: wrap; gap: 6px 14px; font-size: 12px; color: var(--body); margin-bottom: 6px; }
  .legend span { display: inline-flex; align-items: center; gap: 6px; }
  .legend i { display: inline-block; }
  .legend i.sq { width: 12px; height: 10px; background: var(--accent); opacity: 0.2; border-radius: 2px; }
  .legend i.dot { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--ink); }
  .note { font-size: 12px; color: var(--muted); margin: 8px 0 0; }
  .panel { padding: 14px 16px; border-radius: 14px; background: var(--sunken); box-shadow: var(--well); display: grid; gap: 10px; align-content: start; }
  .panel h3 { margin: 0; font-size: 13px; color: var(--ink); }
  dl { margin: 0; display: grid; }
  dl div { display: flex; justify-content: space-between; gap: 8px; padding: 6px 0; font-size: 12.5px; }
  dl div + div { border-top: 1px solid color-mix(in srgb, var(--line) 60%, transparent); }
  dt { color: var(--body); }
  dd { margin: 0; color: var(--ink); font-weight: 500; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; }
  .form { display: flex; gap: 14px; flex-wrap: wrap; align-items: end; }
  .form label { display: flex; flex-direction: column; gap: 3px; font-size: 12px; color: var(--muted); }
  .months summary { cursor: pointer; font-size: 13px; color: var(--ink); }
  table { border-collapse: collapse; width: 100%; font-size: 12.5px; margin-top: 6px; }
  th, td { padding: 5px 6px; text-align: right; border-bottom: 1px solid color-mix(in srgb, var(--line) 50%, transparent); }
  th:first-child, td:first-child { text-align: left; }
  th { color: var(--muted); font-weight: 500; }
</style>
