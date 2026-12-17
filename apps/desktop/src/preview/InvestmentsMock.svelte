<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

  const mix = [
    { n: "US stocks", v: 54, t: 50, c: "#257de0" },
    { n: "International", v: 18, t: 20, c: "#4aa3b5" },
    { n: "Bonds", v: 21, t: 25, c: "#8a76cf" },
    { n: "Cash", v: 7, t: 5, c: "#c58a2b" },
  ];
  // Donut arcs
  const R = 62, C = 2 * Math.PI * R;
  let acc = 0;
  const arcs = mix.map((m) => { const a = { ...m, len: (m.v / 100) * C - 3, off: -acc * C / 100 }; acc += m.v; return a; });

  const sp = (n: number, d = 0.012) => Array.from({ length: 12 }, (_, i) => Math.round(n * (1 + d * i + Math.sin(i * 1.7) * 0.012)));
  type Row = CardItem & { tick: string; h: number };
  const h = (key: string, tick: string, title: string, hue: number, value: number, gain: number, details: string[], d?: number): Row =>
    ({ key, tick, h: hue, title, details, amount: `$${value.toLocaleString()}`, amountNote: `${gain >= 0 ? "↑" : "↓"} ${Math.abs(gain).toFixed(1)}% this year`, amountTone: gain < 0 ? "danger" : undefined, spark: sp(value, d ?? gain / 1100) });
  const groups: CardGroup[] = [
    { key: "brk", title: "Vanguard Brokerage", color: "#257de0", total: "$241,880", note: "Taxable · ↑ $22,140", noteTone: "ok", items: [
      h("vti", "VTI", "Total Stock Market ETF", 215, 148200, 14.2, ["612 shares", "0.03% fee"]),
      h("vxus", "VXUS", "Total International ETF", 190, 52400, 6.8, ["801 shares", "0.08% fee"]),
      h("aapl", "AAPL", "Apple", 0, 21300, -4.1, ["94 shares", "Lot from 2019"], -0.004),
      h("vmfxx", "Cash", "Settlement fund", 40, 19980, 4.9, ["4.9% yield"], 0.003) ] },
    { key: "401k", title: "Fidelity 401(k)", color: "#4aa3b5", total: "$318,420", note: "Tax-deferred · ↑ $31,500", noteTone: "ok", items: [
      h("ff2040", "2040", "Freedom Index 2040", 175, 241100, 11.3, ["Target date", "0.12% fee"]),
      h("fxnax", "FXNAX", "US Bond Index", 265, 77320, 2.1, ["0.025% fee"], 0.002) ] },
    { key: "ira", title: "Schwab Roth IRA", color: "#3f9b6b", total: "$52,604", note: "Tax-free · ↑ $4,660", noteTone: "ok", items: [
      h("schd", "SCHD", "US Dividend Equity ETF", 150, 52604, 9.7, ["640 shares", "3.4% yield"]) ] },
  ];
  const byKey = new Map(groups.flatMap((g) => g.items).map((i) => [i.key, i as Row]));
</script>

