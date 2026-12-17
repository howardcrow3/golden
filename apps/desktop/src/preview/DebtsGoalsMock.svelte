<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

  let { tab = "pay" }: { tab?: string } = $props();

  // Payoff timeline: balances by debt, month by month (avalanche with $500 extra).
  const debts = [
    { name: "Chase Sapphire", bal: 4210, pay: 590, col: "#d0674f" },
    { name: "Citi Double Cash", bal: 2632, pay: 140, col: "#e09a4a" },
    { name: "Toyota Financial", bal: 14220, pay: 612, col: "#4aa3b5" },
    { name: "Federal Direct", bal: 24684, pay: 218, col: "#8a76cf" },
  ];
  const N = 44;
  const series: number[][] = debts.map(() => []);
  {
    const b = debts.map((d) => d.bal);
    for (let m = 0; m < N; m++) {
      let freed = 0;
      for (let i = 0; i < b.length; i++) {
        series[i].push(Math.max(0, b[i]));
        if (b[i] <= 0) freed += debts[i].pay;
      }
      let roll = freed;
      for (let i = 0; i < b.length; i++) {
        if (b[i] > 0) {
          const pay = debts[i].pay + roll;
          roll = 0;
          b[i] = b[i] * (1 + 0.065 / 12) - pay;
        }
      }
    }
  }
  const W = 640, H = 170;
  const tot = (m: number) => series.reduce((a, s) => a + s[m], 0);
  const max = tot(0);
  const x = (m: number) => (m / (N - 1)) * W;
  const y = (v: number) => H - (v / max) * H;
  const layers = debts.map((_, i) => {
    const top = Array.from({ length: N }, (_, m) => series.slice(0, i + 1).reduce((a, s) => a + s[m], 0));
    const bot = Array.from({ length: N }, (_, m) => series.slice(0, i).reduce((a, s) => a + s[m], 0));
    const up = top.map((v, m) => `${m ? "L" : "M"}${x(m).toFixed(1)},${y(v).toFixed(1)}`).join("");
    const down = bot.map((v, m) => `L${x(N - 1 - m).toFixed(1)},${y(bot[N - 1 - m]).toFixed(1)}`).join("");
    return up + down + "Z";
  });
  const years = ["2027", "2028", "2029", "2030"];

  const owe: CardGroup[] = [
    { key: "pay", title: "Paying off, highest rate first", color: "#d0674f", total: "$45,746", items: [
      { key: 1, title: "Chase Sapphire Preferred", chip: { label: "1st", tone: "accent" }, details: ["22.99% APR", "$590 a month"], amount: "$4,210", amountNote: "Gone Jul 2027", progress: { value: 0.35, label: "35% paid", tone: "danger" } },
      { key: 2, title: "Citi Double Cash", chip: { label: "2nd", tone: "neutral" }, details: ["19.24% APR", "$140 a month"], amount: "$2,632", amountNote: "Gone Oct 2027", progress: { value: 0.22, label: "22% paid", tone: "warn" } },
      { key: 3, title: "Toyota Financial", chip: { label: "3rd", tone: "neutral" }, details: ["4.9% APR", "$612 a month"], amount: "$14,220", amountNote: "Gone May 2028", progress: { value: 0.62, label: "62% paid" } },
      { key: 4, title: "Federal Direct Loans", chip: { label: "RAP plan", tone: "info" }, details: ["6.52%", "$218 a month"], amount: "$24,684", amountNote: "Gone Aug 2029", progress: { value: 0.18, label: "18% paid" } },
    ] },
    { key: "home", title: "Mortgage, on its own schedule", color: "#8a76cf", total: "$412,380", items: [
      { key: 5, title: "Rocket Mortgage", details: ["6.125% fixed", "$2,980 a month"], amount: "$412,380", amountNote: "Gone Jun 2052", progress: { value: 0.14, label: "14% paid" } },
    ] },
  ];
  const icons: Record<number, [string, number]> = { 1: ["credit-card", 8], 2: ["credit-card", 30], 3: ["car", 190], 4: ["graduation-cap", 255], 5: ["house-line", 265], 21: ["shield-check", 150], 22: ["airplane-tilt", 12], 23: ["car", 210], 24: ["diamond", 320], 25: ["house", 35] };

  const save: CardGroup[] = [
    { key: "save", title: "Saving up", color: "#3f9b6b", total: "$34,150 of $88,000", progress: { value: 0.39, label: "39%" }, items: [
      { key: 21, title: "Emergency fund", chip: { label: "Ahead", tone: "ok" }, details: ["Jun 2027", "3 months ahead"], amount: "$18,200", amountNote: "91% of $20,000", progress: { value: 0.91, tone: "ok" } },
      { key: 22, title: "Japan trip", badge: "Joint", chip: { label: "On track", tone: "accent" }, details: ["Oct 2027", "$540 a month"], amount: "$4,300", amountNote: "36% of $12,000", progress: { value: 0.36 } },
      { key: 23, title: "New car", chip: { label: "At risk", tone: "warn" }, details: ["Jan 2028", "needs $410 more a month"], amount: "$8,900", amountNote: "25% of $36,000", progress: { value: 0.25, tone: "warn" } },
      { key: 25, title: "Kitchen remodel", chip: { label: "No date", tone: "neutral" }, details: ["$300 a month"], amount: "$0", amountNote: "0% of $20,000", progress: { value: 0 } },
      { key: 24, title: "Anniversary ring", chip: { label: "Completed", tone: "ok" }, details: ["Reached Nov 2026"], amount: "$2,750", amountNote: "110% of $2,500", progress: { value: 1.1, tone: "ok" } },
    ] },
  ];
