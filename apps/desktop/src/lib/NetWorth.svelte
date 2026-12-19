<script lang="ts">
  import { goTo } from "./goTo";
  import { onDataChange, PLAN, track } from "./dataChanges.svelte";
  import { fade } from "svelte/transition";
  import {
    getHousehold,
    familyTimeline,
    type LifeEvent,
    getNetWorthSeries,
    planNeedsSetup,
    runPlan,
    type Household,
    type Invoke,
    type NetWorthSeries,
    type QuickPlanResult,
    type SideFilter,
  } from "./api";
  import { GRAINS, GRAIN_LABEL, type Grain } from "./grain";
  import { amountsHidden, formatCents, formatPercent } from "./money";
  import NetWorthChart from "./NetWorthChart.svelte";
  import NetWorthAccounts from "./NetWorthAccounts.svelte";
  import SideSwitch from "./SideSwitch.svelte";
  import BalanceSheet from "./BalanceSheet.svelte";
  import PastBalances from "./PastBalances.svelte";
  import AddButtons from "./AddButtons.svelte";
  import {
    ASSET_COLORS,
    DEBT_COLORS,
    DEFAULT_PERIODS,
    fromFirstData,
    historyRows,
    markers as planMarkers,
    panelLines,
    projectionRows,
    taxMix,
    type NwRow,
  } from "./netWorthView";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();

  type View = "past" | "lifetime";
  let view = $state<View>("past");
  let grain = $state<Grain>("month");
  /** How far back: the grain's default, or 0 for since the first statement. */
  let all = $state(false);
  let owner = $state("all");
  let side = $state<SideFilter>("all");

  let series = $state<NetWorthSeries | null>(null);
  let plan = $state<QuickPlanResult | null>(null);
  let household = $state<Household | null>(null);
  let planNote = $state("");
  let error = $state("");
  let loading = $state(true);
  let selected = $state(0);
  /** Bumped after balances are edited below, to read the series again. */
  let version = $state(0);
  let pastOpen = $state(false);

  // The plan is the household's, so it only joins the unfiltered lifetime view.
  let filtered = $derived(owner !== "all" || side !== "all");

  $effect(() => {
    track("accounts", "transactions");
    const g = view === "lifetime" ? "year" : grain;
    const n = view === "lifetime" || all ? 0 : DEFAULT_PERIODS[g];
    const o = owner;
    const s = side;
    void version;
    loading = true;
    error = "";
    getNetWorthSeries(g, n, o, s, invoke)
      .then((r) => {
        series = r;
      })
      .catch((e) => {
        series = null;
        error = e instanceof Error ? e.message : String(e);
      })
      .finally(() => (loading = false));
  });


  let planAsked = $state(false);
  // Settings > Family, the plan, balances and goals change ages, milestones and the projection:
  // run it again (the series above follows accounts and transactions on its own).
  $effect(() =>
    onDataChange(PLAN, () => {
      planAsked = false;
      planNote = "";
    }),
  );
  $effect(() => {
    if (view !== "lifetime" || planAsked) return;
    planAsked = true;
    (async () => {
      try {
        household = await getHousehold(invoke);
        // Ages for the markers come from Settings > Family; older builds without it use the plan's.
        timeline = await familyTimeline(invoke).catch(() => null);
        if (await planNeedsSetup(invoke)) {
          planNote = "Set up your plan to see where your net worth is heading.";
          return;
        }
        plan = await runPlan(500, invoke);
      } catch (e) {
        planNote = `The projection couldn't run: ${e instanceof Error ? e.message : String(e)}`;
      }
    })();
  });

  let timeline = $state<LifeEvent[] | null>(null);
  let birthYear = $derived(household?.people[0]?.birthDate ? Number(household.people[0].birthDate.slice(0, 4)) : undefined);
  let past = $derived(series ? fromFirstData(historyRows(series, birthYear)) : []);
  let rows = $derived.by((): NwRow[] => {
    if (view !== "lifetime" || !plan || filtered || past.length === 0) return past;
    return [...past, ...projectionRows(plan, past[past.length - 1], household)];
  });
  let marks = $derived(view === "lifetime" && !filtered ? planMarkers(plan, household, timeline) : []);
  let todayIndex = $derived(Math.max(0, past.length - 1));
  // Land on today whenever the data changes.
  $effect(() => {
    void rows;
    selected = todayIndex;
  });

  let row = $derived(rows[Math.min(selected, rows.length - 1)] as NwRow | undefined);
  let prevRow = $derived(selected > 0 ? rows[selected - 1] : undefined);
  let lines = $derived(row ? panelLines(row, prevRow) : []);
  let first = $derived(rows[0]);
  let rangeChange = $derived(row && first ? row.netWorthCents - (first.netWorthCents - first.changeCents) : 0);

  // The big figure glides to the number under the cursor (and jumps when motion is reduced).
  let shown = $state(0);
  let frame = 0;
  $effect(() => {
    if (!row) return;
    const to = row.netWorthCents;
    const from = shown;
    const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || typeof requestAnimationFrame !== "function" || from === 0) {
      shown = to;
      return;
    }
    const start = performance.now();
    cancelAnimationFrame(frame);
    const step = (t: number) => {
      const k = Math.min(1, (t - start) / 260);
      shown = from + (to - from) * (1 - (1 - k) ** 3);
      if (k < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  });

  let assetClasses = $derived(series?.assetClasses ?? []);
  let debtClasses = $derived(series?.debtClasses ?? []);
  let legend = $derived([
    ...assetClasses.map((n, i) => ({ n, c: ASSET_COLORS[i], on: rows.some((r) => (r.assets[i] ?? 0) > 0) })),
    ...debtClasses.map((n, i) => ({ n, c: DEBT_COLORS[i], on: rows.some((r) => (r.debts[i] ?? 0) > 0) })),
  ].filter((l) => l.on));
  let mix = $derived(row ? taxMix(row) : []);
  let mixTotal = $derived(mix.reduce((a, m) => a + m.cents, 0));
  let rangeLabel = $derived(first && row ? `since ${first.head.replace(/^Week ending /, "")}` : "");
  let showOwners = $derived((series?.owners.length ?? 0) > 2);

  const fmt = (c: number | null | undefined) => (c === null || c === undefined ? "—" : formatCents(c, { whole: true }));
  const rate = (r: number | null | undefined) => (r === null || r === undefined || !isFinite(r) ? "—" : formatPercent(r, 2));
</script>

<div class="nwp">
  <div class="top">
    <div>
      <h1>Net worth</h1>
      <div class="add"><AddButtons /></div>
      {#if row}
        <p class="fig" aria-live="polite">
          <b class="num" data-testid="nw-figure">{amountsHidden() ? formatCents(0) : formatCents(Math.round(shown), { whole: true })}</b>
          <span class="chg" class:good={rangeChange >= 0} class:bad={rangeChange < 0}>
            {rangeChange >= 0 ? "↑" : "↓"} {formatCents(Math.abs(rangeChange), { whole: true })}
          </span>
          <span class="muted">{rangeLabel}{row.projected ? ` to ${row.head} (plan)` : selected < todayIndex ? ` to ${row.head}` : ""}</span>
        </p>
      {/if}
    </div>
    <div class="controls">
      <div class="tb-seg" role="group" aria-label="View">
        <button type="button" aria-pressed={view === "past"} onclick={() => (view = "past")}>Your history</button>
        <button type="button" aria-pressed={view === "lifetime"} onclick={() => (view = "lifetime")}>Lifetime with plan</button>
      </div>
      {#if view === "past"}
        <div class="tb-seg" role="group" aria-label="Grain">
          {#each GRAINS as g}
            <button type="button" aria-pressed={grain === g} onclick={() => (grain = g)}>{GRAIN_LABEL[g]}</button>
          {/each}
        </div>
        <div class="tb-seg" role="group" aria-label="How far back">
          <button type="button" aria-pressed={!all} onclick={() => (all = false)}>Recent</button>
          <button type="button" aria-pressed={all} onclick={() => (all = true)}>All</button>
        </div>
      {/if}
      {#if showOwners && series}
        <select bind:value={owner} aria-label="Whose">
          <option value="all">Everyone</option>
          {#each series.owners as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </select>
      {/if}
      {#if series?.business}<SideSwitch bind:value={side} />{/if}
    </div>
  </div>

  {#if error}<p class="err" role="alert">{error}</p>{/if}

  {#if rows.length}
    <section class="card chartcard">
      <div class="chartcol">
        <div class="legend" aria-label="Legend">
          {#each legend as l (l.n)}<span><i style={`background:${l.c}`}></i>{l.n}</span>{/each}
          <span><i class="ln"></i>Net worth</span>
          {#if rows.some((r) => r.projected)}<span><i class="ln dash"></i>Plan (median, 10th to 90th shaded)</span>{/if}
        </div>
        <NetWorthChart {rows} {assetClasses} {debtClasses} markers={marks} bind:selected onleave={() => (selected = todayIndex)} />
        {#if view === "lifetime"}
          {#if filtered}
            <p class="note">The plan covers the whole household, so it shows with Everyone{series?.business ? " and All" : ""} selected.</p>
          {:else if planNote}
            <p class="note">{planNote} {#if onnavigate && !plan}<button class="link" onclick={() => onnavigate?.("Retirement")}>Open Retirement</button>{/if}</p>
          {:else if !plan}
            <p class="note">Running your plan…</p>
          {:else}
            <p class="note">Past years come from your statements. Later years are your plan's median future. Your savings follow the plan, while your home, other assets and debts stay at today's values. A mortgage the plan knows about is paid down to zero.</p>
          {/if}
        {/if}
      </div>

      {#if row}
        <aside class="panel" aria-label="Details for the selected period">
          <input
            type="range"
            min="0"
            max={rows.length - 1}
            bind:value={selected}
            aria-label="Choose a period"
            style={`--p:${rows.length > 1 ? (selected / (rows.length - 1)) * 100 : 0}%`}
          />
          {#key row.key}
            <h3 in:fade={{ duration: 140 }}>{row.head}{#if row.projected}<span class="tag">Plan</span>{/if}</h3>
          {/key}
          <dl>
            {#each lines as l (l.label)}
              <div class:in={l.tone === "in"} class:out={l.tone === "out"} class:net={l.tone === "net"}>
                <dt>{l.label}</dt>
                <dd class="num">{l.rate !== undefined ? rate(l.rate) : fmt(l.cents)}</dd>
              </div>
            {/each}
            {#if row.lowCents !== undefined && row.highCents !== undefined}
              <div class="wide"><dt>Likely range</dt><dd class="num small">{fmt(row.lowCents)} to {fmt(row.highCents)}</dd></div>
            {/if}
          </dl>
          {#if mixTotal > 0}
            <div class="mix">
              <div class="mh">Tax treatment</div>
              <div class="mbar">
                {#each mix as m, i (m.label)}<i style={`width:${(m.cents / mixTotal) * 100}%;background:${[ASSET_COLORS[1], ASSET_COLORS[2], ASSET_COLORS[3]][i]}`}></i>{/each}
              </div>
              <ul>
                {#each mix as m, i (m.label)}
                  <li><i style={`background:${[ASSET_COLORS[1], ASSET_COLORS[2], ASSET_COLORS[3]][i]}`}></i>{m.label}<span class="num">{formatPercent(m.cents / mixTotal, 0)}</span></li>
                {/each}
              </ul>
            </div>
          {/if}
        </aside>
      {/if}
    </section>

    {#if series && view === "past"}
      <NetWorthAccounts accounts={series.accounts} {assetClasses} {debtClasses} rangeLabel={rangeLabel} />
    {/if}
    <details class="edit" ontoggle={(e) => { if (!(e.currentTarget as HTMLDetailsElement).open) version += 1; }}>
      <summary>Edit balances, holdings, groups and owners</summary>
      <BalanceSheet {invoke} />
    </details>
  {:else if !loading && !error}
    <section class="card empty">
      <p>Import a statement or add an account to see your net worth over time.</p>
      {#if onnavigate}<button onclick={() => onnavigate?.("Import")}>Import a statement</button>{/if}
      <button onclick={() => goTo("Add account")}>Add an account</button>
    </section>
  {/if}
  <details class="edit" data-testid="nw-past" ontoggle={(e) => (pastOpen = (e.currentTarget as HTMLDetailsElement).open)}>
    <summary>Past net worth: paste from a spreadsheet or copy out</summary>
    {#if pastOpen}<PastBalances {invoke} onchange={() => (version += 1)} />{/if}
  </details>
</div>

<style>
  .add { margin: 2px 0 8px; }
  .nwp { display: grid; gap: 14px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  h1 { margin: 0 0 2px; font-size: 13px; color: var(--muted); font-weight: 500; letter-spacing: 0.02em; text-transform: uppercase; }
  .fig { display: flex; align-items: baseline; gap: 10px; margin: 0; flex-wrap: wrap; }
  .fig b { font-size: 30px; color: var(--ink); letter-spacing: -0.035em; font-weight: 600; }
  .chg { font-size: 13px; font-variant-numeric: tabular-nums; font-weight: 500; }
  .good { color: var(--ok); }
  .bad { color: var(--danger); }
  .muted { color: var(--muted); font-size: 12.5px; }
  .num { font-variant-numeric: tabular-nums; }
  .controls { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .err { color: var(--danger); }
  .card { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); }
  .chartcard { display: grid; grid-template-columns: minmax(0, 1fr) 250px; gap: 0; }
  @media (max-width: 860px) { .chartcard { grid-template-columns: 1fr; } }
  .chartcol { padding: 12px 14px; min-width: 0; }
  .legend { display: flex; flex-wrap: wrap; gap: 6px 14px; font-size: 12px; color: var(--body); margin-bottom: 4px; }
  .legend span { display: inline-flex; align-items: center; gap: 6px; }
  .legend i { width: 10px; height: 10px; border-radius: 2px; display: inline-block; }
  .legend i.ln { height: 2px; width: 14px; background: var(--ink); }
  .legend i.ln.dash { height: 2px; background: linear-gradient(90deg, var(--ink) 50%, transparent 0) 0 0 / 4px 2px repeat-x; }
  .note { font-size: 12px; color: var(--muted); margin: 6px 0 0; }
  .link { all: unset; color: var(--ink); text-decoration: underline; cursor: pointer; }
  .panel { border-left: 1px solid var(--line); padding: 14px 16px; display: grid; gap: 10px; align-content: start; }
  @media (max-width: 860px) { .panel { border-left: 0; border-top: 1px solid var(--line); } }
  .panel h3 { margin: 0; font-size: 13px; color: var(--ink); display: flex; align-items: center; gap: 8px; }
  .tag { font-size: 10.5px; font-weight: 500; padding: 1px 6px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); }
  input[type="range"] { appearance: none; -webkit-appearance: none; width: 100%; height: 4px; border-radius: 2px; margin: 6px 0; background: linear-gradient(90deg, var(--ink) var(--p), var(--grid) var(--p)); border: 0; padding: 0; }
  input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; width: 18px; height: 18px; border-radius: 50%; background: var(--surface); border: 1px solid var(--line); box-shadow: var(--shadow-pop); cursor: grab; transition: transform 0.15s; }
  input[type="range"]:active::-webkit-slider-thumb { transform: scale(1.12); cursor: grabbing; }
  dl { margin: 0; display: grid; gap: 0; }
  dl div { display: flex; justify-content: space-between; gap: 8px; padding: 5px 0; font-size: 12.5px; border-bottom: 1px solid var(--grid); }
  dt { color: var(--body); }
  dd { margin: 0; color: var(--ink); font-weight: 500; }
  dd.small { font-size: 11.5px; font-weight: 400; }
  dl div.wide { flex-wrap: wrap; }
  dl div.wide dd { margin-left: auto; }
  .net dt { color: var(--ink); font-weight: 600; }
  .in dt { color: var(--ok); }
  .out dt { color: color-mix(in srgb, var(--s2) 80%, var(--ink)); }
  .mix { display: grid; gap: 6px; }
  .mh { font-size: 12px; color: var(--muted); }
  .mbar { display: flex; height: 8px; border-radius: 4px; overflow: hidden; gap: 1px; background: var(--grid); }
  .mbar i { display: block; transition: width 0.4s cubic-bezier(0.2, 0.8, 0.2, 1); }
  .mix ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 3px; font-size: 12px; color: var(--body); }
  .mix li { display: flex; align-items: center; gap: 6px; }
  .mix li i { width: 8px; height: 8px; border-radius: 50%; }
  .mix li .num { margin-left: auto; color: var(--ink); }
  .empty { padding: 24px; text-align: center; color: var(--body); }
  select { height: 26px; }
  .edit summary { cursor: pointer; color: var(--body); font-size: 13px; padding: 6px 2px; }
  .edit[open] summary { margin-bottom: 8px; }
</style>
