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
  import TbReveal from "../turtlebox/TbReveal.svelte";
  import { countUp } from "../turtlebox/tb-setup.js";
  import { historyRows, projectionRows, type NwRow } from "./netWorthView";
  import { NAV, type NavItem } from "./navTree";
  import { isCardPayment, merchantName, payRows, perMonth, recurringWindow, transferRows } from "./setup/setupData";
  import { cashFlowReveal, justOpened, monthName, monthlyOut, netWorthReveal, revealPaths, shortMoney, type ChartPoint } from "./onboarding";

  let { stage, invoke, onclose, onnavigate }: { stage: number; invoke?: Invoke; onclose: () => void; onnavigate: (page: string) => void } = $props();

  type Finding = { title: string; body: string };
  type Bar = { label: string; cents: number; share: number; note: string; tone: string };
  let kicker = $derived(["", "Stage 1 complete · Add your accounts", "Stage 2 complete · Tidy what came in", "Setup complete · Your household"][stage] ?? "");
  let next = $derived(["", "Stage 2: tidy what came in", "Stage 3: your household"][stage] ?? `Stage ${stage + 1}`);
  let heading = $state("");
  let heroLabel = $state("");
  let heroCents = $state<number | null>(null);
  let sub = $state("");
  let sub2 = $state("");
  let findings = $state<Finding[]>([]);
  let bars = $state<Bar[]>([]);
  let chart = $state<{ past: ChartPoint[]; future: ChartPoint[]; years: number[]; peak: number; endLabel: string } | null>(null);
  let assumed = $state(false);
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
  const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

  /** "A mortgage and a student loan", from the kinds of the loan accounts found. */
  function loanTitle(kinds: string[]): string {
    const names = [...new Set(kinds.map((k) => k.replace(/_/g, " ").toLowerCase()))];
    if (kinds.length > 2 || names.length !== kinds.length) return `${plural(kinds.length, "loan")} found`;
    const a = (w: string) => `${/^[aeiou]/.test(w) ? "an" : "a"} ${w}`;
    const s = names.map(a).join(" and ");
    return s[0].toUpperCase() + s.slice(1);
  }

  async function stage1() {
    heading = "Everything you own, minus everything you owe";
    const [series, accounts, rec] = await Promise.all([
      getNetWorthSeries("month", 0, null, "all", invoke),
      listAccounts(invoke),
      getRecurring(...recurringWindow(), invoke).catch(() => []),
    ]);
    const nw = netWorthReveal(series.periods.map((p) => ({ month: p.period, netWorthCents: p.netWorthCents })));
    heroCents = nw?.nowCents ?? 0;
    sub = `From ${plural(accounts.length, "account")}${series.firstDay ? ` going back to ${monthName(series.firstDay.slice(0, 7))}` : ""}.`;
    sub2 = "Missing an account? Add it any time from Accounts and this number updates.";
    const bills = monthlyOut(rec);
    const loans = accounts.filter((a) => /loan|mortgage/i.test(a.kind));
    findings = [
      nw && series.periods.length > 1
        ? { title: `${nw.changeCents >= 0 ? "Up" : "Down"} ${money(Math.abs(nw.changeCents))} since ${monthName(nw.since)}`, body: "Net worth month by month is on the Net worth screen now." }
        : { title: "Your first month is in", body: "Add older statements and Golden shows how net worth has moved." },
      bills.count
        ? { title: `${plural(bills.count, "bill or subscription", "bills and subscriptions")}, ${money(bills.monthlyCents)} a month`, body: "Stage 2 lets you check each one and see where it came from." }
        : { title: "No bills found yet", body: "Golden spots a bill once it has seen it three times. Stage 2 lets you add one by hand." },
      loans.length
        ? { title: loanTitle(loans.map((l) => l.kind)), body: "Already waiting for you in stage 3, so you won't type them in." }
        : { title: "No loans found", body: "If you have a mortgage or a loan, add its statement and it's counted." },
    ];
  }

  async function stage2() {
    heading = "Where every dollar goes";
    heroLabel = "Coming in each month";
    const [from, to] = lastFullMonths(3);
    const [rows, rec] = await Promise.all([
      cashFlow(from, to, "month", invoke),
      getRecurring(...recurringWindow(), invoke).catch(() => []),
    ]);
    const cf = cashFlowReveal(rows);
    if (!cf) {
      heroCents = 0;
      sub = "Golden needs a full month of transactions to show an average month.";
      findings = [];
      return;
    }
    heroCents = cf.inCents;
    const pays = payRows(rec).length;
    sub = pays ? `After tax, from ${plural(pays, "paycheck")}.` : `On average over the last ${cf.months === 1 ? "month" : `${cf.months} months`}.`;
    const bills = monthlyOut(rec);
    const saving = transferRows(rec).filter((r) => !isCardPayment(r));
    const savedCents = saving.reduce((a, r) => a + perMonth(r.yearlyCents), 0);
    const everyday = Math.max(0, cf.outCents - bills.monthlyCents);
    const left = Math.max(0, cf.leftCents - savedCents);
    const total = Math.max(1, cf.inCents);
    const names = saving.slice(0, 3).map((r) => merchantName(r.payee));
    bars = [
      { label: "Bills and subscriptions", cents: bills.monthlyCents, share: bills.monthlyCents / total, note: `${bills.count} found`, tone: "bills" },
      { label: "Everyday spending", cents: everyday, share: everyday / total, note: "Groceries, dining and the rest", tone: "everyday" },
      { label: "Saved on purpose", cents: savedCents, share: savedCents / total, note: names.length ? `Moved to ${names.join(", ")}` : "No regular moves to savings found", tone: "saved" },
      { label: "Not spent yet", cents: left, share: left / total, note: "Piling up in checking, no job yet", tone: "left" },
    ];
    findings = [
      cf.leftCents - savedCents >= 0
        ? { title: `${money(left)} a month with no job yet`, body: "It piles up in checking. Give it a job, like more saving or a plan, once setup is done." }
        : { title: `${money(savedCents - cf.leftCents)} a month more out than in`, body: "Check transfers: card payments and moves to savings shouldn't count as spending." },
      { title: `Saving ${Math.round((savedCents / total) * 100)}% of pay`, body: `${money(savedCents)} you move each month. Planners often suggest 15% or more, counting retirement savings taken out before payday.` },
      { title: `${money(bills.monthlyCents * 12)} a year in bills and subscriptions`, body: `${plural(bills.count, "bill or subscription", "bills and subscriptions")} that come back on a schedule. Recurring shows each one.` },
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
    const peakAt = future.reduce((a, r, i) => (r.netWorthCents > future[a].netWorthCents ? i : a), 0);
    const end = future[future.length - 1];
    chart = {
      past: pastPoints(past),
      future: future.map((r) => ({ x: 0, cents: r.netWorthCents, lowCents: r.lowCents, highCents: r.highCents, projected: true, label: r.head })),
      years: [...past.map((r) => r.year), ...future.map((r) => r.year)],
      peak: peakAt,
      endLabel: end ? `About ${shortMoney(end.netWorthCents)} left${end.age ? ` at ${end.age}` : ""}` : "",
    };
    const first = past[0];
    findings = [];
    if (first && past.length > 1) {
      const ch = heroCents - first.netWorthCents;
      findings.push({ title: `${ch >= 0 ? "Up" : "Down"} ${money(Math.abs(ch))} since ${first.head}`, body: "From your statements, month by month." });
    }
    if (future.length) {
      const peak = future[peakAt];
      findings.push({ title: `About ${shortMoney(peak.netWorthCents)} at its highest`, body: `Around ${peak.head}, in today's dollars. The shaded band is the likely range.` });
      findings.push({ title: `${chart.endLabel}`, body: "A first estimate. Check the assumptions on Retirement." });
      sub = `Back to ${first ? first.head : "your first statement"} from your statements. Forward${end?.age ? ` to age ${end.age}` : ""} from your pay, saving, spending and household.`;
      assumed = true;
    } else {
      note = "Add your household and Golden projects your net worth forward from here.";
      sub = "From your statements.";
    }
  }

  // The big number counts up once, and lands at once when motion is reduced.
  let shown = $state(0);
  $effect(() => {
    if (heroCents === null) return;
    return countUp(heroCents, (n) => (shown = n));
  });

  // The frame (whole window, ✕ and Esc, findings, opened screens, the button on) is turtlebox-ui's TbReveal.
  onMount(() => {
    (stage === 1 ? stage1() : stage === 2 ? stage2() : stage3())
      .catch((e) => (note = `Golden couldn't add this up: ${e instanceof Error ? e.message : String(e)}`))
      .finally(() => (loaded = true));
  });

  const W = 880;
  const H = 210;
  let paths = $derived(chart ? revealPaths(chart.past, chart.future, W, H) : null);

  /** Where point i of past-then-future sits on the chart. */
  function pointAt(i: number): [number, number] | null {
    if (!chart || !paths) return null;
    const n = chart.past.length;
    if (i < n) return n > 1 ? [(i / (n - 1)) * paths.split, paths.y(chart.past[i].cents)] : paths.today;
    return paths.at(i - n);
  }
  // Year labels under the chart: the first statement, today, and a few years forward to the end.
  let yearTicks = $derived.by(() => {
    if (!chart || !paths) return [];
    const n = chart.past.length;
    const f = chart.future.length;
    const picks = new Set<number>([0]);
    if (f) [0.33, 0.66].forEach((k) => picks.add(n + Math.round(k * (f - 1))));
    picks.add(n + f - 1);
    const out: { x: number; text: string; anchor: string }[] = [];
    for (const i of [...picks].sort((a, b) => a - b)) {
      const p = pointAt(i);
      if (!p) continue;
      const last = i === n + f - 1;
      const head = i >= n ? chart.future[i - n].label : "";
      out.push({ x: p[0], text: last && i >= n ? head.replace(", ", " · ") : String(chart.years[i]), anchor: i === 0 ? "start" : last ? "end" : "middle" });
    }
    return out.filter((t, k) => k === 0 || t.x - out[k - 1].x > 70);
  });
  // Money labels down the right side, on round steps.
  let moneyTicks = $derived.by(() => {
    if (!chart || !paths || !chart.future.length) return [];
    const top = Math.max(...[...chart.past, ...chart.future].map((p) => Math.max(p.cents, p.highCents ?? p.cents)));
    if (top <= 0) return [];
    const raw = top / 4;
    const mag = Math.pow(10, Math.floor(Math.log10(raw)));
    const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((v) => v >= raw) ?? raw;
    const out: { y: number; text: string }[] = [];
    for (let v = step; v <= top; v += step) out.push({ y: paths.y(v), text: shortMoney(v) });
    return out;
  });
</script>

<TbReveal
  {kicker}
  {heading}
  {findings}
  opened={opened.map((i) => ({ label: i.label, onclick: () => onnavigate(i.page) }))}
  openedNote={stage === 3 ? "All of Golden is open now." : "Now open in the sidebar. Click one to look around."}
  primary={stage === 3 ? "Go to Overview" : next}
  onprimary={stage === 3 ? () => onnavigate("Overview") : onclose}
  {onclose}
  closeTitle="Close (Esc). You can see this again from Set up Golden."
  {stage}
>
    {#if bars.length}
      <div class="split">
        <div class="left">
          {#if heroLabel}<p class="hl">{heroLabel}</p>{/if}
          <p class="hero" aria-live="polite">{loaded && heroCents !== null ? money(shown) : "…"}</p>
          {#if sub}<p class="sub">{sub}</p>{/if}
        </div>
        <div class="bars">
          {#each bars as b (b.label)}
            <div class="bar"><span class="bl">{b.label}<small>{b.note}</small></span><span class="track"><span class={`fill ${b.tone}`} style={`width: ${Math.max(2, Math.round(Math.min(1, b.share) * 100))}%`}></span></span><span class="bv">{money(b.cents)}</span></div>
          {/each}
        </div>
      </div>
    {:else}
      <div class={stage === 3 ? "toprow" : ""}>
        <p class="hero" aria-live="polite">{loaded && heroCents !== null ? money(shown) : "…"}</p>
        {#if sub}<p class="sub">{sub}</p>{/if}
      </div>
      {#if sub2}<p class="sub2">{sub2}</p>{/if}
    {/if}

    {#if paths && chart}
      <svg class="chart" viewBox={`0 -16 ${W + 50} ${H + 52}`} role="img" aria-label="Net worth from your first statement to today, then projected forward">
        {#if chart.future.length}<rect x="0" y="-16" width={paths.split} height={H + 16} class="pastbg" /><line x1={paths.split} x2={paths.split} y1="-16" y2={H} class="divider" />{/if}
        {#each moneyTicks as t (t.text)}<line x1={paths.split} x2={W} y1={t.y} y2={t.y} class="grid" /><text x={W + 10} y={t.y + 4} class="ax">{t.text}</text>{/each}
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
          {@const peak = paths.at(chart.peak)}
          {@const end = paths.at(chart.future.length - 1)}
          {#if peak && chart.peak < chart.future.length - 1}<circle cx={peak[0]} cy={peak[1]} r="5" class="dot" /><text x={peak[0]} y={peak[1] - 14} text-anchor="middle" class="tl">About {shortMoney(chart.future[chart.peak].cents)} at its highest</text>{/if}
          {#if end}<circle cx={end[0]} cy={end[1]} r="5" class="dot" /><text x={end[0] - 8} y={end[1] + 22} text-anchor="end" class="tl">{chart.endLabel}</text>{/if}
        {/if}
        {#each yearTicks as t (t.x)}<text x={t.x} y={H + 30} text-anchor={t.anchor} class="ax">{t.text}</text>{/each}
      </svg>
    {/if}
    {#if assumed}
      <p class="assumed"><strong>Assumed for now:</strong> growth, inflation, Social Security and spending in retirement use Golden's base assumptions until you change them. <button type="button" class="check" onclick={() => onnavigate("Retirement")}>Check these</button></p>
    {/if}
    {#if note}<p class="note">{note}</p>{/if}
</TbReveal>

<style>
  .hero { margin: 0; font-size: 80px; line-height: 1; font-weight: 700; letter-spacing: -.03em; font-variant-numeric: tabular-nums; }
  .sub { margin: 0; font-size: 14.5px; line-height: 1.5; color: #e4ddd0; max-width: 720px; }
  .hero + .sub { margin-top: 10px; }
  .sub2 { margin: 0; font-size: 13.5px; color: #968e80; }
  .toprow { display: flex; align-items: flex-end; justify-content: space-between; gap: 32px; }
  .toprow .sub { max-width: 360px; font-size: 13.5px; color: #c9c1b2; padding-bottom: 8px; }
  .split { display: grid; grid-template-columns: minmax(240px, 1fr) 2fr; gap: 32px; align-items: center; margin-top: 8px; }
  .left .hero { font-size: 68px; }
  .hl { margin: 0 0 6px; font-size: 13px; color: #968e80; }
  .left .sub { margin-top: 8px; font-size: 13px; color: #c9c1b2; }
  .bars { display: flex; flex-direction: column; gap: 14px; }
  .bar { display: grid; grid-template-columns: 200px 1fr 90px; align-items: center; gap: 14px; }
  .bl { font-size: 14px; font-weight: 500; }
  .bl small { display: block; font-size: 11.5px; font-weight: 400; color: #968e80; }
  .track { height: 32px; border-radius: 10px; background: #262421; overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 10px; background: #d4a853; animation: grow 1s cubic-bezier(.3, .7, .2, 1) both; transform-origin: left; }
  .fill.bills { background: #cfc6b5; }
  .fill.everyday { background: #a89e8c; }
  .fill.saved { background: #d4a853; }
  .fill.left { background: #4f7d55; }
  .bv { text-align: right; font-size: 16px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .chart { width: 100%; height: auto; font-family: var(--sans); }
  .pastbg { fill: #1f1d1a; }
  .divider { stroke: #4a453e; stroke-dasharray: 3 4; }
  .grid { stroke: #2c2925; }
  .ax { fill: #968e80; font-size: 11px; }
  .lab { fill: #968e80; font-size: 11px; font-weight: 600; letter-spacing: .08em; }
  .band { fill: #d4a853; fill-opacity: .16; }
  .pastline { fill: none; stroke: #f3eee4; stroke-width: 3; stroke-linejoin: round; }
  .futline { fill: none; stroke: #d4a853; stroke-width: 3; stroke-linejoin: round; }
  .dot { fill: #d4a853; stroke: #171614; stroke-width: 3; }
  .tl { fill: #f3eee4; font-size: 12.5px; font-weight: 600; }
  .assumed { margin: 0; font-size: 12.5px; color: #968e80; }
  .assumed strong { color: #d4a853; font-weight: 600; }
  .check { all: unset; color: #d4a853; text-decoration: underline; cursor: pointer; }
  .note { margin: 0; font-size: 13.5px; color: #c9c1b2; }

  @keyframes grow { from { transform: scaleX(0); } }
  @media (prefers-reduced-motion: reduce) { .fill { animation: none; } }
  @media (max-width: 820px) { .split { grid-template-columns: 1fr; } }
</style>
