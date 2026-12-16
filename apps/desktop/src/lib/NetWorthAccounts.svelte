<script lang="ts" module>
  import type { AccountSeries } from "./api";

  export interface Group {
    key: string;
    name: string;
    owed: boolean;
    color: string;
    accounts: AccountSeries[];
    /** What it holds (or owes) at the end, and how that moved over the range. */
    totalCents: number;
    changeCents: number;
  }

  /** Accounts grouped by kind, in `order` first (remembered), then largest first. */
  export function groupAccounts(
    accounts: AccountSeries[],
    assetClasses: string[],
    debtClasses: string[],
    colors: { assets: string[]; debts: string[] },
    order: string[] = [],
  ): Group[] {
    const map = new Map<string, Group>();
    for (const a of accounts) {
      const key = `${a.owed ? "d" : "a"}${a.class}`;
      let g = map.get(key);
      if (!g) {
        g = {
          key,
          name: a.owed ? debtClasses[a.class] : assetClasses[a.class],
          owed: a.owed,
          color: a.owed ? colors.debts[a.class] : colors.assets[a.class],
          accounts: [],
          totalCents: 0,
          changeCents: 0,
        };
        map.set(key, g);
      }
      g.accounts.push(a);
      const last = a.values[a.values.length - 1] ?? 0;
      const first = a.values[0] ?? 0;
      const sign = a.owed ? -1 : 1;
      g.totalCents += sign * last;
      g.changeCents += sign * (last - first);
    }
    const rank = (k: string) => {
      const i = order.indexOf(k);
      return i < 0 ? Number.MAX_SAFE_INTEGER : i;
    };
    return [...map.values()].sort(
      (a, b) => rank(a.key) - rank(b.key) || Number(a.owed) - Number(b.owed) || b.totalCents - a.totalCents,
    );
  }

  /** A sparkline path for a 96 x 26 box. */
  export function spark(values: number[], w = 96, h = 26): string {
    if (values.length < 2) return "";
    const lo = Math.min(...values);
    const hi = Math.max(...values);
    const span = hi - lo || 1;
    return values
      .map((v, i) => `${i ? "L" : "M"}${((i / (values.length - 1)) * w).toFixed(1)},${(h - 2 - ((v - lo) / span) * (h - 4)).toFixed(1)}`)
      .join("");
  }
</script>

<script lang="ts">
  import { flip } from "svelte/animate";
  import { slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { formatCents, formatPercent } from "./money";
  import { ASSET_COLORS, DEBT_COLORS } from "./netWorthView";
  import Logo from "./Logo.svelte";

  let {
    accounts,
    assetClasses,
    debtClasses,
    rangeLabel = "",
  }: { accounts: AccountSeries[]; assetClasses: string[]; debtClasses: string[]; rangeLabel?: string } = $props();

  const KEY = "golden.netWorthGroups";
  let order = $state<string[]>([]);
  let closed = $state<string[]>([]);
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    if (Array.isArray(saved.order)) order = saved.order;
    if (Array.isArray(saved.closed)) closed = saved.closed;
  } catch {
    // nothing remembered
  }
  function remember() {
    try {
      localStorage.setItem(KEY, JSON.stringify({ order, closed }));
    } catch {
      // not remembered, still applied
    }
  }
  let groups = $derived(groupAccounts(accounts, assetClasses, debtClasses, { assets: ASSET_COLORS, debts: DEBT_COLORS }, order));
  function toggle(k: string) {
    closed = closed.includes(k) ? closed.filter((c) => c !== k) : [...closed, k];
    remember();
  }

  // Drag a group by its handle to put it somewhere else; the others slide out of the way.
  let dragging = $state<string | null>(null);
  function moveTo(target: string) {
    if (!dragging || dragging === target) return;
    const keys = groups.map((g) => g.key).filter((k) => k !== dragging);
    keys.splice(keys.indexOf(target), 0, dragging);
    order = keys;
  }
  function move(k: string, by: number) {
    const keys = groups.map((g) => g.key);
    const i = keys.indexOf(k);
    const j = i + by;
    if (j < 0 || j >= keys.length) return;
    [keys[i], keys[j]] = [keys[j], keys[i]];
    order = keys;
    remember();
  }

  let percent = $state(false);
  let assetGroups = $derived(groups.filter((g) => !g.owed && g.totalCents > 0));
  let debtGroups = $derived(groups.filter((g) => g.owed && g.totalCents > 0));
  const total = (gs: Group[]) => gs.reduce((a, g) => a + g.totalCents, 0);
  let assetsTotal = $derived(total(assetGroups));
  let debtsTotal = $derived(total(debtGroups));
  const pct = (c: number, of: number) => (of > 0 ? c / of : 0);
  function changeText(g: Group) {
    const start = g.totalCents - g.changeCents;
    const rate = start !== 0 ? Math.abs(g.changeCents / start) : null;
    return `${formatCents(Math.abs(g.changeCents), { whole: true })}${rate !== null ? ` (${formatPercent(rate)})` : ""}`;
  }
