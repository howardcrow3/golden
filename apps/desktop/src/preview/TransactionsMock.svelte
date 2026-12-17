<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { initials, hue } from "../turtlebox/tb-cards.js";

  type T = { id: number; payee: string; acct: string; cat: string | null; icon: string; amt: number; note?: string; tag?: string; receipt?: boolean; pending?: boolean; biz?: boolean };
  const days: [string, string, T[]][] = [
    ["Today", "Wed, Dec 16", [
      { id: 1, payee: "Whole Foods Market", acct: "Chase Sapphire ·· 4412", cat: "Groceries", icon: "basket", amt: -8634, receipt: true },
      { id: 2, payee: "Blue Bottle Coffee", acct: "Chase Sapphire ·· 4412", cat: "Dining", icon: "coffee", amt: -645, pending: true },
    ]],
    ["Yesterday", "Tue, Dec 15", [
      { id: 3, payee: "SQ *Corner Bakery", acct: "Chase Sapphire ·· 4412", cat: null, icon: "question", amt: -1290 },
      { id: 4, payee: "Acme Payroll", acct: "Chase Checking ·· 0931", cat: "Salary", icon: "money-wavy", amt: 412500 },
      { id: 5, payee: "Adobe Creative Cloud", acct: "Chase Sapphire ·· 4412", cat: "Software", icon: "briefcase", amt: -5999, biz: true, tag: "Studio" },
    ]],
    ["Sun, Dec 13", "", [
      { id: 6, payee: "Puget Sound Energy", acct: "Chase Checking ·· 0931", cat: "Utilities", icon: "lightning", amt: -14211 },
      { id: 7, payee: "Shell", acct: "Citi Double Cash ·· 2290", cat: "Gas", icon: "gas-pump", amt: -5402 },
      { id: 8, payee: "Amazon", acct: "Citi Double Cash ·· 2290", cat: null, icon: "question", amt: -3899, note: "Kitchen scale" },
      { id: 9, payee: "Transfer to Ally Savings", acct: "Chase Checking ·· 0931", cat: "Transfer", icon: "arrows-left-right", amt: -50000 },
    ]],
  ];
  const catHue: Record<string, number> = { Groceries: 140, Dining: 20, Salary: 150, Software: 260, Utilities: 45, Gas: 0, Transfer: 210 };
  const money = (c: number) => `${c < 0 ? "−" : "+"}$${(Math.abs(c) / 100).toLocaleString("en-US", { minimumFractionDigits: 2 })}`;
  const sel = 1;
</script>

