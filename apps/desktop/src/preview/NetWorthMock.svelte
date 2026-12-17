<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";
  import { iconFor } from "../turtlebox/tb-icon";

  const N = 24, W = 700, H = 200;
  const assets = Array.from({ length: N }, (_, i) => 1640000 + i * 21000 + Math.sin(i * 0.8) * 18000);
  const debts = Array.from({ length: N }, (_, i) => 480000 - i * 3200);
  const max = Math.max(...assets) * 1.05;
  const x = (i: number) => (i / (N - 1)) * W;
  const y = (v: number) => H - (v / max) * H;
  const smooth = (vs: number[]) => vs.map((v, i) => [x(i), y(v)] as const).reduce((d, [px, py], i, a) => (i ? `${d} C${(a[i - 1][0] + px) / 2},${a[i - 1][1]} ${(a[i - 1][0] + px) / 2},${py} ${px},${py}` : `M${px},${py}`), "");
  const nw = assets.map((a, i) => a - debts[i]);
  const aLine = smooth(assets), nLine = smooth(nw);
  const dBars = debts.map((d, i) => ({ x: x(i) - 7, h: (d / max) * H }));
  const months = ["Jan 25", "Jul 25", "Jan 26", "Jul 26", "Dec 26"];
  const up = (n: number, d = 0.01) => Array.from({ length: 12 }, (_, i) => Math.round(n * (1 + d * i + Math.sin(i * 1.3) * 0.006)));
  const groups: CardGroup[] = [
    { key: "cash", title: "Cash", color: "#3f9b6b", total: "$48,210", note: "↑ $2,140 (4.6%)", noteTone: "ok", items: [
      { key: "checking", title: "Chase Total Checking", details: ["Checking", "Howard and Ann"], amount: "$12,480", amountNote: "↑ $830", spark: up(11000) },
      { key: "savings", title: "Ally Online Savings", details: ["Savings", "4.20% APY"], amount: "$35,730", amountNote: "↑ $1,310", spark: up(33000, 0.006) } ] },
    { key: "inv", title: "Investments", color: "#257de0", total: "$612,904", note: "↑ $58,300 (10.5%)", noteTone: "ok", items: [
      { key: "brokerage", title: "Vanguard Brokerage", details: ["Taxable", "14 holdings"], amount: "$241,880", amountNote: "↑ $22,140", spark: up(220000) },
      { key: "401k", title: "Fidelity 401(k)", details: ["Tax-deferred", "Howard"], amount: "$318,420", amountNote: "↑ $31,500", spark: up(287000, 0.009) },
      { key: "ira", title: "Schwab Roth IRA", details: ["Tax-free", "Ann"], amount: "$52,604", amountNote: "↑ $4,660", spark: up(48000, 0.008) } ] },
    { key: "home", title: "Home and property", color: "#c58a2b", total: "$865,000", note: "↑ $21,000 (2.5%)", noteTone: "ok", items: [
      { key: "home", title: "Home on Maple Street", details: ["Primary home", "Estimate"], amount: "$865,000", amountNote: "↑ $21,000", spark: up(844000, 0.002) } ] },
    { key: "debt", title: "Debts", color: "#d0543b", total: "−$458,128", note: "↓ $38,400 this year", noteTone: "ok", items: [
      { key: "mortgage", title: "Rocket Mortgage", details: ["6.125% fixed"], amount: "$412,380", amountNote: "↓ $9,600", spark: up(422000, -0.002) },
      { key: "auto", title: "Toyota Financial", details: ["4.9% APR"], amount: "$14,220", amountNote: "↓ $7,340", spark: up(21500, -0.03) },
      { key: "card", title: "Chase Sapphire Preferred", details: ["Card", "22.99% APR"], amount: "$4,210", amountNote: "↓ $1,120", spark: up(5300, -0.02) } ] },
  ];
  const hues: Record<string, number> = { checking: 210, savings: 150, brokerage: 220, "401k": 190, ira: 170, home: 35, mortgage: 265, auto: 10, card: 0 };
  const mix = [["Cash", 48210, "#3f9b6b"], ["Investments", 612904, "#257de0"], ["Home", 865000, "#c58a2b"]] as const;
  const total = mix.reduce((a, m) => a + m[1], 0);
</script>