</script>

<div class="nwa">
  <div class="groups" role="list" aria-label="Accounts by kind">
    {#each groups as g (g.key)}
      <section
        class="grp"
        class:lifted={dragging === g.key}
        role="listitem"
        aria-label={g.name}
        animate:flip={{ duration: 260, easing: cubicOut }}
        ondragover={(e) => {
          e.preventDefault();
          moveTo(g.key);
        }}
        ondrop={(e) => {
          e.preventDefault();
          dragging = null;
          remember();
        }}
        data-testid={`nw-group-${g.key}`}
      >
        <header>
          <span
            class="handle"
            draggable="true"
            role="button"
            tabindex="0"
            title="Drag to reorder (or use the arrow keys)"
            aria-label={`Move ${g.name}`}
            ondragstart={(e) => {
              dragging = g.key;
              e.dataTransfer?.setData("text/plain", g.key);
            }}
            ondragend={() => {
              dragging = null;
              remember();
            }}
            onkeydown={(e) => {
              if (e.key === "ArrowUp") { e.preventDefault(); move(g.key, -1); }
              if (e.key === "ArrowDown") { e.preventDefault(); move(g.key, 1); }
            }}>⋮⋮</span>
          <button class="head" aria-expanded={!closed.includes(g.key)} onclick={() => toggle(g.key)}>
            <svg class="chev" class:open={!closed.includes(g.key)} viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 2.5 8 6l-3.5 3.5" /></svg>
            <i class="sw" style={`background:${g.color}`}></i>
            <b>{g.name}</b>
            {#if g.changeCents !== 0}
              {@const good = g.owed ? g.changeCents < 0 : g.changeCents > 0}
              <span class="chg" class:good class:bad={!good}>{g.changeCents > 0 ? "↑" : "↓"} {changeText(g)}</span>
              <span class="muted">{rangeLabel}</span>
            {/if}
          </button>
          <span class="tot num">{formatCents(g.owed ? -g.totalCents : g.totalCents)}</span>
        </header>
        {#if !closed.includes(g.key)}
          <ul transition:slide={{ duration: 240, easing: cubicOut }}>
            {#each g.accounts as a (a.id)}
              {@const last = a.values[a.values.length - 1] ?? 0}
              <li>
                <Logo name={a.name} size={22} />
                <span class="nm"><b>{a.name}</b><small>{a.kind}</small></span>
                <svg class="spark" viewBox="0 0 96 26" aria-hidden="true"><path d={spark(a.values)} style={`stroke:${g.color}`} /></svg>
                <span class="num">{formatCents(last)}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/each}
    {#if groups.length === 0}<p class="muted">No accounts in this view.</p>{/if}
  </div>

  <aside class="sum" aria-label="Summary">
    <div class="sumhead">
      <h4>Summary</h4>
      <div class="tb-seg" role="group" aria-label="Show as">
        <button type="button" aria-pressed={!percent} onclick={() => (percent = false)}>Totals</button>
        <button type="button" aria-pressed={percent} onclick={() => (percent = true)}>Percent</button>
      </div>
    </div>
    {#each [{ name: "Assets", gs: assetGroups, of: assetsTotal }, { name: "Liabilities", gs: debtGroups, of: debtsTotal }] as part (part.name)}
      <div class="part">
        <div class="ph"><b>{part.name}</b><span class="num">{formatCents(part.of, { whole: true })}</span></div>
        <div class="stack" role="img" aria-label={`${part.name} by kind`}>
          {#each part.gs as g (g.key)}
            <i style={`width:${pct(g.totalCents, part.of) * 100}%;background:${g.color}`}></i>
          {/each}
        </div>
        <ul>
          {#each part.gs as g (g.key)}
            <li><i class="sw" style={`background:${g.color}`}></i>{g.name}<span class="num">{percent ? formatPercent(pct(g.totalCents, part.of)) : formatCents(g.totalCents, { whole: true })}</span></li>
          {/each}
          {#if part.gs.length === 0}<li class="muted">None</li>{/if}
        </ul>
      </div>
    {/each}
  </aside>
</div>

<style>
  .nwa { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 12px; align-items: start; }
  @media (max-width: 820px) { .nwa { grid-template-columns: 1fr; } }
  .groups { display: grid; gap: 10px; }
  .grp { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); overflow: hidden; transition: box-shadow 0.18s ease, border-color 0.18s ease, transform 0.18s ease; }
  .grp.lifted { box-shadow: var(--shadow-pop); border-color: var(--accent); transform: scale(1.005); }
  header { display: flex; align-items: center; gap: 4px; padding: 0 12px 0 4px; height: 44px; }
  .handle { cursor: grab; color: var(--muted); opacity: 0; font-size: 11px; letter-spacing: -2px; padding: 4px 4px; border-radius: 4px; transition: opacity 0.15s; }
  .grp:hover .handle, .handle:focus-visible { opacity: 1; }
  .head { all: unset; display: flex; align-items: center; gap: 8px; flex: 1; min-width: 0; cursor: pointer; height: 100%; font-size: 13px; }
  .head:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .chev { width: 12px; height: 12px; flex: none; transition: transform 0.2s cubic-bezier(0.2, 0.8, 0.2, 1); }
  .chev path { fill: none; stroke: var(--muted); stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .chev.open { transform: rotate(90deg); }
  .head b { color: var(--ink); font-weight: 600; }
  .chg { font-size: 12px; font-variant-numeric: tabular-nums; }
  .chg.good { color: var(--ok); }
  .chg.bad { color: var(--danger); }
  .muted { color: var(--muted); font-size: 12px; }
  .tot { font-weight: 600; color: var(--ink); }
  .num { font-variant-numeric: tabular-nums; }
  .grp ul { list-style: none; margin: 0; padding: 0; border-top: 1px solid var(--line); }
  .grp li { display: grid; grid-template-columns: 22px 1fr 96px 120px; gap: 12px; align-items: center; padding: 8px 12px 8px 28px; font-size: 13px; transition: background 0.12s; }
  .grp li + li { border-top: 1px solid var(--grid); }
  .grp li:hover { background: var(--hover); }
  .nm { display: grid; min-width: 0; }
  .nm b { font-weight: 500; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nm small { color: var(--muted); font-size: 11.5px; text-transform: capitalize; }
  .grp li .num { text-align: right; color: var(--ink); }
  .spark { width: 96px; height: 26px; }
  .spark path { fill: none; stroke-width: 1.5; stroke-linejoin: round; }
  .sum { background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); padding: 12px 14px; display: grid; gap: 14px; }
  .sumhead { display: flex; justify-content: space-between; align-items: center; }
  .sumhead h4 { margin: 0; font-size: 13px; color: var(--ink); }
  .ph { display: flex; justify-content: space-between; font-size: 13px; margin-bottom: 6px; color: var(--ink); }
  .stack { display: flex; height: 8px; border-radius: 4px; overflow: hidden; background: var(--grid); gap: 1px; }
  .stack i { display: block; height: 100%; transition: width 0.5s cubic-bezier(0.2, 0.8, 0.2, 1); }
  .part ul { list-style: none; margin: 8px 0 0; padding: 0; display: grid; gap: 4px; font-size: 12.5px; color: var(--body); }
  .part li { display: flex; align-items: center; gap: 8px; }
  .part li .num { margin-left: auto; color: var(--ink); }
  .sw { width: 8px; height: 8px; border-radius: 50%; display: inline-block; flex: none; }
  @media (prefers-reduced-motion: reduce) { .grp, .chev, .stack i { transition: none; } }
</style>
