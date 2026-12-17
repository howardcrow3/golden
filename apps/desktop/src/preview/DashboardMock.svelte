<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { sparkPath } from "../turtlebox/tb-cards.js";

  const nw = Array.from({ length: 24 }, (_, i) => 1180000 + i * 9200 + Math.sin(i * 0.9) * 14000 + (i > 14 ? (i - 14) * 6000 : 0));
  const W = 620, H = 180;
  const lo = Math.min(...nw) * 0.98, hi = Math.max(...nw) * 1.01;
  const pts = nw.map((v, i) => [(i / (nw.length - 1)) * W, H - ((v - lo) / (hi - lo)) * H] as const);
  // Smooth curve through the points.
  const curve = pts.reduce((d, [x, y], i) => {
    if (!i) return `M${x},${y}`;
    const [px, py] = pts[i - 1];
    const cx = (px + x) / 2;
    return `${d} C${cx},${py} ${cx},${y} ${x},${y}`;
  }, "");
  const area = `${curve} L${W},${H} L0,${H} Z`;
  const months = ["Jan", "Mar", "May", "Jul", "Sep", "Nov"];
  const tiles = [
    { label: "Net worth", value: "$1,412,880", note: "↑ $86,240 this year", tone: "ok", icon: "chart-line-up" },
    { label: "Cash this month", value: "+$3,420", note: "Income $14,200 · Spent $10,780", tone: "ok", icon: "wallet" },
    { label: "Spent vs budget", value: "82%", note: "$1,940 left for December", tone: "accent", icon: "calculator" },
    { label: "Retire at 62", value: "91%", note: "chance the money lasts", tone: "inverse", icon: "island" },
  ];
  const spend = [
    ["Housing", 3120, "house", 4], ["Groceries", 1240, "basket", 140], ["Dining", 860, "fork-knife", 20], ["Travel", 740, "airplane-tilt", 210],
    ["Utilities", 520, "lightning", 45], ["Shopping", 480, "shopping-bag", 300],
  ] as const;
  const max = 3120;
  const bills = [
    ["PG&E", "Utilities", "Dec 19", "$212.40", "lightning", 45], ["Netflix", "Subscription", "Dec 21", "$22.99", "television", 0],
    ["Rocket Mortgage", "Mortgage", "Jan 1", "$2,980.00", "house-line", 265], ["State Farm", "Insurance", "Jan 3", "$148.00", "umbrella", 0],
  ] as const;
  const goals = [["Emergency fund", 0.91, "shield-check", "ok"], ["Japan trip", 0.36, "airplane-tilt", "accent"], ["New car", 0.25, "car", "warn"]] as const;
  const mix = [["US stocks", 0.52, "var(--s1)"], ["Intl stocks", 0.18, "var(--s3)"], ["Bonds", 0.22, "#c58a2b"], ["Cash", 0.08, "#9b8f7d"]] as const;
  let r = 54, c = 2 * Math.PI * r;
  const offsets = mix.map((_, i) => mix.slice(0, i).reduce((a, m) => a + m[1], 0));
</script>

