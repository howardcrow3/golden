<script lang="ts">
  import { simulatedFuture, simulatedFutures, type FutureDetail, type Invoke, type SimulatedFutures } from "./api";
  import { amountsHidden, formatCents, formatPercent } from "./money";
  import ScreenTiles, { type ScreenTile } from "./ScreenTiles.svelte";
  import PanelHead from "./PanelHead.svelte";
  import { barHeights, groupOf, outcome, parseRuns, rankWords, shortMoney, sparkPoints } from "./futuresView";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();

  let view = $state<SimulatedFutures | null>(null);
  let error = $state("");
  let loading = $state(true);
  /** What the form asks for; null means the default. */
  let runs = $state<number | null>(null);
  let seed = $state<number | null>(null);
  let runsText = $state("");
  let seedText = $state("");
  let group = $state(-1);
  /** Position in `view.futures` of the future being looked at. */
  let picked = $state(-1);
  let detail = $state<FutureDetail | null>(null);
  let detailError = $state("");
  let showAll = $state(false);
  const LIST = 40;

  async function load() {
    loading = true;
    error = "";
    try {
      const v = await simulatedFutures(runs, seed, invoke);
      view = v;
      group = groupOf(v, v.median);
      pick(v.median, v);
    } catch (e) {
      view = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  /** Bumped on every pick, so a slow answer for an earlier pick is dropped. */
  let ticket = 0;
  async function pick(pos: number, v: SimulatedFutures | null = view) {
    if (!v || pos < 0 || pos >= v.futures.length) return;
    picked = pos;
    detailError = "";
    const mine = ++ticket;
    const trial = v.futures[pos].trial;
    try {
      const d = await simulatedFuture(runs, seed, trial, invoke);
      if (mine === ticket) detail = d;
    } catch (e) {
      detail = null;
      detailError = e instanceof Error ? e.message : String(e);
    }
  }

  function jump(pos: number) {
    if (!view) return;
    group = groupOf(view, pos);
    showAll = false;
    pick(pos);
  }

  function rerun(e: Event) {
    e.preventDefault();
    const r = parseRuns(runsText);
    const s = parseRuns(seedText);
    if (Number.isNaN(r) || Number.isNaN(s)) {
      error = "Runs and seed: enter whole numbers, or leave a box empty for the default.";
      return;
    }
    runs = r;
    seed = s;
    load();
  }

  function reset() {
    runsText = "";
    seedText = "";
    runs = null;
    seed = null;
    load();
  }

  // Birth dates and other details saved in Settings > Family redraw this screen.
  $effect(() => {
    load();
    const again = () => void load();
    window.addEventListener("golden:household-saved", again);
    return () => window.removeEventListener("golden:household-saved", again);
  });

  const BAR_H = 120;
  let heights = $derived(view ? barHeights(view.groups.map((g) => g.members.length), BAR_H) : []);
  let ageHeights = $derived(view ? barHeights(view.depletionAges.map((a) => a.count), 70) : []);
  let members = $derived(view && group >= 0 ? view.groups[group].members : []);
  let shown = $derived(showAll ? members : members.slice(0, LIST));
  /** Sparklines in a list share one scale: the group's tallest. */
  let maxBalance = $derived(view ? Math.max(1, ...members.map((p) => Math.max(0, ...view!.futures[p].balances))) : 1);
  let medianBalances = $derived(view ? view.futures[view.median].balances : []);
  let detailMax = $derived(detail ? Math.max(1, ...detail.summary.balances, ...medianBalances) : 1);
  const money = (c: number) => formatCents(c, { whole: true });
  const short = (c: number) => (amountsHidden() ? money(c) : shortMoney(c));
  const ending = (f: { depletedAge: number | null; finalCents: number }) => (f.depletedAge !== null ? `Ran out at ${f.depletedAge}` : money(f.finalCents));
  let tiles = $derived.by((): ScreenTile[] => {
    if (!view) return [];
    const out = view.depletionAges.reduce((s, a) => s + a.count, 0);
    const med = view.futures[view.median], worst = view.futures[view.worst], best = view.futures[view.best];
    return [
      { key: "rate", icon: "island", inverse: true, value: formatPercent(view.successRate, 0), label: `Last to age ${view.horizonAge}`, note: `of ${view.runs.toLocaleString()} simulated futures` },
      { key: "median", icon: "chart-line", tone: "accent", value: med ? ending(med) : "—", label: "Typical future ends with", note: "in today's dollars" },
      { key: "worst", icon: "chart-line-down", tone: "danger", value: worst ? ending(worst) : "—", label: "Worst future", note: best ? `Best ends with ${short(best.finalCents)}` : "", noteTone: "ok" },
      { key: "ranout", icon: "hourglass", tone: out ? "warn" : "ok", value: out.toLocaleString(), label: out === 1 ? "Future ran out" : "Futures ran out",
        note: out && view.medianDepletionAge !== null ? `most often around age ${view.medianDepletionAge}` : "none before the end of the plan", noteTone: out ? "warn" : "ok" },
    ];
  });
</script>

<section class="futures" aria-label="Simulated futures" data-testid="futures">
  <header class="top">
    <div>
      <h1>Simulated futures</h1>
      <p class="sub">Your plan run through hundreds of different markets. Pick any future to see what happened, year by year.</p>
    </div>
    {#if view}
      <div class="tb-seg" role="group" aria-label="Jump to a future">
        <button type="button" onclick={() => jump(view!.worst)} aria-pressed={picked === view.worst}>Worst</button>
        <button type="button" onclick={() => jump(view!.median)} aria-pressed={picked === view.median}>Median</button>
        <button type="button" onclick={() => jump(view!.best)} aria-pressed={picked === view.best}>Best</button>
      </div>
    {/if}
  </header>
  <ScreenTiles {tiles} label="Futures at a glance" testid="futures-tiles" />

  {#if view?.example}
    <p class="banner" data-testid="futures-example">
      These are the <b>example plan's</b> futures, using Golden's default assumptions.
      <button type="button" class="link" onclick={() => onnavigate?.("Retirement")}>Enter your own household</button> to see yours.
    </p>
  {/if}

  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if loading && !view}<p class="muted">Running the futures…</p>{/if}

  {#if view}
    <div class="card assumptions">
      <PanelHead icon="sliders-horizontal" title="How the futures are drawn" />
      <p class="muted">
        Each future draws a different market return every year: on average
        <b>{formatPercent(view.realReturn)}</b> after inflation, swinging by about <b>{formatPercent(view.volatility)}</b> a year.
        <span class="tag">Assumption</span>
        <button type="button" class="link" onclick={() => onnavigate?.("Retirement")}>Change assumptions</button>
      </p>
      <form class="runs" onsubmit={rerun}>
        <label>Futures to run
          <input bind:value={runsText} inputmode="numeric" placeholder={`${view.defaultRuns} (default)`} aria-label="Futures to run" />
        </label>
        <label>Seed
          <input bind:value={seedText} inputmode="numeric" placeholder={`${view.defaultSeed} (default)`} aria-label="Seed" />
        </label>
        <button type="submit">Run again</button>
        {#if runs !== null || seed !== null}<button type="button" onclick={reset}>Use defaults</button>{/if}
        <span class="muted small">The same number of futures and seed always give the same answer.</span>
      </form>
    </div>

    <div class="grid2">
      <div class="card pad">
        <PanelHead icon="chart-bar" title="How the futures end" />
        <p class="muted small">Savings left at age {view.horizonAge}, in today's dollars. Each bar starts at the amount under it. Pick a bar to see those futures.</p>
        <div class="bars" role="listbox" aria-label="Futures by how they end">
          {#each view.groups as g, i (g.label)}
            <button
              type="button"
              role="option"
              aria-selected={group === i}
              class="bar"
              class:out={g.ranOut}
              class:sel={group === i}
              title={`${g.label}: ${g.members.length} futures`}
              aria-label={`${g.label}: ${g.members.length} futures`}
              onclick={() => {
                group = i;
                showAll = false;
                if (g.members.length) pick(g.members[Math.floor(g.members.length / 2)]);
              }}
            >
              <span class="count num">{g.members.length}</span>
              <span class="fill" style={`height:${heights[i]}px`}></span>
              <span class="lbl">{g.ranOut ? "Ran out" : short(g.fromCents)}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="card pad">
        <PanelHead icon="hourglass" tone="danger" title="When money runs out" />
        {#if view.depletionAges.length === 0}
          <p class="muted" data-testid="no-depletion">No simulated future ran out of money before age {view.horizonAge}.</p>
        {:else}
          <p class="muted small">
            {view.depletionAges.reduce((s, a) => s + a.count, 0)} futures ran out, most often around age
            <b>{view.medianDepletionAge}</b>.
          </p>
          <div class="ages" aria-label="Futures that ran out, by age">
            {#each view.depletionAges as a, i (a.age)}
              <div class="age" title={`Age ${a.age}: ${a.count}`}>
                <span class="fill out" style={`height:${ageHeights[i]}px`}></span>
                {#if i === 0 || i === view.depletionAges.length - 1 || a.age % 5 === 0}<span class="lbl">{a.age}</span>{/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    <div class="grid2 main">
      <div class="card pad list">
        <h2>{group >= 0 ? view.groups[group].label : "Futures"} <span class="muted small">({members.length})</span></h2>
        {#if members.length === 0}
          <p class="muted">No futures ended here.</p>
        {:else}
          <ul>
            {#each shown as pos (pos)}
              {@const f = view.futures[pos]}
              <li>
                <button type="button" class="row" class:sel={picked === pos} onclick={() => pick(pos)} data-testid="future-row">
                  <span class="name">Future {f.trial}</span>
                  <svg viewBox="0 0 120 28" class="spark" aria-hidden="true">
                    <polyline points={sparkPoints(f.balances, 120, 26, maxBalance)} fill="none" stroke={f.depletedYear !== null ? "var(--danger)" : "var(--accent)"} stroke-width="1.5" />
                  </svg>
                  <span class="end num" class:bad={f.depletedAge !== null}>{f.depletedAge !== null ? `Ran out at ${f.depletedAge}` : short(f.finalCents)}</span>
                </button>
              </li>
            {/each}
          </ul>
          {#if members.length > shown.length}
            <button type="button" class="link" onclick={() => (showAll = true)}>Show all {members.length}</button>
          {/if}
        {/if}
      </div>

      <div class="card pad detail" data-testid="future-detail">
        {#if detailError}<p class="err" role="alert">{detailError}</p>{/if}
        {#if detail}
          {@const s = detail.summary}
          <h2>
            Future {s.trial}
            <span class="tag">{rankWords(s.percentile)}</span>
          </h2>
          <p class="fig small-fig">
            <b class="num" class:bad={s.depletedAge !== null}>{outcome(s.depletedAge, money(s.finalCents))}</b>
          </p>
          <svg viewBox="0 0 800 224" class="big" role="img" aria-label="This future's savings against the median future">
            <line x1="0" x2="800" y1="200" y2="200" class="axisline" />
            <text x="0" y="218" class="axis">Age {detail.rows[0]?.age}</text>
            <text x="800" y="218" class="axis" text-anchor="end">Age {detail.rows[detail.rows.length - 1]?.age}</text>
            <text x="2" y="12" class="axis">{short(detailMax)}</text>
            <polyline points={sparkPoints(medianBalances, 800, 196, detailMax)} transform="translate(0 4)" fill="none" stroke="var(--muted)" stroke-width="1.5" stroke-dasharray="5 4" />
            <polyline points={sparkPoints(s.balances, 800, 196, detailMax)} transform="translate(0 4)" fill="none" stroke={s.depletedYear !== null ? "var(--danger)" : "var(--accent)"} stroke-width="2.5" />
          </svg>
          <p class="legend muted small">
            <svg class="key" viewBox="0 0 16 4" aria-hidden="true"><line x1="0" x2="16" y1="2" y2="2" stroke={s.depletedYear !== null ? "var(--danger)" : "var(--accent)"} stroke-width="3" /></svg> This future
            <svg class="key" viewBox="0 0 16 4" aria-hidden="true"><line x1="0" x2="16" y1="2" y2="2" stroke="var(--muted)" stroke-width="2" stroke-dasharray="4 3" /></svg> Median future
          </p>
          <ul class="story" data-testid="future-story">
            {#each detail.story as line (line)}<li>{line}</li>{/each}
          </ul>
          <details>
            <summary>Year by year</summary>
            <div class="tablewrap">
              <table>
                <thead>
                  <tr><th>Year</th><th>Age</th><th>Market</th><th>Start</th><th>Income</th><th>Spending</th><th>Taxes</th><th>Withdrawals</th><th>End</th></tr>
                </thead>
                <tbody>
                  {#each detail.rows as r (r.year)}
                    <tr class:short={r.short}>
                      <td>{r.year}</td><td>{r.age}</td>
                      <td class="num" class:bad={r.marketReturn < 0}>{formatPercent(r.marketReturn)}</td>
                      <td class="num">{money(r.startCents)}</td>
                      <td class="num">{money(r.incomeCents)}</td>
                      <td class="num">{money(r.spendingCents)}</td>
                      <td class="num">{money(r.taxesCents)}</td>
                      <td class="num">{money(r.withdrawalsCents)}</td>
                      <td class="num">{money(r.endCents)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </details>
        {:else if !detailError}
          <p class="muted">Pick a future to see it year by year.</p>
        {/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .futures { display: grid; gap: 14px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; }
  h2 { margin: 0 0 6px; font-size: 14px; color: var(--ink); display: flex; align-items: center; gap: 8px; }
  .fig { display: flex; align-items: baseline; gap: 10px; margin: 0; flex-wrap: wrap; }
  .fig b { font-size: 30px; color: var(--ink); letter-spacing: -0.035em; font-weight: 600; }
  .small-fig b { font-size: 20px; }
  .muted { color: var(--muted); font-size: 12.5px; margin: 0; }
  .small { font-size: 12px; }
  .num { font-variant-numeric: tabular-nums; }
  .bad, .fig b.bad { color: var(--danger); }
  .err { color: var(--danger); }
  .pad { min-width: 0; }
  .assumptions { display: grid; gap: 8px; }
  .assumptions :global(.phead) { margin-bottom: 4px; }
  .banner { margin: 0; padding: 8px 12px; border-radius: var(--r-md); background: var(--accent-soft); color: var(--ink); font-size: 13px; }
  .tag { font-size: 10.5px; font-weight: 500; padding: 1px 6px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); }
  .link { all: unset; color: var(--ink); text-decoration: underline; cursor: pointer; font-size: 12.5px; }
  .runs { display: flex; gap: 10px; align-items: end; flex-wrap: wrap; }
  .runs label { display: flex; flex-direction: column; gap: 2px; font-size: 12px; color: var(--muted); }
  .runs input { width: 140px; }
  .grid2 { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 14px; }
  .grid2.main { grid-template-columns: minmax(0, 340px) minmax(0, 1fr); }
  @media (max-width: 900px) { .grid2, .grid2.main { grid-template-columns: 1fr; } }
  .bars { display: flex; align-items: flex-end; gap: 4px; height: 170px; overflow: hidden; }
  .bars .bar { min-width: 0; }
  .bar { all: unset; flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; height: 100%; cursor: pointer; border-radius: 4px; padding: 0 1px; }
  .bar:focus-visible { outline: 2px solid var(--accent); }
  .bar .fill { width: 100%; background: linear-gradient(180deg, var(--accent), color-mix(in srgb, var(--accent) 55%, transparent)); border-radius: 6px 6px 2px 2px; opacity: 0.55; transition: opacity 0.15s; }
  .bar.out .fill, .age .fill.out { background: var(--danger); }
  .bar.sel .fill, .bar:hover .fill { opacity: 1; }
  .bar .count { font-size: 10.5px; color: var(--muted); margin-bottom: 2px; }
  .bar .lbl { font-size: 10px; color: var(--muted); margin-top: 4px; white-space: nowrap; overflow: hidden; text-overflow: clip; max-width: 100%; height: 14px; }
  .axis { font-size: 11px; fill: var(--muted); }
  .axisline { stroke: var(--grid); }
  .ages { display: flex; align-items: flex-end; gap: 2px; height: 96px; padding-bottom: 16px; }
  .age { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; height: 100%; position: relative; }
  .age .fill { width: 100%; border-radius: 2px 2px 0 0; opacity: 0.8; }
  .age .lbl { position: absolute; bottom: -16px; font-size: 10px; color: var(--muted); }
  .list ul { list-style: none; margin: 0; padding: 0; max-height: 520px; overflow: auto; }
  .row { all: unset; display: grid; grid-template-columns: 80px 120px 1fr; gap: 8px; align-items: center; width: 100%; padding: 5px 6px; border-radius: 6px; cursor: pointer; font-size: 12.5px; box-sizing: border-box; }
  .row:hover { background: var(--hover); }
  .row.sel { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .row:focus-visible { outline: 2px solid var(--accent); }
  .row .end { text-align: right; color: var(--ink); }
  .spark { width: 120px; height: 28px; }
  .big { width: 100%; height: auto; display: block; margin: 6px 0 2px; }
  .legend { display: flex; gap: 6px; align-items: center; }
  .key { width: 16px; height: 4px; margin-left: 6px; }
  .story { margin: 8px 0; padding-left: 18px; font-size: 13px; color: var(--body); display: grid; gap: 4px; }
  details summary { cursor: pointer; font-size: 13px; color: var(--ink); }
  .tablewrap { overflow: auto; max-height: 420px; }
  table { border-collapse: collapse; width: 100%; font-size: 12px; margin-top: 6px; }
  th, td { padding: 4px 6px; text-align: right; border-bottom: 1px solid var(--grid); white-space: nowrap; }
  th:first-child, td:first-child { text-align: left; }
  th { color: var(--muted); font-weight: 500; position: sticky; top: 0; background: var(--raised); }
  tr.short td { color: var(--danger); }
</style>