<Shell active="Transactions">
  <header class="top">
    <div><h1>Transactions</h1><p>December 2026 · 214 transactions</p></div>
    <div class="tools">
      <button class="ghost"><TbIcon name="upload-simple" size={15} />Import</button>
      <button class="ghost"><TbIcon name="dots-three" size={16} />More</button>
      <button class="primary"><TbIcon name="plus" size={14} />Add a transaction</button>
    </div>
  </header>

  <section class="tiles">
    <article class="tile"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="arrow-down-right" weight="duotone" /></span><span class="tv"><b>$14,200</b><span>Money in</span></span></article>
    <article class="tile"><span class="tb-icon-tile" data-tone="danger"><TbIcon name="arrow-up-right" weight="duotone" /></span><span class="tv"><b>$10,780</b><span>Money out</span></span></article>
    <article class="tile"><span class="tb-icon-tile" data-tone="accent"><TbIcon name="tag" weight="duotone" /></span><span class="tv"><b>2</b><span>Need a category</span></span><button class="mini">Review</button></article>
    <article class="tile"><span class="tb-icon-tile" data-tone="info"><TbIcon name="receipt" weight="duotone" /></span><span class="tv"><b>38</b><span>Receipts matched</span></span></article>
  </section>

  <div class="bar">
    <label class="search"><TbIcon name="magnifying-glass" size={16} /><input placeholder="Search payee, category, note or amount" /><kbd>⌘F</kbd></label>
    <span class="seg"><button class="on">All</button><button>Needs category <i>2</i></button><button>Business</button><button>Recurring</button></span>
    <button class="chipbtn"><TbIcon name="calendar-blank" size={15} />Dec 2026<TbIcon name="caret-down" size={12} /></button>
    <button class="chipbtn"><TbIcon name="funnel" size={15} />Filters</button>
  </div>

  <div class="split">
    <article class="list">
      {#each days as [d, sub, rows] (d)}
        <div class="day"><b>{d}</b>{#if sub}<span>{sub}</span>{/if}<span class="dt">{money(rows.reduce((a, r) => a + r.amt, 0))}</span></div>
        {#each rows as r (r.id)}
          <div class="row" class:on={r.id === sel}>
            <span class="tb-card-lead" style={`--h:${hue(r.payee)}`}>{initials(r.payee)}</span>
            <span class="who"><b>{r.payee}{#if r.pending}<em>Pending</em>{/if}</b><small>{r.acct}{#if r.note} · {r.note}{/if}</small></span>
            {#if r.cat}
              <span class="cat" style={`--tone:hsl(${catHue[r.cat] ?? 40} 42% 46%)`}><TbIcon name={r.icon} weight="duotone" size={14} />{r.cat}</span>
            {:else}
              <span class="cat need"><TbIcon name="tag" size={14} />Choose a category</span>
            {/if}
            <span class="flags">
              {#if r.biz}<span class="tb-chip" data-tone="info"><i></i>Business</span>{/if}
              {#if r.tag}<span class="tag">#{r.tag}</span>{/if}
              {#if r.receipt}<span class="tb-icon-tile mini" data-tone="ok" title="Receipt matched"><TbIcon name="receipt" weight="duotone" /></span>{/if}
            </span>
            <b class="amt" class:in={r.amt > 0}>{money(r.amt)}</b>
          </div>
        {/each}
      {/each}
    </article>

    <aside class="detail">
      <div class="dh">
        <span class="tb-card-lead big" style={`--h:${hue("Whole Foods Market")}`}>WF</span>
        <div><b>Whole Foods Market</b><small>Wed, Dec 16 · Chase Sapphire ·· 4412</small></div>
      </div>
      <b class="damt">−$86.34</b>
      <div class="field"><span>Category</span><button class="pick"><span class="cat" style="--tone:hsl(140 42% 46%)"><TbIcon name="basket" weight="duotone" size={14} />Groceries</span><TbIcon name="caret-down" size={12} /></button></div>
      <div class="field"><span>Counts as</span><span class="seg sm"><button class="on">Personal</button><button>Business</button></span></div>
      <div class="field"><span>Note</span><span class="input">Holiday dinner shopping</span></div>
      <div class="receipt">
        <span class="tb-icon-tile" data-tone="ok"><TbIcon name="receipt" weight="duotone" /></span>
        <span><b>Receipt matched</b><small>whole-foods-2026-12-16.pdf · 14 items</small></span>
        <TbIcon name="caret-right" size={14} />
      </div>
      <div class="acts">
        <button class="ghost"><TbIcon name="arrows-left-right" size={15} />Split</button>
        <button class="ghost"><TbIcon name="clock" size={15} />History</button>
        <button class="ghost"><TbIcon name="eye-slash" size={15} />Hide</button>
      </div>
      <p class="hint"><TbIcon name="sparkle" weight="duotone" size={14} />Golden files Whole Foods under Groceries every time. <a href="#/">Change the rule</a></p>
    </aside>
  </div>
</Shell>

<style>
  .top { display: flex; justify-content: space-between; align-items: center; margin: 4px 0 20px; }
  h1 { margin: 0; font-size: 22px; color: var(--ink); letter-spacing: -0.02em; }
  .top p { margin: 4px 0 0; color: var(--muted); font-size: 13px; }
  .tools { display: flex; gap: 10px; }
  button { font-family: var(--sans); }
  .ghost, .chipbtn, .mini { all: unset; display: inline-flex; align-items: center; gap: 7px; height: 34px; padding: 0 14px; border-radius: 12px; font-size: 12.5px; font-weight: 500; color: var(--ink); background: var(--raised); box-shadow: var(--sheen), var(--elev-1); cursor: pointer; }
  .primary { all: unset; display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 16px; border-radius: 12px; font-size: 13px; font-weight: 600; color: var(--on-accent); cursor: pointer;
    background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 80%, #fff), var(--accent)); box-shadow: inset 0 1px 0 rgba(255,255,255,.45), 0 2px 6px -1px color-mix(in srgb, var(--accent) 60%, transparent), 0 8px 18px -8px color-mix(in srgb, var(--accent) 80%, transparent); }
  .tiles { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; margin-bottom: 18px; }
  .tile { display: flex; align-items: center; gap: 12px; padding: 14px 16px; border-radius: 16px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .tv { display: grid; flex: 1; } .tv b { font-size: 19px; color: var(--ink); letter-spacing: -0.02em; font-variant-numeric: tabular-nums; } .tv span { font-size: 12px; color: var(--muted); }
  .mini { height: 28px; padding: 0 10px; background: var(--raised-2); }
  .bar { display: flex; gap: 10px; align-items: center; margin-bottom: 14px; }
  .search { flex: 1; display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 12px; border-radius: 12px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); color: var(--muted); }
  .search input { all: unset; flex: 1; font-size: 13px; color: var(--ink); } .search input::placeholder { color: var(--muted); }
  kbd { font: 500 11px var(--sans); padding: 2px 6px; border-radius: 6px; background: var(--sunken); color: var(--muted); }
  .seg { display: inline-flex; padding: 3px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .seg button { all: unset; display: inline-flex; gap: 6px; align-items: center; padding: 7px 12px; font-size: 12.5px; border-radius: 9px; color: var(--muted); cursor: pointer; }
  .seg button.on { background: var(--raised-2); color: var(--ink); font-weight: 600; box-shadow: var(--sheen), var(--elev-1); }
  .seg i { font-style: normal; font-size: 11px; padding: 0 6px; border-radius: 99px; background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .seg.sm button { padding: 5px 10px; font-size: 12px; }
  .split { display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 18px; align-items: start; }
  .list { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); padding: 6px 8px 10px; }
  .day { display: flex; gap: 8px; align-items: baseline; padding: 14px 12px 6px; font-size: 12.5px; color: var(--muted); }
  .day b { color: var(--ink); font-size: 13px; } .dt { margin-left: auto; font-variant-numeric: tabular-nums; }
  .row { display: grid; grid-template-columns: 36px minmax(0, 1fr) 180px 150px 110px; gap: 14px; align-items: center; padding: 8px 12px; border-radius: 12px; transition: background .15s, box-shadow .15s; }
  .row:hover { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .row.on { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-2), inset 3px 0 0 var(--accent); }
  .row .tb-card-lead { --tb-lead: 36px; grid-area: auto; border-radius: 10px; font-size: 12px; }
  .who { display: grid; min-width: 0; } .who b { color: var(--ink); font-size: 13.5px; font-weight: 550; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .who em { font-style: normal; font-size: 10.5px; font-weight: 500; margin-left: 8px; padding: 1px 6px; border-radius: 99px; background: var(--sunken); color: var(--muted); }
  .who small { color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .cat { display: inline-flex; align-items: center; gap: 6px; justify-self: start; height: 26px; padding: 0 10px; border-radius: 9px; font-size: 12.5px; color: var(--ink);
    background: color-mix(in srgb, var(--tone) 12%, var(--raised)); }
  .cat :global(.tb-icon) { color: var(--tone); }
  .cat.need { --tone: var(--accent); background: none; color: var(--muted); box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 55%, transparent); border-radius: 9px; }
  .flags { display: flex; gap: 6px; align-items: center; justify-content: flex-end; }
  .tag { font-size: 11.5px; color: var(--muted); }
  .tb-icon-tile.mini { width: 24px; height: 24px; border-radius: 7px; } .tb-icon-tile.mini :global(.tb-icon) { width: 14px; height: 14px; }
  .amt { text-align: right; color: var(--ink); font-size: 14px; font-variant-numeric: tabular-nums; } .amt.in { color: var(--ok); }
  .detail { position: sticky; top: 20px; background: linear-gradient(180deg, var(--raised-2), var(--raised) 120px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-2); padding: 20px; display: grid; gap: 14px; }
  .dh { display: flex; gap: 12px; align-items: center; } .dh div { display: grid; } .dh b { color: var(--ink); font-size: 14px; } .dh small { color: var(--muted); font-size: 12px; }
  .tb-card-lead.big { --tb-lead: 44px; grid-area: auto; }
  .damt { font-size: 30px; color: var(--ink); letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .field { display: grid; gap: 6px; font-size: 12px; color: var(--muted); }
  .pick { all: unset; display: flex; justify-content: space-between; align-items: center; padding: 6px 8px 6px 6px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); color: var(--muted); cursor: pointer; }
  .input { padding: 9px 12px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); color: var(--ink); font-size: 13px; }
  .receipt { display: grid; grid-template-columns: 36px 1fr auto; gap: 12px; align-items: center; padding: 10px 12px; border-radius: 14px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); color: var(--muted); }
  .receipt span:nth-child(2) { display: grid; } .receipt b { color: var(--ink); font-size: 13px; } .receipt small { font-size: 11.5px; }
  .acts { display: flex; gap: 8px; } .acts .ghost { height: 30px; padding: 0 10px; font-size: 12px; }
  .hint { margin: 0; display: flex; gap: 6px; align-items: flex-start; font-size: 12px; color: var(--muted); line-height: 1.5; } .hint :global(.tb-icon) { color: var(--accent); flex: none; margin-top: 2px; }
  .hint a { color: var(--ink); white-space: nowrap; }
</style>