{#snippet lead(item: CardItem)}
  <span class="m-lead" style={`--h:${hues[String(item.key)] ?? 40};width:100%;height:100%;border-radius:0`}><TbIcon name={iconFor(String(item.key))} weight="duotone" /></span>
{/snippet}

<Shell active="Net worth">
  <header class="m-top">
    <div><h1>Net worth</h1><p>Everything you own, minus everything you owe.</p></div>
    <div class="m-tools"><span class="m-seg"><button>1Y</button><button class="on">2Y</button><button>5Y</button><button>All</button></span><button class="m-ghost"><TbIcon name="plus" size={14} />Add a debt</button><button class="m-primary"><TbIcon name="plus" size={14} />Add an account</button></div>
  </header>

  <div class="m-grid" style="grid-template-columns: minmax(0,1fr) 280px">
    <article class="m-panel">
      <header>
        <div class="big"><b class="m-num">$1,068,000</b><span class="m-ok">↑ $172,400 (19.2%) in 2 years</span></div>
        <span class="m-legend"><span><i style="background:var(--accent)"></i>Net worth</span><span><i style="background:#8fb3e0"></i>Assets</span><span><i style="background:#e3a394"></i>Debts</span></span>
      </header>
      <svg class="m-chart" viewBox={`0 0 ${W} ${H + 22}`} preserveAspectRatio="none" style="height:250px">
        <defs>
          <linearGradient id="aF" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8fb3e0" stop-opacity=".35" /><stop offset="1" stop-color="#8fb3e0" stop-opacity="0" /></linearGradient>
          <linearGradient id="nF" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--accent)" stop-opacity=".3" /><stop offset="1" stop-color="var(--accent)" stop-opacity="0" /></linearGradient>
        </defs>
        {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} class="gl" />{/each}
        {#each dBars as b, i (i)}<rect x={b.x} y={H - b.h} width="14" height={b.h} rx="4" fill="#e3a394" opacity=".55" />{/each}
        <path d={`${aLine} L${W},${H} L0,${H} Z`} fill="url(#aF)" /><path d={aLine} fill="none" stroke="#8fb3e0" stroke-width="2" />
        <path d={`${nLine} L${W},${H} L0,${H} Z`} fill="url(#nF)" /><path d={nLine} fill="none" stroke="var(--accent)" stroke-width="2.5" style="filter:drop-shadow(0 4px 4px rgba(184,134,43,.3))" />
        {#each months as m, i}<text x={(i / (months.length - 1)) * (W - 40) + 2} y={H + 16} class="ax">{m}</text>{/each}
      </svg>
    </article>
    <aside class="m-panel">
      <header><h2>Summary</h2><span class="m-seg"><button class="on">$</button><button>%</button></span></header>
      <div class="part"><span><b>Assets</b><b class="m-num">$1,526,114</b></span><div class="stack">{#each mix as [n, v, c] (n)}<i style={`flex:${v};background:${c}`}></i>{/each}</div>
        {#each mix as [n, v, c] (n)}<p><i style={`background:${c}`}></i>{n}<span class="m-num">{Math.round((v / total) * 100)}%</span></p>{/each}</div>
      <div class="part"><span><b>Debts</b><b class="m-num">$458,128</b></span><div class="stack"><i style="flex:90;background:#8a76cf"></i><i style="flex:7;background:#4aa3b5"></i><i style="flex:3;background:#d0674f"></i></div>
        <p><i style="background:#8a76cf"></i>Mortgage<span>90%</span></p><p><i style="background:#4aa3b5"></i>Loans<span>7%</span></p><p><i style="background:#d0674f"></i>Cards<span>3%</span></p></div>
    </aside>
  </div>
  <TbCardList {groups} label="Accounts" noun="account" {lead} reorder onopen={() => {}} />
</Shell>

<style>
  .big { display: flex; align-items: baseline; gap: 10px; } .big b { font-size: 28px; color: var(--ink); letter-spacing: -0.02em; } .big span { font-size: 12.5px; }
  .part { display: grid; gap: 6px; margin-bottom: 18px; font-size: 12.5px; color: var(--body); }
  .part > span { display: flex; justify-content: space-between; color: var(--ink); font-size: 13px; }
  .stack { display: flex; gap: 2px; height: 10px; border-radius: 99px; overflow: hidden; background: var(--sunken); box-shadow: var(--well); margin: 4px 0 6px; }
  .stack i { display: block; height: 100%; } .part p { margin: 0; display: flex; align-items: center; gap: 8px; } .part p i { width: 8px; height: 8px; border-radius: 3px; } .part p span { margin-left: auto; color: var(--ink); }
</style>