<Shell active="Overview">
  <header class="top">
    <div><h1>Good evening, Howard</h1><p>Wednesday, December 16 · everything is up to date</p></div>
    <div class="tools">
      <button class="ib" aria-label="Search"><TbIcon name="magnifying-glass" size={18} /></button>
      <button class="ib" aria-label="Alerts"><TbIcon name="bell" size={18} /><i></i></button>
      <button class="ib" aria-label="Customize"><TbIcon name="sliders-horizontal" size={18} /></button>
    </div>
  </header>

  <section class="tiles">
    {#each tiles as t (t.label)}
      <article class="tile" class:inverse={t.tone === "inverse"}>
        <span class="tb-icon-tile" data-tone={t.tone === "inverse" ? "accent" : t.tone}><TbIcon name={t.icon} weight="duotone" /></span>
        <b class="val">{t.value}</b>
        <span class="lbl">{t.label}</span>
        <span class="note" data-tone={t.tone}>{t.note}</span>
      </article>
    {/each}
  </section>

  <div class="grid">
    <div class="col">
    <article class="mk wide">
      <header><h2>Net worth</h2><span class="seg"><button>1M</button><button class="on">1Y</button><button>5Y</button><button>All</button></span></header>
      <div class="big"><b>$1,412,880</b><span class="up">↑ $86,240 (6.5%)</span></div>
      <svg class="chart" viewBox={`0 0 ${W} ${H + 24}`} preserveAspectRatio="none">
        <defs>
          <linearGradient id="nwfill" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--accent)" stop-opacity=".32" /><stop offset="1" stop-color="var(--accent)" stop-opacity="0" /></linearGradient>
          <filter id="glow" x="-5%" y="-20%" width="110%" height="140%"><feDropShadow dx="0" dy="4" stdDeviation="4" flood-color="#b8862b" flood-opacity=".25" /></filter>
        </defs>
        {#each [0.25, 0.5, 0.75] as g}<line x1="0" x2={W} y1={H * g} y2={H * g} class="gl" />{/each}
        <path d={area} fill="url(#nwfill)" />
        <path d={curve} class="ln" filter="url(#glow)" />
        <line x1={pts[17][0]} x2={pts[17][0]} y1={pts[17][1]} y2={H} class="cursor" />
        <circle cx={pts[17][0]} cy={pts[17][1]} r="6" class="dot" />
        {#each months as m, i}<text x={(i / (months.length - 1)) * (W - 30) + 4} y={H + 18} class="ax">{m}</text>{/each}
      </svg>
      <div class="tip" style={`left:${(pts[17][0] / W) * 100}%;top:${(pts[17][1] / (H + 24)) * 100}%`}><b>$1,368,400</b><small>Jun 2026</small></div>
    </article>
    <article class="mk">
      <header><h2>Spending in December</h2><span class="muted">$10,780</span></header>
      <ul class="bars">
        {#each spend as [n, v, icon, h] (n)}
          <li><span class="tb-icon-tile mini" style={`--tone:hsl(${h} 38% 46%)`}><TbIcon name={icon} weight="duotone" /></span><span class="bn">{n}</span><span class="tb-cards-bar track" style={`--tone:hsl(${h} 40% 54%)`}><i style={`--v:${v / max}`}></i></span><b>${v.toLocaleString()}</b></li>
        {/each}
      </ul>
    </article>
    </div>
    <div class="col">
    <article class="mk">
      <header><h2>Coming up</h2><a href="#/">Recurring <TbIcon name="caret-right" size={12} /></a></header>
      <ul class="bills">
        {#each bills as [n, k, d, a, icon, h] (n)}
          <li><span class="tb-card-lead sm" style={`--h:${h}`}><TbIcon name={icon} weight="duotone" /></span><span class="nm"><b>{n}</b><small>{k}</small></span><span class="amt"><b>{a}</b><small>{d}</small></span></li>
        {/each}
      </ul>
    </article>
    <article class="mk">
      <header><h2>Goals</h2><a href="#/">All goals <TbIcon name="caret-right" size={12} /></a></header>
      <ul class="goals">
        {#each goals as [n, v, icon, t] (n)}
          <li>
            <span class="tb-icon-tile" data-tone={t}><TbIcon name={icon} weight="duotone" /></span>
            <span class="gm"><span class="gt"><b>{n}</b><span>{Math.round(v * 100)}%</span></span><span class="tb-cards-bar" data-tone={t}><i style={`--v:${v}`}></i></span></span>
          </li>
        {/each}
      </ul>
    </article>
    <article class="mk">
      <header><h2>Investments</h2><span class="up">↑ 10.5% this year</span></header>
      <div class="mix">
        <svg viewBox="0 0 140 140" class="donut">
          <circle cx="70" cy="70" r={r} class="dtrack" />
          {#each mix as [n, v, col], i (n)}
            <circle cx="70" cy="70" r={r} fill="none" stroke={col} stroke-width="16" stroke-dasharray={`${v * c - 3} ${c}`} stroke-dashoffset={-offsets[i] * c} transform="rotate(-90 70 70)" stroke-linecap="round" />
          {/each}
          <text x="70" y="68" class="dv">$612.9k</text><text x="70" y="86" class="dl">invested</text>
        </svg>
        <ul>{#each mix as [n, v, col] (n)}<li><i style={`background:${col}`}></i>{n}<b>{Math.round(v * 100)}%</b></li>{/each}</ul>
      </div>
    </article>
    </div>
  </div>
</Shell>

<style>
  .top { display: flex; justify-content: space-between; align-items: center; margin: 4px 0 20px; }
  h1 { margin: 0; font-size: 22px; color: var(--ink); letter-spacing: -0.02em; }
  .top p { margin: 4px 0 0; color: var(--muted); font-size: 13px; }
  .tools { display: flex; gap: 8px; }
  .ib { all: unset; position: relative; width: 38px; height: 38px; display: grid; place-items: center; border-radius: 12px; color: var(--body); background: var(--raised); box-shadow: var(--sheen), var(--elev-1); cursor: pointer; }
  .ib i { position: absolute; top: 9px; right: 10px; width: 7px; height: 7px; border-radius: 50%; background: var(--s2); box-shadow: 0 0 0 2px var(--raised); }
  .tiles { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; margin-bottom: 18px; }
  .tile { background: linear-gradient(180deg, var(--raised-2), var(--raised)); border-radius: 18px; padding: 18px; box-shadow: var(--sheen), var(--elev-1); display: grid; gap: 4px; }
  .tile .val { font-size: 26px; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; font-variant-numeric: tabular-nums; }
  .tile .lbl { font-size: 13px; color: var(--body); font-weight: 500; }
  .tile .note { font-size: 12px; color: var(--muted); }
  .tile .note[data-tone="ok"] { color: var(--ok); }
  .tile.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); --ink: var(--on-inverse); --body: var(--on-inverse); --muted: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse)); box-shadow: var(--elev-2); }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .grid { display: grid; grid-template-columns: 1.6fr 1fr; gap: 18px; align-items: start; } .col { display: grid; gap: 18px; min-width: 0; }
  .mk { position: relative; background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; padding: 18px 20px; box-shadow: var(--sheen), var(--elev-1); min-width: 0; }
  .mk header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  h2 { margin: 0; font-size: 15px; color: var(--ink); font-weight: 600; text-transform: none; letter-spacing: -0.01em; }
  .mk header a { color: var(--muted); font-size: 12.5px; text-decoration: none; display: inline-flex; align-items: center; gap: 4px; }
  .muted { color: var(--muted); font-size: 13px; font-variant-numeric: tabular-nums; }
  .up { color: var(--ok); font-size: 12.5px; font-variant-numeric: tabular-nums; }
  .seg { display: inline-flex; padding: 3px; border-radius: 10px; background: var(--sunken); box-shadow: var(--well); }
  .seg button { all: unset; padding: 4px 10px; font-size: 12px; border-radius: 7px; color: var(--muted); cursor: pointer; }
  .seg button.on { background: var(--raised-2); color: var(--ink); font-weight: 600; box-shadow: var(--sheen), var(--elev-1); }
  .big { display: flex; align-items: baseline; gap: 10px; margin-bottom: 8px; }
  .big b { font-size: 28px; color: var(--ink); letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .chart { width: 100%; height: 220px; display: block; overflow: visible; }
  .gl { stroke: var(--grid); stroke-dasharray: 3 5; }
  .ln { fill: none; stroke: var(--accent); stroke-width: 2.5; stroke-linecap: round; }
  .cursor { stroke: var(--muted); stroke-dasharray: 3 4; opacity: .6; }
  .dot { fill: var(--raised-2); stroke: var(--accent); stroke-width: 3; }
  .ax { fill: var(--muted); font-size: 11px; }
  .tip { position: absolute; transform: translate(-50%, calc(-100% + 60px)); margin-top: 0; background: var(--raised-2); border-radius: 12px; padding: 8px 12px; box-shadow: var(--sheen), var(--elev-2); display: grid; text-align: center; pointer-events: none; }
  .tip b { color: var(--ink); font-size: 14px; } .tip small { color: var(--muted); font-size: 11px; }
  .bills, .bars, .goals, .mix ul { list-style: none; margin: 0; padding: 0; }
  .bills li { display: grid; grid-template-columns: 36px 1fr auto; gap: 12px; align-items: center; padding: 9px 0; }
  .tb-card-lead.sm { --tb-lead: 36px; border-radius: 10px; grid-area: auto; }
  .nm, .amt { display: grid; } .amt { text-align: right; }
  .nm b, .amt b { color: var(--ink); font-size: 13px; font-weight: 550; } .nm small, .amt small { color: var(--muted); font-size: 11.5px; }
  .bars li { display: grid; grid-template-columns: 26px 80px 1fr 64px; gap: 10px; align-items: center; padding: 6px 0; font-size: 12.5px; color: var(--body); }
  .bars b { text-align: right; color: var(--ink); font-weight: 550; font-variant-numeric: tabular-nums; }
  .tb-icon-tile.mini { width: 26px; height: 26px; border-radius: 8px; } .tb-icon-tile.mini :global(.tb-icon) { width: 15px; height: 15px; }
  .goals li { display: grid; grid-template-columns: 36px 1fr; gap: 12px; align-items: center; padding: 8px 0; }
  .gm { display: grid; gap: 7px; } .gt { display: flex; justify-content: space-between; font-size: 13px; color: var(--muted); } .gt b { color: var(--ink); font-weight: 550; }
  .mix { display: grid; grid-template-columns: 120px 1fr; gap: 16px; align-items: center; }
  .donut { width: 120px; filter: drop-shadow(0 6px 10px rgba(0,0,0,.08)); }
  .dtrack { fill: none; stroke: var(--sunken); stroke-width: 16; }
  .dv { text-anchor: middle; fill: var(--ink); font-size: 17px; font-weight: 600; } .dl { text-anchor: middle; fill: var(--muted); font-size: 11px; }
  .mix li { display: flex; align-items: center; gap: 8px; padding: 5px 0; font-size: 12.5px; color: var(--body); }
  .mix li i { width: 9px; height: 9px; border-radius: 3px; } .mix li b { margin-left: auto; color: var(--ink); font-weight: 550; }
</style>
