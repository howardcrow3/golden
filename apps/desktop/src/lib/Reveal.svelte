<script lang="ts">
  // The payoff after each setup stage: one big number, three findings and the screens that just
  // opened. Stage 1: net worth. Stage 2: an average month of cash flow. Stage 3: net worth back to
  // the first statement and forward to age 95. X (or Esc) bails out to the setup screen.
  import { onMount } from "svelte";
  import {
    cashFlow,
    getHousehold,
    getNetWorthSeries,
    getRecurring,
    listAccounts,
    planNeedsSetup,
    runPlan,
    type Invoke,
  } from "./api";
  import { formatCents } from "./money";
  import { historyRows, projectionRows, type NwRow } from "./netWorthView";
  import { NAV, type NavItem } from "./navTree";
  import { cashFlowReveal, justOpened, monthName, monthlyOut, netWorthReveal, revealPaths, shortMoney, type ChartPoint } from "./onboarding";

  let { stage, invoke, onclose, onnavigate }: { stage: number; invoke?: Invoke; onclose: () => void; onnavigate: (page: string) => void } = $props();

  type Finding = { title: string; body: string };
  let kicker = $derived(["", "Stage 1 complete · Add your accounts", "Stage 2 complete · Tidy what came in", "Setup complete · Your household"][stage] ?? "");
  let heading = $state("");
  let heroCents = $state<number | null>(null);
  let sub = $state("");
  let findings = $state<Finding[]>([]);
  let bars = $state<{ label: string; cents: number; share: number; note: string }[]>([]);
  let chart = $state<{ past: ChartPoint[]; future: ChartPoint[] } | null>(null);
  let note = $state("");
  let loaded = $state(false);

  const items: NavItem[] = NAV.flatMap((e) => (e.kind === "page" ? [e.item] : e.items));
  // Finishing stage n makes n + 1 the stage being worked on.
  let opened = $derived(justOpened(items, stage + 1).filter((i) => i.page !== "Set up Golden"));

  const iso = (d: Date) => d.toISOString().slice(0, 10);
  function lastFullMonths(n: number): [string, string] {
    const now = new Date();
    const end = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 0));
    const start = new Date(Date.UTC(end.getUTCFullYear(), end.getUTCMonth() - (n - 1), 1));
    return [iso(start), iso(end)];
  }
  const money = (c: number) => formatCents(c, { whole: true });
  const pastPoints = (rows: NwRow[]): ChartPoint[] => rows.map((r) => ({ x: 0, cents: r.netWorthCents, projected: false, label: r.head }));

  async function stage1() {
    heading = "Everything you own, minus everything you owe";
    const [series, accounts, rec] = await Promise.all([
      getNetWorthSeries("month", 0, null, "all", invoke),
      listAccounts(invoke),
      getRecurring(...lastFullMonths(12), invoke).catch(() => []),
    ]);
    const nw = netWorthReveal(series.periods.map((p) => ({ month: p.period, netWorthCents: p.netWorthCents })));
    heroCents = nw?.nowCents ?? 0;
    sub = `From ${accounts.length} ${accounts.length === 1 ? "account" : "accounts"}${series.firstDay ? `, going back to ${monthName(series.firstDay.slice(0, 7))}` : ""}. Missing one? Add it any time and this number updates.`;
    const subs = monthlyOut(rec);
    const loans = accounts.filter((a) => /loan|mortgage/i.test(a.kind));
    findings = [
      nw && series.periods.length > 1
        ? { title: `${nw.changeCents >= 0 ? "Up" : "Down"} ${money(Math.abs(nw.changeCents))} since ${monthName(nw.since)}`, body: "Net worth month by month is on the Net worth screen now." }
        : { title: "Your first month is in", body: "Add older statements and Golden shows how net worth has moved." },
      { title: `${subs.count} bills and subscriptions, ${money(subs.monthlyCents)} a month`, body: "Stage 2 lets you check them and mark any to cancel." },
      loans.length
        ? { title: `${loans.length === 1 ? "A loan" : `${loans.length} loans`} found`, body: "Already waiting for you in stage 3, so you won't type them in." }
        : { title: "No loans found", body: "If you have a mortgage or a loan, add its statement and it's counted." },
    ];
  }

  async function stage2() {
    heading = "An average month, from your statements";
    const [from, to] = lastFullMonths(3);
    const [rows, rec] = await Promise.all([cashFlow(from, to, "month", invoke), getRecurring(...lastFullMonths(12), invoke).catch(() => [])]);
    const cf = cashFlowReveal(rows);
    if (!cf) {
      heroCents = 0;
      sub = "Golden needs a full month of transactions to show an average month.";
      findings = [];
      return;
    }
    heroCents = cf.inCents;
    sub = `Comes in each month, on average over the last ${cf.months === 1 ? "month" : `${cf.months} months`}.`;
    const subs = monthlyOut(rec);
    const everyday = Math.max(0, cf.outCents - subs.monthlyCents);
    const left = Math.max(0, cf.leftCents);
    const total = Math.max(1, cf.inCents);
    bars = [
      { label: "Bills and subscriptions", cents: subs.monthlyCents, share: subs.monthlyCents / total, note: `${subs.count} found` },
      { label: "Everyday spending", cents: everyday, share: everyday / total, note: "Groceries, dining and the rest" },
      { label: "Not spent", cents: left, share: left / total, note: "Saved, invested or piling up in checking" },
    ];
    findings = [
      cf.leftCents >= 0
        ? { title: `${money(cf.leftCents)} a month not spent`, body: "Give it a job, like saving or a plan, once setup is done." }
        : { title: `${money(-cf.leftCents)} a month more out than in`, body: "Check transfers: card payments and moves to savings shouldn't count as spending." },
      { title: `Keeping ${Math.round(Math.max(0, cf.savedShare) * 100)}% of pay`, body: "Planners often suggest 15% or more, counting retirement savings taken out before payday." },
      { title: `${money(subs.monthlyCents * 12)} a year in bills and subscriptions`, body: "Recurring shows each one, with a mark for the ones to cancel." },
    ];
  }

  async function stage3() {
    heading = "Your net worth, back and forward";
    const series = await getNetWorthSeries("month", 0, null, "all", invoke);
    const past = historyRows(series);
    heroCents = past.length ? past[past.length - 1].netWorthCents : 0;
    let future: NwRow[] = [];
    try {
      if (!(await planNeedsSetup(invoke)) && past.length) {
        const [plan, household] = await Promise.all([runPlan(300, invoke), getHousehold(invoke)]);
        future = projectionRows(plan, past[past.length - 1], household);
      }
    } catch {
      future = [];
    }
    chart = {
      past: pastPoints(past),
      future: future.map((r) => ({ x: 0, cents: r.netWorthCents, lowCents: r.lowCents, highCents: r.highCents, projected: true, label: r.head })),
    };
    const first = past[0];
    findings = [];
    if (first && past.length > 1) {
      const ch = heroCents - first.netWorthCents;
      findings.push({ title: `${ch >= 0 ? "Up" : "Down"} ${money(Math.abs(ch))} since ${first.head}`, body: "From your statements, month by month." });
    }
    if (future.length) {
      const peak = future.reduce((a, r) => (r.netWorthCents > a.netWorthCents ? r : a), future[0]);
      const end = future[future.length - 1];
      findings.push({ title: `About ${shortMoney(peak.netWorthCents)} at its highest`, body: `Around ${peak.head}, in today's dollars. The shaded band is the likely range.` });
      findings.push({ title: `About ${shortMoney(end.netWorthCents)} left at ${end.age ?? "the end"}`, body: "A first estimate. Check the assumptions on Retirement." });
      sub = `Back to ${past[0] ? past[0].head : "your first statement"} from your statements. Forward from your pay, saving, spending and household.`;
    } else {
      note = "Add your household and Golden projects your net worth forward from here.";
      sub = "From your statements.";
    }
  }

  // The big number counts up once, and lands at once when motion is reduced.
  let shown = $state(0);
  $effect(() => {
    if (heroCents === null) return;
    const to = heroCents;
    const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || typeof requestAnimationFrame !== "function") {
      shown = to;
      return;
    }
    const t0 = performance.now();
    let id = 0;
    const step = (t: number) => {
      const k = Math.min(1, (t - t0) / 900);
      shown = Math.round(to * (1 - Math.pow(1 - k, 3)));
      if (k < 1) id = requestAnimationFrame(step);
    };
    id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  });

  onMount(() => {
    (stage === 1 ? stage1() : stage === 2 ? stage2() : stage3())
      .catch((e) => (note = `Golden couldn't add this up: ${e instanceof Error ? e.message : String(e)}`))
      .finally(() => (loaded = true));
    const key = (e: KeyboardEvent) => e.key === "Escape" && onclose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  // Lift the reveal out of the screen to the top of the page, so it covers the sidebar and chat pane too.
  function portal(el: HTMLElement) {
    document.body.appendChild(el);
    return { destroy: () => el.remove() };
  }

  const W = 880;
  const H = 210;
  let paths = $derived(chart ? revealPaths(chart.past, chart.future, W, H) : null);
</script>

<div class="scrim" role="presentation" use:portal>
  <div class="reveal" role="dialog" aria-modal="true" aria-labelledby="reveal-kicker" data-testid="reveal" data-stage={stage}>
    <button type="button" class="x" aria-label="Close" title="Close (Esc). You can see this again from Set up Golden." onclick={onclose}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
    </button>
    <p class="kicker" id="reveal-kicker">{kicker}</p>
    <p class="heading">{heading}</p>
    <p class="hero" aria-live="polite">{loaded && heroCents !== null ? money(shown) : "…"}</p>
    {#if sub}<p class="sub">{sub}</p>{/if}

    {#if bars.length}
      <div class="bars">
        {#each bars as b (b.label)}
          <div class="bar"><span class="bl">{b.label}<small>{b.note}</small></span><span class="track"><span class="fill" style={`width: ${Math.round(Math.min(1, b.share) * 100)}%`}></span></span><span class="bv">{money(b.cents)}</span></div>
        {/each}
      </div>
    {/if}

    {#if paths && chart}
      <svg class="chart" viewBox={`0 -16 ${W} ${H + 40}`} role="img" aria-label="Net worth from your first statement to today, then projected forward">
        {#if chart.future.length}<rect x="0" y="-16" width={paths.split} height={H + 16} class="pastbg" />{/if}
        <text x="8" y="0" class="lab">FROM YOUR STATEMENTS</text>
        {#if chart.future.length}<text x={paths.split + 10} y="0" class="lab">PROJECTED · TODAY'S DOLLARS · SHADED = LIKELY RANGE</text>{/if}
        {#if paths.band}<path d={paths.band} class="band" />{/if}
        <path d={paths.past} class="pastline" />
        {#if paths.future}<path d={paths.future} class="futline" />{/if}
        {#if paths.today}
          <circle cx={paths.today[0]} cy={paths.today[1]} r="6" class="dot" />
          <text x={paths.today[0]} y={paths.today[1] + 22} text-anchor="middle" class="tl">Today</text>
        {/if}
        {#if chart.future.length}
          {@const end = paths.at(chart.future.length - 1)}
          {#if end}<circle cx={end[0]} cy={end[1]} r="5" class="dot" /><text x={end[0] - 8} y={end[1] + 22} text-anchor="end" class="tl">{chart.future[chart.future.length - 1].label}</text>{/if}
        {/if}
      </svg>
    {/if}
    {#if note}<p class="note">{note}</p>{/if}

    {#if findings.length}
      <div class="finds">
        {#each findings as f (f.title)}
          <div class="find"><p class="fk">Found</p><p class="ft">{f.title}</p><p class="fb">{f.body}</p></div>
        {/each}
      </div>
    {/if}

    <div class="foot">
      <div>
        {#if opened.length}
          <p class="opens">Now open in the sidebar. Click one to look around.</p>
          <div class="chips">
            {#each opened.slice(0, 6) as i (i.label)}<button type="button" class="chip" onclick={() => onnavigate(i.page)}>{i.label}</button>{/each}
            {#if opened.length > 6}<span class="chip more">+ {opened.length - 6} more</span>{/if}
          </div>
        {/if}
      </div>
      <div class="go">
        {#if stage === 3}
          <button type="button" class="primary" onclick={() => onnavigate("Overview")}>Go to Overview</button>
        {:else}
          <button type="button" class="primary" onclick={onclose}>Start stage {stage + 1}</button>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 200; background: rgba(12, 11, 9, .55); display: grid; place-items: center; padding: 24px; }
  .reveal { position: relative; width: min(1040px, 100%); max-height: calc(100vh - 48px); overflow: auto; box-sizing: border-box; background: #171614; color: #f3eee4; border-radius: 24px; padding: 40px 56px; display: flex; flex-direction: column; gap: 14px; font-family: var(--sans); }
  .x { position: absolute; top: 18px; right: 18px; width: 40px; height: 40px; border-radius: 50%; border: 0; background: #262421; color: #c9c1b2; display: grid; place-items: center; cursor: pointer; padding: 0; }
  .x:hover { color: #f3eee4; }
  .x svg { width: 18px; height: 18px; }
  .kicker { margin: 0; font-size: 12px; font-weight: 600; letter-spacing: .14em; text-transform: uppercase; color: #d4a853; }
  .heading { margin: 0; font-size: 20px; color: #c9c1b2; }
  .hero { margin: 0; font-size: 72px; line-height: 1; font-weight: 700; letter-spacing: -.03em; font-variant-numeric: tabular-nums; }
  .sub { margin: 0; font-size: 14px; line-height: 1.5; color: #c9c1b2; max-width: 720px; }
  .bars { display: flex; flex-direction: column; gap: 10px; margin-top: 6px; }
  .bar { display: grid; grid-template-columns: 220px 1fr 110px; align-items: center; gap: 14px; }
  .bl { font-size: 14px; font-weight: 600; }
  .bl small { display: block; font-size: 12px; font-weight: 400; color: #968e80; }
  .track { height: 14px; border-radius: 999px; background: #262421; overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 999px; background: #d4a853; animation: grow 1s cubic-bezier(.3, .7, .2, 1) both; transform-origin: left; }
  .bv { text-align: right; font-weight: 700; font-variant-numeric: tabular-nums; }
  .chart { width: 100%; height: auto; font-family: var(--sans); }
  .pastbg { fill: #1f1d1a; }
  .lab { fill: #968e80; font-size: 11px; font-weight: 600; letter-spacing: .08em; }
  .band { fill: #d4a853; fill-opacity: .14; }
  .pastline { fill: none; stroke: #f3eee4; stroke-width: 3; stroke-linejoin: round; }
  .futline { fill: none; stroke: #d4a853; stroke-width: 3; stroke-linejoin: round; }
  .dot { fill: #d4a853; stroke: #171614; stroke-width: 3; }
  .tl { fill: #f3eee4; font-size: 12.5px; font-weight: 600; }
  .note { margin: 0; font-size: 13.5px; color: #c9c1b2; }
  .finds { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px; margin-top: 6px; }
  .find { background: #262421; border-radius: 18px; padding: 18px; display: flex; flex-direction: column; gap: 6px; animation: rise .6s ease both; }
  .find:nth-child(2) { animation-delay: .12s; }
  .find:nth-child(3) { animation-delay: .24s; }
  .fk { margin: 0; font-size: 11px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: #968e80; }
  .ft { margin: 0; font-size: 17px; font-weight: 600; line-height: 1.3; }
  .fb { margin: 0; font-size: 13px; line-height: 1.5; color: #c9c1b2; }
  .foot { display: flex; align-items: flex-end; justify-content: space-between; gap: 20px; border-top: 1px solid #34312c; padding-top: 18px; margin-top: 6px; }
  .opens { margin: 0 0 8px; font-size: 13.5px; color: #c9c1b2; }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  .chip { height: auto; font-size: 13px; padding: 6px 12px; border-radius: 999px; border: 0; background: #3d3320; color: #f1e3bd; cursor: pointer; }
  .chip.more { cursor: default; }
  .go { display: flex; align-items: center; gap: 16px; margin-left: auto; }
  .go .primary { min-height: 44px; padding: 0 22px; border-radius: 999px; background: #d4a853; color: #1c1c1c; border: 0; font-weight: 600; font-size: 15px; }

  @keyframes rise { from { opacity: 0; transform: translateY(14px); } }
  @keyframes grow { from { transform: scaleX(0); } }
  @media (prefers-reduced-motion: reduce) { .find, .fill { animation: none; } }
</style>
