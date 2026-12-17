<script lang="ts">
  // The Pay down tab: every card and loan, without setting anything up. Totals, a payoff
  // timeline, debts by kind, and three ways to pay side by side. Rates and payments that are
  // typical figures (not the person's own) are marked, and example debts stand in when there
  // are none yet.
  import GoalArt from "./GoalArt.svelte";
  import { COLORS, highest, perYear, stackedAreas, thin, ticks } from "./payDownChart";
  import { monthYear } from "./goalStatus";
  import { getPayDown, setDebtTerms, setPayDownSettings, type GoalRow, type Invoke, type PayDown, type PayDownDebt, type PayMode } from "./api";
  import { formatCents, parseDollars } from "./money";

  let { invoke, rows = [], onopen }: { invoke?: Invoke; rows?: GoalRow[]; onopen?: (g: GoalRow | null, debtId: number) => void } = $props();

  let p = $state<PayDown | null>(null);
  let failed = $state(false);
  let view = $state<"timeline" | "pi">("timeline");
  let extra = $state("");
  let editing = $state<string | null>(null);
  let rate = $state("");
  let pay = $state("");
  let error = $state("");
  let showLeftOut = $state<Record<string, boolean>>({});

  async function load(mode?: PayMode, extraCents?: number) {
    try {
      p = await getPayDown(mode, extraCents, invoke);
      if (extraCents === undefined) extra = p.extraCents ? String(p.extraCents / 100) : "";
      failed = false;
    } catch {
      failed = true;
    }
  }
  $effect(() => {
    load();
  });

  async function remember(next: { mode?: PayMode; excluded?: number[]; extraCents?: number }) {
    if (!p) return;
    const s = { mode: next.mode ?? p.mode, extraCents: next.extraCents ?? p.extraCents, excluded: next.excluded ?? p.debts.filter((d) => d.excluded).map((d) => d.accountId) };
    if (!p.example) {
      try {
        await setPayDownSettings(s, invoke);
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    }
    await load(s.mode, s.extraCents);
  }

  function setExtra() {
    const c = extra.trim() ? parseDollars(extra) : 0;
    if (c === null || c < 0) return void (error = "Enter the extra as a number, like 200.");
    error = "";
    remember({ extraCents: c });
  }

  function toggleOut(d: PayDownDebt) {
    if (!p || p.example) return;
    const out = new Set(p.debts.filter((x) => x.excluded).map((x) => x.accountId));
    if (out.has(d.accountId)) out.delete(d.accountId);
    else out.add(d.accountId);
    remember({ excluded: [...out] });
  }

  function edit(d: PayDownDebt) {
    editing = d.name;
    rate = (d.aprBp / 100).toString();
    pay = (d.paymentCents / 100).toString();
    error = "";
  }
  async function saveTerms(d: PayDownDebt) {
    const r = Number(rate.replace("%", "").trim());
    const m = parseDollars(pay);
    if (!Number.isFinite(r) || r < 0 || r > 100) return void (error = "Enter the rate as a percent, like 19.99.");
    if (m === null || m < 0) return void (error = "Enter the monthly payment as a number, like 150.");
    try {
      await setDebtTerms(d.name, Math.round(r * 100), m, invoke);
      editing = null;
      await load(p?.mode, p?.extraCents);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const GROUPS = ["Mortgage", "Line of credit", "Auto loan", "Student loan", "Loan", "Credit card"];
  let groups = $derived(
    p
      ? GROUPS.map((g) => ({ name: g, debts: p!.debts.filter((d) => d.group === g) }))
          .filter((g) => g.debts.length)
          .map((g) => ({ ...g, total: g.debts.filter((d) => !d.excluded).reduce((n, d) => n + d.balanceCents, 0) }))
      : [],
  );
  let way = $derived(p?.ways.find((w) => w.mode === p!.mode) ?? null);
  let color = $derived(new Map((p?.included ?? []).map((n, i) => [n, COLORS[i % COLORS.length]])));

  const W = 1000;
  const H = 240;
  let pts = $derived(p ? thin(p.timeline) : []);
  let axis = $derived(ticks(highest(pts)));
  let chart = $derived(stackedAreas(pts, W, H, axis[4]));
  let years = $derived(p ? perYear(p.timeline) : []);
  let yearTop = $derived(Math.max(1, ...years.map((y) => y.principal + y.interest)));
  let yearAxis = $derived(ticks(yearTop));
  let labels = $derived.by(() => {
    if (pts.length < 2) return [];
    const k = Math.max(1, Math.ceil(pts.length / 7));
    return pts.map((pt, i) => ({ i, m: pt.month })).filter(({ i }) => i % k === 0);
  });
  const short = (c: number) => (c >= 100_000_00 ? `$${Math.round(c / 100_000_00) / 10}M`.replace("$0.", "$.") : c >= 100_000 ? `$${Math.round(c / 100_000)}K` : `$${Math.round(c / 100)}`);
  const goalFor = (d: PayDownDebt) => rows.find((g) => g.kind === "pay_down" && g.links?.[0]?.accountId === d.accountId) ?? null;
  const WAY_TEXT: Record<PayMode, [string, string]> = {
    planned: ["Planned payments", "Each debt gets its own payment. When one is paid off, its payment stops."],
    avalanche: ["Highest rate first", "Payments freed up roll to the debt with the highest rate. Least interest."],
    snowball: ["Smallest balance first", "Payments freed up roll to the smallest balance. Quickest wins."],
  };
</script>

{#if p}
  <div class="pd" data-testid="pay-down">
    {#if p.example}
      <div class="example-note" role="note" data-testid="paydown-examples-note">
        <b>These are example debts</b> with typical rates. Add a card or loan on Loans, or import a statement, and every debt you owe shows here on its own.
      </div>
    {/if}

    <div class="kpis">
      <div class="kpi"><span class="v num" data-testid="pd-principal">{formatCents(p.principalCents, { whole: true })}</span><span class="l">Owed now</span></div>
      <div class="kpi"><span class="v num">{way ? formatCents(way.interestCents, { whole: true }) : "—"}</span><span class="l">Interest still to pay</span></div>
      <div class="kpi"><span class="v num">{way ? formatCents(p.principalCents + way.interestCents, { whole: true }) : "—"}</span><span class="l">Owed plus interest</span></div>
      <div class="kpi hi"><span class="v" data-testid="pd-free">{way?.debtFree ? monthYear(way.debtFree) : way && !way.feasible ? "Not at this pace" : "—"}</span><span class="l">Debt free</span></div>
    </div>

    {#if p.included.length}
      <div class="pd-card chart">
        <div class="chart-head">
          <h3>How it comes down</h3>
          <div class="seg" role="radiogroup" aria-label="Chart">
            <button role="radio" aria-checked={view === "timeline"} onclick={() => (view = "timeline")}>Balances</button>
            <button role="radio" aria-checked={view === "pi"} onclick={() => (view = "pi")}>Principal and interest</button>
          </div>
        </div>
        {#if view === "timeline"}
          <svg viewBox={`-46 -8 ${W + 54} ${H + 30}`} class="plot" role="img" aria-label="Balances over time, stacked by debt" data-testid="pd-chart">
            <defs>
              {#each p.included as n, i}
                <linearGradient id={`pdg${i}`} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stop-color={color.get(n)} stop-opacity="0.45" />
                  <stop offset="1" stop-color={color.get(n)} stop-opacity="0.08" />
                </linearGradient>
              {/each}
            </defs>
            {#each axis as t}
              {@const yy = H - (t / axis[4]) * H}
              <line x1="0" x2={W} y1={yy} y2={yy} class="grid" />
              <text x="-8" y={yy + 4} class="ax" text-anchor="end">{short(t)}</text>
            {/each}
            {#each chart.paths as d, i}<path {d} fill={`url(#pdg${i})`} />{/each}
            {#each chart.lines as d, i}<path {d} fill="none" stroke={color.get(p.included[i])} stroke-width="2" vector-effect="non-scaling-stroke" />{/each}
            {#each labels as l}
              <text x={(l.i / Math.max(1, pts.length - 1)) * W} y={H + 18} class="ax" text-anchor="middle">{monthYear(l.m)}</text>
            {/each}
          </svg>
          <div class="legend">
            {#each p.included as n}<span><i style={`background:${color.get(n)}`}></i>{n}</span>{/each}
          </div>
        {:else}
          <svg viewBox={`-46 -8 ${W + 54} ${H + 30}`} class="plot" role="img" aria-label="Principal and interest paid each year" data-testid="pd-pi">
            {#each yearAxis as t}
              {@const yy = H - (t / yearAxis[4]) * H}
              <line x1="0" x2={W} y1={yy} y2={yy} class="grid" />
              <text x="-8" y={yy + 4} class="ax" text-anchor="end">{short(t)}</text>
            {/each}
            {#each years as y, i}
              {@const bw = Math.min(46, (W / years.length) * 0.62)}
              {@const cx = ((i + 0.5) / years.length) * W}
              {@const ph = (y.principal / yearAxis[4]) * H}
              {@const ih = (y.interest / yearAxis[4]) * H}
              <rect x={cx - bw / 2} y={H - ph} width={bw} height={ph} rx="3" class="pr" />
              <rect x={cx - bw / 2} y={H - ph - ih} width={bw} height={ih} rx="3" class="in" />
              {#if years.length <= 16 || i % Math.ceil(years.length / 12) === 0}<text x={cx} y={H + 18} class="ax" text-anchor="middle">{y.year}</text>{/if}
            {/each}
          </svg>
          <div class="legend"><span><i class="pr-i"></i>Principal</span><span><i class="in-i"></i>Interest</span></div>
        {/if}
      </div>
    {/if}

    <div class="cols">
      <div class="groups">
        {#each groups as g (g.name)}
          {@const inPlan = g.debts.filter((d) => !d.excluded)}
          {@const out = g.debts.filter((d) => d.excluded)}
          <div class="pd-card list" data-testid="pd-group">
            <div class="list-head"><h3>{g.name === "Loan" ? "Loans" : g.name === "Line of credit" ? "Lines of credit" : g.name + "s"}</h3><span class="num">{formatCents(g.total)}</span></div>
            {#each [...inPlan, ...(showLeftOut[g.name] ? out : [])] as d (d.name)}
              {@const goal = goalFor(d)}
              <div class="row" class:out={d.excluded} data-testid="pd-debt">
                <GoalArt image={d.image} name={d.name} payDown group={d.group} size={44} />
                <div class="main">
                  <div class="line1">
                    <span class="name">{d.name}</span>
                    {#if p.example}<span class="chip example-chip">Example</span>{/if}
                    {#if goal}<span class="chip ok" title="Pay-down goal">{goal.name}</span>{/if}
                    <span class="amt num">{formatCents(d.balanceCents)}</span>
                  </div>
                  <div class="line2">
                    <span class="muted">{(d.aprBp / 100).toFixed(d.aprBp % 100 ? 2 : 0)}% rate · {formatCents(d.paymentCents, { whole: true })} a month</span>
                    {#if d.assumed}<span class="chip assumed" title="A typical figure for this kind of debt. Set your own.">assumed</span>{/if}
                    <span class="of muted">{d.excluded ? "Left out" : d.paidOff ? `Paid off ${monthYear(d.paidOff)}` : "Not at this pace"}</span>
                  </div>
                  {#if editing === d.name}
                    <div class="terms">
                      <label>Rate % <input bind:value={rate} aria-label={`Rate for ${d.name}`} inputmode="decimal" /></label>
                      <label>Payment $ <input bind:value={pay} aria-label={`Payment for ${d.name}`} inputmode="decimal" /></label>
                      <button class="mini primary" onclick={() => saveTerms(d)}>Save</button>
                      <button class="mini" onclick={() => (editing = null)}>Cancel</button>
                    </div>
                  {:else if !p.example}
                    <div class="acts">
                      <button class="link" onclick={() => edit(d)}>Rate and payment</button>
                      <button class="link" onclick={() => onopen?.(goal, d.accountId)}>{goal ? "Goal settings" : "Set a goal"}</button>
                      <button class="link" onclick={() => toggleOut(d)}>{d.excluded ? "Include" : "Leave out"}</button>
                    </div>
                  {/if}
                </div>
              </div>
            {/each}
            {#if out.length}
              <button class="show-out" onclick={() => (showLeftOut = { ...showLeftOut, [g.name]: !showLeftOut[g.name] })}>
                {showLeftOut[g.name] ? "Hide" : "Show"} {out.length} left out
              </button>
            {/if}
          </div>
        {/each}
        {#if error}<p class="err" role="alert">{error}</p>{/if}
      </div>

      <aside class="pd-card ways" data-testid="pd-ways">
        <h3>Ways to pay</h3>
        {#each p.ways as w (w.mode)}
          <button class="way" role="radio" aria-checked={p.mode === w.mode} onclick={() => remember({ mode: w.mode })} data-testid={`way-${w.mode}`}>
            <span class="dot"></span>
            <span class="wt">
              <b>{WAY_TEXT[w.mode][0]}</b>
              <small>{WAY_TEXT[w.mode][1]}</small>
              <span class="wn num">{w.debtFree ? `Debt free ${monthYear(w.debtFree)}` : w.feasible ? "" : "Never at this pace"} · {formatCents(w.interestCents, { whole: true })} interest</span>
            </span>
          </button>
        {/each}
        <label class="extra">Extra each month
          <span class="ex-row"><input bind:value={extra} aria-label="Extra each month" inputmode="decimal" placeholder="$0" onkeydown={(e) => e.key === "Enter" && setExtra()} /><button class="mini" onclick={setExtra}>Apply</button></span>
        </label>
        {#if p.ways.length === 3}
          {@const best = [...p.ways].sort((a, b) => a.interestCents - b.interestCents)[0]}
          {@const planned = p.ways[0]}
          {#if planned.interestCents - best.interestCents > 0}
            <p class="save-note">{WAY_TEXT[best.mode][0]} saves {formatCents(planned.interestCents - best.interestCents, { whole: true })} in interest over planned payments.</p>
          {/if}
        {/if}
      </aside>
    </div>
    <p class="foot">Estimates from balances, rates and payments, not advice. Rates and payments marked assumed are typical for that kind of debt until you set your own.</p>
  </div>
{:else if failed}
  <p class="muted">Pay down isn't available right now.</p>
{/if}

<style>
  .pd { display: grid; gap: 14px; }
  .example-note { padding: 10px 14px; border-radius: var(--r-md); border: 1px dashed var(--accent); background: color-mix(in srgb, var(--accent-soft) 55%, var(--surface)); font-size: 13px; }
  .example-note b { color: var(--ink); }
  .kpis { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .kpi, .pd-card { background: linear-gradient(180deg, var(--surface), color-mix(in srgb, var(--surface) 92%, var(--paper))); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: 0 1px 0 rgba(255, 255, 255, 0.5) inset, 0 1px 2px rgba(28, 24, 18, 0.06), 0 10px 30px -18px rgba(28, 24, 18, 0.3); }
  .kpi { padding: 14px 16px; display: grid; gap: 2px; text-align: center; }
  .kpi .v { font-size: 22px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; }
  .kpi .l { font-size: 12px; color: var(--muted); }
  .kpi.hi { background: linear-gradient(160deg, color-mix(in srgb, var(--accent-soft) 70%, var(--surface)), var(--surface)); }
  .chart { padding: 14px 18px 12px; }
  .chart-head { display: flex; justify-content: space-between; align-items: center; margin-bottom: 6px; }
  h3 { margin: 0; font-size: 15px; color: var(--ink); font-weight: 600; }
  .seg { display: inline-flex; padding: 3px; gap: 3px; border-radius: var(--r-md); background: var(--selected); box-shadow: inset 0 1px 2px rgba(28, 24, 18, 0.1); }
  .seg button { height: auto; border: 0; background: none; padding: 4px 12px; border-radius: 8px; font: 500 12.5px var(--sans); color: var(--body); cursor: pointer; }
  .seg button[aria-checked="true"] { background: var(--surface); color: var(--ink); box-shadow: 0 1px 2px rgba(28, 24, 18, 0.15); }
  .plot { width: 100%; height: auto; display: block; overflow: visible; }
  .grid { stroke: var(--grid); stroke-width: 1; }
  .ax { fill: var(--muted); font-size: 12px; font-family: var(--sans); }
  .pr { fill: var(--s1); }
  .in { fill: var(--s2); opacity: 0.85; }
  .legend { display: flex; flex-wrap: wrap; gap: 14px; justify-content: center; font-size: 12px; color: var(--body); margin-top: 4px; }
  .legend i { display: inline-block; width: 9px; height: 9px; border-radius: 50%; margin-right: 5px; vertical-align: -1px; }
  .pr-i { background: var(--s1); }
  .in-i { background: var(--s2); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 300px; gap: 14px; align-items: start; }
  .groups { display: grid; gap: 12px; }
  .list { overflow: hidden; }
  .list-head { display: flex; justify-content: space-between; align-items: baseline; padding: 12px 18px; border-bottom: 1px solid var(--line); }
  .list-head .num { font-weight: 600; color: var(--ink); }
  .row { display: flex; gap: 12px; align-items: flex-start; padding: 12px 18px; border-bottom: 1px solid var(--line); transition: background 0.15s ease-out, box-shadow 0.15s ease-out; }
  .row:last-of-type { border-bottom: 0; }
  .row:hover { background: color-mix(in srgb, var(--hover) 45%, var(--surface)); box-shadow: inset 3px 0 0 var(--accent); }
  .row.out { opacity: 0.6; }
  .main { flex: 1; min-width: 0; display: grid; gap: 4px; }
  .line1, .line2 { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .name { font-size: 14px; font-weight: 500; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .amt { margin-left: auto; font-weight: 600; color: var(--ink); }
  .line2 { font-size: 12.5px; }
  .of { margin-left: auto; flex: none; }
  .num { font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); }
  .chip { flex: none; font-size: 11px; font-weight: 600; padding: 1px 8px; border-radius: var(--r-pill); background: var(--selected); color: var(--body); }
  .chip.ok { background: var(--ok-soft); color: var(--ok); }
  .chip.assumed { background: transparent; border: 1px dashed var(--control); color: var(--muted); font-weight: 500; }
  .example-chip { background: transparent; border: 1px dashed var(--accent); color: color-mix(in srgb, var(--accent) 50%, var(--ink)); font-weight: 500; }
  .acts { display: flex; gap: 14px; }
  .link { height: auto; border: 0; background: none; padding: 0; color: var(--body); text-decoration: underline; text-decoration-color: var(--line); cursor: pointer; font-size: 12px; }
  .link:hover { color: var(--ink); text-decoration-color: currentColor; }
  .terms { display: flex; gap: 8px; align-items: end; flex-wrap: wrap; }
  .terms label { display: grid; gap: 3px; font-size: 11.5px; color: var(--muted); }
  .terms input, .ex-row input { width: 90px; font: 400 13px var(--sans); padding: 5px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--surface); color: var(--ink); }
  .mini { height: auto; font: 500 12px var(--sans); padding: 5px 10px; border-radius: var(--r-sm); border: 1px solid var(--line); background: var(--surface); color: var(--ink); cursor: pointer; }
  .mini.primary { background: var(--ink); color: var(--on-ink); border-color: var(--ink); }
  .show-out { height: auto; width: 100%; border: 0; border-top: 1px solid var(--line); background: none; padding: 9px 18px; text-align: left; color: var(--muted); font-size: 12px; cursor: pointer; }
  .ways { padding: 14px 16px; display: grid; gap: 8px; position: sticky; top: 12px; }
  .way { display: flex; gap: 10px; text-align: left; width: 100%; height: auto; min-height: 0; white-space: normal; font: inherit; align-items: flex-start; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--surface); padding: 10px 12px; cursor: pointer; transition: box-shadow 0.15s ease-out, border-color 0.15s ease-out; }
  .way > * { min-width: 0; }
  .way:hover { box-shadow: 0 4px 14px -8px rgba(28, 24, 18, 0.35); }
  .way[aria-checked="true"] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent) inset, 0 6px 18px -10px rgba(28, 24, 18, 0.4); }
  .dot { flex: none; width: 14px; height: 14px; margin-top: 2px; border-radius: 50%; border: 1.5px solid var(--control); }
  .way[aria-checked="true"] .dot { border: 4px solid var(--accent); }
  .wt { display: grid; gap: 3px; }
  .wt b { color: var(--ink); font-size: 13px; }
  .wt small { color: var(--muted); font-size: 11.5px; line-height: 1.35; }
  .wn { font-size: 12px; color: var(--body); }
  .extra { display: grid; gap: 4px; font-size: 12.5px; color: var(--ink); font-weight: 500; margin-top: 4px; }
  .ex-row { display: flex; gap: 6px; }
  .save-note { margin: 0; font-size: 12px; color: var(--ok); }
  .foot { margin: 0; font-size: 11.5px; color: var(--muted); }
  .err { color: var(--danger); margin: 0; }
  @media (max-width: 900px) {
    .cols { grid-template-columns: 1fr; }
    .kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  }
</style>