</script>

{#snippet lead(item: CardItem)}
  {@const ic = icons[Number(item.key)] ?? ["target", 40]}
  <span class="ilead" style={`--h:${ic[1]}`}><TbIcon name={ic[0]} weight="duotone" /></span>
{/snippet}
{#snippet actions(item: CardItem)}
  <button class="tb-card-iconbtn tb-hover" aria-label={`Edit ${item.title}`}><TbIcon name="pencil-simple" size={14} /></button>
  <button class="tb-card-iconbtn tb-hover" aria-label={`More for ${item.title}`}><TbIcon name="dots-three" size={16} /></button>
{/snippet}

<Shell active="Goals">
  <header class="top">
    <div><h1>Goals</h1><p>Save up for what matters and pay down what you owe.</p></div>
    <div class="tools">
      <span class="seg"><button class:on={tab === "save"}><TbIcon name="piggy-bank" size={15} />Save up</button><button class:on={tab === "pay"}><TbIcon name="trend-down" size={15} />Pay down</button></span>
      <button class="primary"><TbIcon name="plus" size={14} />{tab === "pay" ? "Add debt" : "Add goal"}</button>
    </div>
  </header>

  {#if tab === "pay"}
    <section class="hero">
      <article class="tile inverse">
        <span class="tb-icon-tile" data-tone="accent"><TbIcon name="flag-checkered" weight="duotone" /></span>
        <span class="lbl">Debt-free</span>
        <b class="val">August 2029</b>
        <span class="note">2 years 8 months, not counting the mortgage</span>
      </article>
      <article class="tile"><span class="tb-icon-tile" data-tone="danger"><TbIcon name="hand-coins" weight="duotone" /></span><b class="val">$45,746</b><span class="lbl">Left to pay</span><span class="note ok">↓ $6,120 since January</span></article>
      <article class="tile"><span class="tb-icon-tile" data-tone="warn"><TbIcon name="percent" weight="duotone" /></span><b class="val">$5,318</b><span class="lbl">Interest still to come</span><span class="note ok">$2,410 less with your extra $500</span></article>
      <article class="tile"><span class="tb-icon-tile" data-tone="info"><TbIcon name="calendar-check" weight="duotone" /></span><b class="val">$1,560</b><span class="lbl">Paid each month</span><span class="note">$1,060 minimums + $500 extra</span></article>
    </section>

    <div class="split">
      <article class="mk">
        <header><h2>Payoff timeline</h2><span class="legend">{#each debts as d (d.name)}<span><i style={`background:${d.col}`}></i>{d.name}</span>{/each}</span></header>
        <svg class="chart" viewBox={`0 0 ${W} ${H + 22}`} preserveAspectRatio="none">
          <defs>{#each debts as d, i (d.name)}<linearGradient id={`lg${i}`} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color={d.col} stop-opacity=".95" /><stop offset="1" stop-color={d.col} stop-opacity=".55" /></linearGradient>{/each}</defs>
          {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} class="gl" />{/each}
          {#each layers as d, i (i)}<path d={d} fill={`url(#lg${i})`} stroke="var(--raised)" stroke-width="1.2" />{/each}
          {#each years as yr, i}<text x={(i / years.length) * W + 4} y={H + 16} class="ax">{yr}</text>{/each}
          <line x1={x(31)} x2={x(31)} y1="0" y2={H} class="cursor" /><circle cx={x(31)} cy={H - 2} r="5" class="dot" />
        </svg>
        <div class="flag" style={`left:${(x(31) / W) * 100}%`}><TbIcon name="flag-checkered" size={13} />Debt-free Aug 2029</div>
      </article>

      <article class="mk">
        <header><h2>Strategy</h2></header>
        <span class="seg full"><button class="on"><TbIcon name="trend-down" size={14} />Highest rate</button><button><TbIcon name="stack-simple" size={14} />Smallest balance</button></span>
        <div class="extra">
          <span class="row"><span>Extra each month</span><b>$500</b></span>
          <span class="slider"><i style="--v:.33"></i><span class="knob" style="left:33%"></span></span>
          <span class="row muted"><span>$0</span><span>$1,500</span></span>
        </div>
        <ul class="compare">
          <li class="win"><span><b>Highest rate first</b><small>Aug 2029 · $5,318 interest</small></span><span class="tb-chip" data-tone="ok"><i></i>Saves most</span></li>
          <li><span><b>Smallest balance first</b><small>Sep 2029 · $5,604 interest</small></span></li>
          <li><span><b>Minimums only</b><small>Mar 2033 · $7,728 interest</small></span></li>
        </ul>
      </article>
    </div>

    <TbCardList groups={owe} label="Debts" noun="debt" {lead} {actions} onopen={() => {}} />
  {:else}
    <section class="hero">
      <article class="tile inverse">
        <span class="tb-icon-tile" data-tone="accent"><TbIcon name="target" weight="duotone" /></span>
        <span class="lbl">Saved toward goals</span>
        <b class="val">$34,150</b>
        <span class="note">of $88,000 across 5 goals</span>
      </article>
      <article class="tile"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="check-circle" weight="duotone" /></span><b class="val">3 of 4</b><span class="lbl">On track or ahead</span><span class="note">New car needs attention</span></article>
      <article class="tile"><span class="tb-icon-tile" data-tone="accent"><TbIcon name="calendar-check" weight="duotone" /></span><b class="val">$1,740</b><span class="lbl">Set aside each month</span><span class="note ok">$220 more than last month</span></article>
      <article class="tile"><span class="tb-icon-tile" data-tone="info"><TbIcon name="sparkle" weight="duotone" /></span><b class="val">Jun 2027</b><span class="lbl">Next goal reached</span><span class="note">Emergency fund</span></article>
    </section>
    <TbCardList groups={save} label="Goals" noun="goal" size="large" {lead} {actions} onopen={() => {}} />
  {/if}
</Shell>

<style>
  .top { display: flex; justify-content: space-between; align-items: center; margin: 4px 0 20px; }
  h1 { margin: 0; font-size: 22px; color: var(--ink); letter-spacing: -0.02em; }
  .top p { margin: 4px 0 0; color: var(--muted); font-size: 13px; }
  .tools { display: flex; gap: 10px; align-items: center; }
  .seg { display: inline-flex; padding: 3px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .seg button { all: unset; display: inline-flex; align-items: center; gap: 6px; padding: 7px 14px; font-size: 13px; border-radius: 9px; color: var(--muted); cursor: pointer; }
  .seg button.on { background: var(--raised-2); color: var(--ink); font-weight: 600; box-shadow: var(--sheen), var(--elev-1); }
  .seg.full { display: flex; margin-bottom: 16px; } .seg.full button { flex: 1; justify-content: center; }
  .primary { all: unset; display: inline-flex; align-items: center; gap: 6px; padding: 9px 16px; border-radius: 12px; font-size: 13px; font-weight: 600; color: var(--on-accent); cursor: pointer;
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 80%, #fff), var(--accent)); box-shadow: inset 0 1px 0 rgba(255,255,255,.45), 0 2px 6px -1px color-mix(in srgb, var(--accent) 60%, transparent), 0 8px 18px -8px color-mix(in srgb, var(--accent) 80%, transparent); }
  .hero { display: grid; grid-template-columns: 1.3fr 1fr 1fr 1fr; gap: 16px; margin-bottom: 18px; }
  .tile { background: linear-gradient(180deg, var(--raised-2), var(--raised)); border-radius: 18px; padding: 18px; box-shadow: var(--sheen), var(--elev-1); display: grid; gap: 4px; align-content: start; }
  .tile .val { font-size: 24px; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; font-variant-numeric: tabular-nums; }
  .tile .lbl { font-size: 13px; color: var(--body); font-weight: 500; }
  .tile .note { font-size: 12px; color: var(--muted); } .note.ok { color: var(--ok); }
  .tile.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); --ink: var(--on-inverse); --body: var(--on-inverse); --muted: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse)); box-shadow: var(--elev-2); }
  .tile.inverse .lbl { margin-top: 10px; } .tile.inverse .val { font-size: 30px; margin-top: 0; }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .split { display: grid; grid-template-columns: 1.7fr 1fr; gap: 18px; margin-bottom: 18px; align-items: stretch; }
  .mk { position: relative; background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; padding: 18px 20px; box-shadow: var(--sheen), var(--elev-1); min-width: 0; }
  .mk header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 14px; gap: 12px; }
  h2 { margin: 0; font-size: 15px; color: var(--ink); font-weight: 600; text-transform: none; letter-spacing: -0.01em; }
  .legend { display: flex; gap: 12px; flex-wrap: wrap; font-size: 11.5px; color: var(--muted); }
  .legend span { display: inline-flex; align-items: center; gap: 5px; } .legend i { width: 8px; height: 8px; border-radius: 3px; }
  .chart { width: 100%; height: 290px; display: block; }
  .gl { stroke: var(--grid); stroke-dasharray: 3 5; }
  .ax { fill: var(--muted); font-size: 11px; }
  .cursor { stroke: var(--ink); stroke-dasharray: 3 4; opacity: .35; }
  .dot { fill: var(--raised-2); stroke: var(--ok); stroke-width: 3; }
  .flag { position: absolute; top: 64px; transform: translateX(-50%); display: inline-flex; gap: 6px; align-items: center; padding: 6px 10px; border-radius: 10px; font-size: 12px; font-weight: 600; color: var(--ink); background: var(--raised-2); box-shadow: var(--sheen), var(--elev-2); }
  .flag :global(.tb-icon) { color: var(--ok); }
  .extra { display: grid; gap: 8px; margin-bottom: 14px; font-size: 13px; }
  .row { display: flex; justify-content: space-between; color: var(--body); } .row b { color: var(--ink); font-size: 15px; } .row.muted { color: var(--muted); font-size: 11.5px; }
  .slider { position: relative; height: 8px; border-radius: 99px; background: var(--sunken); box-shadow: var(--well); }
  .slider i { display: block; height: 100%; width: calc(var(--v) * 100%); border-radius: inherit; background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 70%, #fff), var(--accent)); }
  .knob { position: absolute; top: 50%; width: 20px; height: 20px; border-radius: 50%; transform: translate(-50%, -50%); background: linear-gradient(180deg, #fff, #eee8dc); box-shadow: 0 1px 2px rgba(0,0,0,.2), 0 4px 10px -2px rgba(0,0,0,.25); }
  .compare { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .compare li { display: flex; justify-content: space-between; align-items: center; padding: 10px 12px; border-radius: 12px; font-size: 13px; }
  .compare li span:first-child { display: grid; } .compare b { color: var(--ink); font-weight: 550; } .compare small { color: var(--muted); font-size: 11.5px; }
  .compare li.win { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .ilead { display: grid; place-items: center; width: 100%; height: 100%; color: #fff;
    background: linear-gradient(155deg, hsl(var(--h) 55% 62%), hsl(var(--h) 48% 42%)); box-shadow: inset 0 1px 0 rgba(255,255,255,.35); }
  .ilead :global(.tb-icon) { width: 55%; height: 55%; --tb-icon-duo: #fff; filter: drop-shadow(0 1px 1px rgba(0,0,0,.2)); }
  .ilead :global(.tb-icon-duo) { opacity: .35; }
</style>
