<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  const ages = Array.from({ length: 40 }, (_, i) => 56 + i);
  const W = 700, H = 210, max = 4200000;
  const band = (k: number) => ages.map((a, i) => { const t = i / 39; const base = 1700000 + (a < 62 ? (a - 56) * 160000 : 960000 - (a - 62) * 52000); return Math.max(0, base * (1 + k * t * 1.4)); });
  const p10 = band(-0.6), p50 = band(0), p90 = band(0.9);
  const x = (i: number) => (i / 39) * W, y = (v: number) => H - (v / max) * H;
  const path = (vs: number[]) => vs.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const area = (top: number[], bot: number[]) => `${path(top)} ${[...bot].reverse().map((v, i) => `L${x(39 - i).toFixed(1)},${y(v).toFixed(1)}`).join("")} Z`;
  const ass = [
    { name: "Inflation", icon: "trend-up", opts: [["2.5%", 60], ["3.5%", 30], ["5%", 10]] },
    { name: "Stock returns", icon: "chart-line-up", opts: [["6%", 50], ["4%", 30], ["8%", 20]] },
    { name: "Social Security", icon: "bank", opts: [["Claim at 67", 70], ["Claim at 70", 30]] },
    { name: "Health care", icon: "first-aid-kit", opts: [["$14k a year", 60], ["$22k a year", 40]] },
  ];
</script>

<Shell active="Retirement">
  <header class="m-top">
    <div><h1>Retirement</h1><p>Can you retire when you want, and spend what you want?</p></div>
    <div class="m-tools"><span class="m-seg"><button class="on">Base plan</button><button>Retire at 60</button><button>+ Plan</button></span><button class="m-primary"><TbIcon name="magic-wand" size={14} />Try a what if</button></div>
  </header>
  <section class="m-tiles">
    <article class="m-tile inverse"><span class="tb-icon-tile"><TbIcon name="island" weight="duotone" /></span><b class="v" style="font-size:30px">91%</b><span class="l">chance the money lasts to 95</span><span class="n">from 1,000 simulated futures</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="accent"><TbIcon name="calendar-check" weight="duotone" /></span><b class="v">62</b><span class="l">Retire at</span><span class="n">Howard, in 5 years 3 months</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="info"><TbIcon name="wallet" weight="duotone" /></span><b class="v">$9,400</b><span class="l">Spending a month</span><span class="n">in today's dollars</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="piggy-bank" weight="duotone" /></span><b class="v">$1.2M</b><span class="l">Left at 95, typical</span><span class="n ok">$310k in a bad case</span></article>
  </section>
  <div class="m-grid" style="grid-template-columns: minmax(0,1fr) 300px">
    <article class="m-panel">
      <header><h2>Your money over time</h2><span class="m-legend"><span><i style="background:color-mix(in srgb,var(--accent) 35%,transparent)"></i>Range of futures</span><span><i style="background:var(--accent)"></i>Typical</span><span><i style="background:var(--danger)"></i>Bad case</span></span></header>
      <svg class="m-chart" viewBox={`0 0 ${W} ${H + 22}`} preserveAspectRatio="none" style="height:250px">
        <defs><linearGradient id="fan" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--accent)" stop-opacity=".32" /><stop offset="1" stop-color="var(--accent)" stop-opacity=".08" /></linearGradient></defs>
        {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} class="gl" />{/each}
        <rect x={x(6)} y="0" width={W - x(6)} height={H} fill="var(--sunken)" opacity=".5" rx="8" />
        <text x={x(6) + 8} y="16" class="ax">Retired</text>
        <path d={area(p90, p10)} fill="url(#fan)" />
        <path d={path(p10)} fill="none" stroke="var(--danger)" stroke-width="1.6" stroke-dasharray="4 4" />
        <path d={path(p50)} fill="none" stroke="var(--accent)" stroke-width="2.5" style="filter:drop-shadow(0 4px 4px rgba(184,134,43,.3))" />
        {#each [56, 62, 70, 80, 90, 95] as a}<text x={x(a - 56) - 6} y={H + 16} class="ax">{a}</text>{/each}
      </svg>
    </article>
    <aside class="m-panel">
      <header><h2>What moves it most</h2></header>
      {#each [["Retire one year later", "+4%", "ok"], ["Spend $500 less a month", "+6%", "ok"], ["Markets 2% lower", "−11%", "bad"], ["Long-term care at 85", "−7%", "bad"]] as [t, v, tone] (t)}
        <div class="m-row" style="grid-template-columns:1fr auto"><b>{t}</b><b class={tone === "ok" ? "m-ok" : "m-bad"}>{v}</b></div>
      {/each}
      <a class="m-link" href="#/" style="margin-top:8px">See every lever <TbIcon name="caret-right" size={12} /></a>
    </aside>
  </div>
  <article class="m-panel">
    <header><h2>Assumptions</h2><span class="m-muted">Each one holds several options with how likely you think they are. Ask Golden to change any of them.</span></header>
    <div class="ass">
      {#each ass as a (a.name)}
        <div class="acard">
          <span class="h"><span class="tb-icon-tile" data-tone="accent"><TbIcon name={a.icon} weight="duotone" /></span><b>{a.name}</b></span>
          {#each a.opts as [o, p] (o)}<span class="opt"><span>{o}</span><span class="tb-cards-bar"><i style={`--v:${Number(p) / 100}`}></i></span><small>{p}%</small></span>{/each}
        </div>
      {/each}
    </div>
    <label class="ask"><TbIcon name="chat-centered-text" weight="duotone" size={18} /><span>"What if inflation stays at 4% for five years?"</span><kbd>Ask</kbd></label>
  </article>
</Shell>

<style>
  .ass { display: grid; grid-template-columns: repeat(4, 1fr); gap: 14px; }
  .acard { display: grid; gap: 10px; align-content: start; padding: 14px; border-radius: 14px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .h { display: flex; align-items: center; gap: 10px; } .h b { color: var(--ink); font-size: 13.5px; }
  .opt { display: grid; grid-template-columns: 1fr 70px 32px; gap: 8px; align-items: center; font-size: 12.5px; color: var(--body); } .opt small { color: var(--muted); text-align: right; }
  .ask { margin-top: 16px; display: flex; align-items: center; gap: 10px; padding: 12px 14px; border-radius: 14px; background: var(--sunken); box-shadow: var(--well); color: var(--muted); font-size: 13px; }
  .ask :global(.tb-icon) { color: var(--accent); } .ask span { flex: 1; }
  kbd { font: 600 12px var(--sans); padding: 5px 12px; border-radius: 9px; background: var(--raised-2); color: var(--ink); box-shadow: var(--sheen), var(--elev-1); }
</style>
