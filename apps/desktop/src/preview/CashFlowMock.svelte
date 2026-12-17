<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const income = [13.8, 13.9, 18.2, 14.1, 14.0, 14.3, 14.2, 21.6, 14.4, 14.5, 14.6, 16.9];
  const spend = [10.9, 9.8, 11.4, 10.2, 12.8, 10.6, 16.1, 11.2, 10.1, 10.7, 11.9, 9.9];
  const W = 1000, H = 190, max = 24, bw = 26;
  const step = W / months.length;
  const y = (v: number) => H - (v / max) * H;
  const net = income.map((v, i) => v - spend[i]);
  const netLine = net.map((v, i) => `${i ? "L" : "M"}${step * i + step / 2},${y(v + 2)}`).join(" ");

  type Row = CardItem & { icon: string; h: number };
  const r = (key: string, title: string, amount: number, icon: string, h: number, details: string[], share: number, tone?: "ok"): Row =>
    ({ key, title, icon, h, details, amount: `$${amount.toLocaleString()}`, amountNote: `${share}% of the year`, amountTone: tone, progress: { value: share / 100, tone: tone ?? "accent" } });
  const groups: CardGroup[] = [
    { key: "in", title: "Money in", color: "#3f9b6b", total: "$184,400", note: "83% from salary", items: [
      r("salary", "Salary, Acme Corp", 152400, "briefcase", 210, ["Twice a month", "Howard"], 83, "ok"),
      r("biz", "Crow Design Studio", 24600, "storefront", 30, ["Business", "Lumpy, 9 payments"], 13, "ok"),
      r("div", "Dividends and interest", 7400, "chart-line-up", 150, ["Vanguard, Ally"], 4, "ok") ] },
    { key: "out", title: "Money out", color: "#d0674f", total: "$133,400", note: "72% of what came in", items: [
      r("home", "Home", 44800, "house", 35, ["Mortgage, insurance, tax"], 34),
      r("living", "Living", 31200, "basket", 140, ["Groceries, utilities, gas"], 23),
      r("life", "Lifestyle", 27600, "fork-knife", 20, ["Dining, travel, shopping"], 21),
      r("tax", "Taxes", 18900, "bank", 260, ["Estimated payments"], 14),
      r("biz-cost", "Business costs", 10900, "toolbox", 45, ["Software, equipment"], 8) ] },
  ];
  const byKey = new Map(groups.flatMap((g) => g.items).map((i) => [i.key, i as Row]));
</script>

{#snippet lead(item: CardItem)}
  {@const it = byKey.get(item.key)!}
  <span class="m-lead" style={`--h:${it.h};width:100%;height:100%;border-radius:0`}><TbIcon name={it.icon} weight="duotone" /></span>
{/snippet}

<Shell active="Cash flow">
  <header class="m-top">
    <div><h1>Cash flow</h1><p>Money in, money out, and what you kept.</p></div>
    <div class="m-tools"><span class="m-seg"><button>Personal</button><button>Business</button><button class="on">Both</button></span><span class="m-seg"><button>Month</button><button>Quarter</button><button class="on">Year</button></span></div>
  </header>

  <div class="m-tiles">
    <div class="m-tile"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="arrow-down" size={16} /></span><span class="v">$184,400</span><span class="l">Came in</span><span class="n ok">↑ 6% on last year</span></div>
    <div class="m-tile"><span class="tb-icon-tile" data-tone="danger"><TbIcon name="arrow-up" size={16} /></span><span class="v">$133,400</span><span class="l">Went out</span><span class="n">↑ 2% on last year</span></div>
    <div class="m-tile inverse"><span class="tb-icon-tile"><TbIcon name="piggy-bank" weight="duotone" size={18} /></span><span class="v">$51,000</span><span class="l">You kept</span><span class="n">28% of what came in</span></div>
    <div class="m-tile"><span class="tb-icon-tile"><TbIcon name="calendar-check" weight="duotone" size={18} /></span><span class="v">11 of 12</span><span class="l">Months in the black</span><span class="n warn">July ran $1,900 short</span></div>
  </div>

  <article class="m-panel" style="margin-bottom:18px">
    <header><h2>Month by month</h2><span class="m-legend"><span><i style="background:#58b083"></i>In</span><span><i style="background:#e3a394"></i>Out</span><span><i style="background:var(--accent)"></i>Kept</span></span></header>
    <svg class="m-chart" viewBox={`0 0 ${W} ${H + 22}`} preserveAspectRatio="none" style="height:230px">
      <defs>
        <linearGradient id="cfIn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#6cc495" /><stop offset="1" stop-color="#3f9b6b" /></linearGradient>
        <linearGradient id="cfOut" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ecb6a8" /><stop offset="1" stop-color="#d98b77" /></linearGradient>
      </defs>
      {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} class="gl" />{/each}
      {#each months as m, i (m)}
        {@const cx = step * i + step / 2}
        <rect x={cx - bw - 1} y={y(income[i])} width={bw} height={H - y(income[i])} rx="5" fill="url(#cfIn)" />
        <rect x={cx + 1} y={y(spend[i])} width={bw} height={H - y(spend[i])} rx="5" fill="url(#cfOut)" />
        <text x={cx} y={H + 16} class="ax" text-anchor="middle">{m}</text>
      {/each}
      <path d={netLine} fill="none" stroke="var(--accent)" stroke-width="2.5" stroke-linejoin="round" style="filter:drop-shadow(0 3px 3px rgba(184,134,43,.3))" />
      {#each net as v, i (i)}<circle cx={step * i + step / 2} cy={y(v + 2)} r="3.5" fill={v < 0 ? "var(--danger)" : "var(--raised-2)"} stroke="var(--accent)" stroke-width="2" />{/each}
    </svg>
  </article>

  <TbCardList {groups} label="Cash flow" noun={{ one: "item", many: "items" }} {lead} onopen={() => {}} />
</Shell>