{#snippet lead(item: CardItem)}
  {@const it = byKey.get(item.key)!}
  <span class="m-lead tick" class:long={it.tick.length > 4} style={`--h:${it.h};width:100%;height:100%;border-radius:0`}>{it.tick}</span>
{/snippet}

<Shell active="Investments">
  <header class="m-top">
    <div><h1>Investments</h1><p>What you hold, how it's doing, and how it compares with your target mix.</p></div>
    <div class="m-tools"><span class="m-seg"><button class="on">By account</button><button>By holding</button><button>By type</button></span><button class="m-primary"><TbIcon name="upload-simple" size={14} />Import a statement</button></div>
  </header>

  <div class="m-tiles">
    <div class="m-tile inverse"><span class="tb-icon-tile"><TbIcon name="chart-line-up" weight="duotone" size={18} /></span><span class="v">$612,904</span><span class="l">Invested</span><span class="n">across 3 accounts, 7 holdings</span></div>
    <div class="m-tile"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="trend-up" weight="duotone" size={18} /></span><span class="v">+$58,300</span><span class="l">This year</span><span class="n ok">↑ 10.5%, after $14,000 added</span></div>
    <div class="m-tile"><span class="tb-icon-tile"><TbIcon name="coins" weight="duotone" size={18} /></span><span class="v">$7,140</span><span class="l">Dividends and interest</span><span class="n">$1,980 reinvested this quarter</span></div>
    <div class="m-tile"><span class="tb-icon-tile" data-tone="warn"><TbIcon name="percent" weight="duotone" size={18} /></span><span class="v">0.07%</span><span class="l">Average fee</span><span class="n">$430 a year</span></div>
  </div>

  <div class="m-grid" style="grid-template-columns: 1.1fr 1fr">
    <article class="m-panel">
      <header><h2>Your mix</h2><a href="#/">Moderate target<TbIcon name="caret-right" size={12} /></a></header>
      <div class="mix">
        <svg viewBox="0 0 160 160" width="160" height="160">
          <circle cx="80" cy="80" r={R} fill="none" stroke="var(--sunken)" stroke-width="20" />
          {#each arcs as a (a.n)}<circle cx="80" cy="80" r={R} fill="none" stroke={a.c} stroke-width="20" stroke-dasharray={`${a.len} ${C}`} stroke-dashoffset={a.off} transform="rotate(-90 80 80)" stroke-linecap="round" />{/each}
          <text x="80" y="76" text-anchor="middle" class="dv">72%</text><text x="80" y="94" text-anchor="middle" class="dl">stocks</text>
        </svg>
        <div class="rows">
          {#each mix as m (m.n)}
            <div class="mrow"><span><i style={`background:${m.c}`}></i>{m.n}</span><span class="m-num">{m.v}%</span>
              <span class="cmp m-well"><b style={`width:${m.v * 1.6}%;background:${m.c}`}></b><em style={`left:${m.t * 1.6}%`}></em></span>
              <small class:m-bad={Math.abs(m.v - m.t) >= 4}>{m.v > m.t ? "+" : m.v < m.t ? "−" : ""}{Math.abs(m.v - m.t) || "on target"}{m.v !== m.t ? " pts" : ""}</small></div>
          {/each}
        </div>
      </div>
    </article>
    <article class="m-panel">
      <header><h2>Worth a look</h2><span class="m-muted">3 suggestions</span></header>
      <div class="sugs">
        <div class="m-row sug"><span class="tb-icon-tile" data-tone="warn"><TbIcon name="scales" weight="duotone" size={18} /></span><span class="m-stack"><b>Bonds are 4 points under target</b><small>Moving $24,500 from VTI inside the 401(k) rebalances with no tax.</small></span><TbIcon name="caret-right" size={14} /></div>
        <div class="m-row sug"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="receipt-x" weight="duotone" size={18} /></span><span class="m-stack"><b>Harvest a $890 loss on AAPL</b><small>Saves about $200 in tax. Swap into a similar fund for 31 days.</small></span><TbIcon name="caret-right" size={14} /></div>
        <div class="m-row sug"><span class="tb-icon-tile"><TbIcon name="vault" weight="duotone" size={18} /></span><span class="m-stack"><b>$19,980 sitting in cash</b><small>More than your 5% target. It still earns 4.9%.</small></span><TbIcon name="caret-right" size={14} /></div>
      </div>
    </article>
  </div>

  <TbCardList {groups} label="Holdings" noun={{ one: "holding", many: "holdings" }} {lead} reorder onopen={() => {}} />
</Shell>

<style>
  .tick { font: 700 10.5px var(--sans); letter-spacing: 0.02em; text-shadow: 0 1px 1px rgba(0,0,0,.2); }
  .tick.long { font-size: 8.5px; }
  .mix { display: grid; grid-template-columns: 160px 1fr; gap: 24px; align-items: center; }
  .mix svg circle { filter: drop-shadow(0 2px 2px rgba(0,0,0,.08)); }
  .dv { font: 650 22px var(--sans); fill: var(--ink); } .dl { font: 12px var(--sans); fill: var(--muted); }
  .rows { display: grid; gap: 12px; }
  .mrow { display: grid; grid-template-columns: 1fr 40px; gap: 4px 10px; font-size: 13px; color: var(--ink); align-items: center; }
  .mrow > span:first-child { display: inline-flex; align-items: center; gap: 8px; } .mrow i { width: 9px; height: 9px; border-radius: 3px; }
  .mrow > span.m-num { text-align: right; font-weight: 600; }
  .cmp { position: relative; height: 8px; border-radius: 99px; } .cmp b { position: absolute; inset: 0 auto 0 0; border-radius: 99px; }
  .cmp em { position: absolute; top: -3px; bottom: -3px; width: 2px; border-radius: 2px; background: var(--ink); opacity: .55; }
  .mrow small { color: var(--muted); font-size: 11.5px; text-align: right; }
  .sugs { display: grid; gap: 4px; margin: 0 -10px; }
  .sug { grid-template-columns: auto 1fr auto; color: var(--muted); }
  .sug small { line-height: 1.4; }
</style>
