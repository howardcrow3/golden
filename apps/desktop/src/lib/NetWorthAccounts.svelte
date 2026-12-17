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
  import { formatCents, formatPercent } from "./money";
  import { ASSET_COLORS, DEBT_COLORS } from "./netWorthView";
  import Logo from "./Logo.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import { readState, type CardGroup, type CardItem } from "../turtlebox/tb-cards";

  // Design 2.0: accounts by kind on the shared card list (drag a group to reorder, fold it shut;
  // both remembered), with the summary of assets and liabilities beside it.
  let {
    accounts,
    assetClasses,
    debtClasses,
    rangeLabel = "",
  }: { accounts: AccountSeries[]; assetClasses: string[]; debtClasses: string[]; rangeLabel?: string } = $props();

  const KEY = "golden.netWorthGroups";
  let order = $state<string[]>(readState(typeof localStorage === "undefined" ? null : localStorage, KEY).order);
  let groups = $derived(groupAccounts(accounts, assetClasses, debtClasses, { assets: ASSET_COLORS, debts: DEBT_COLORS }, order));
  let byId = $derived(new Map(accounts.map((a) => [a.id, a])));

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
    return `${g.changeCents > 0 ? "↑" : "↓"} ${formatCents(Math.abs(g.changeCents), { whole: true })}${rate !== null ? ` (${formatPercent(rate)})` : ""}${rangeLabel ? ` ${rangeLabel}` : ""}`;
  }
  let cards = $derived<CardGroup[]>(
    groups.map((g) => ({
      key: g.key,
      title: g.name,
      color: g.color,
      total: formatCents(g.owed ? -g.totalCents : g.totalCents),
      note: g.changeCents !== 0 ? changeText(g) : undefined,
      noteTone: g.changeCents === 0 ? undefined : (g.owed ? g.changeCents < 0 : g.changeCents > 0) ? "ok" : "danger",
      items: g.accounts.map((a): CardItem => {
        const last = a.values[a.values.length - 1] ?? 0;
        const first = a.values[0] ?? 0;
        const moved = last - first;
        return {
          key: a.id,
          title: a.name,
          details: [a.kind.charAt(0).toUpperCase() + a.kind.slice(1)],
          amount: formatCents(last),
          amountNote: moved !== 0 ? `${moved > 0 ? "↑" : "↓"} ${formatCents(Math.abs(moved), { whole: true })}` : undefined,
          spark: a.values.length > 1 ? a.values : undefined,
        };
      }),
    })),
  );
</script>

{#snippet lead(item: CardItem)}
  <Logo name={byId.get(Number(item.key))?.name ?? item.title} size={28} />
{/snippet}

<div class="nwa">
  <TbCardList groups={cards} label="Accounts by kind" noun="account" {lead} reorder storageKey={KEY} onorder={(o) => (order = o.map(String))} emptyTitle="No accounts in this view." />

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
  .nwa { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 18px; align-items: start; }
  @media (max-width: 820px) { .nwa { grid-template-columns: 1fr; } }
  .muted { color: var(--muted); font-size: 12px; }
  .num { font-variant-numeric: tabular-nums; }
  .sum { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); padding: 18px; display: grid; gap: 18px; }
  .sumhead { display: flex; justify-content: space-between; align-items: center; }
  .sumhead h4 { margin: 0; font-size: 15px; font-weight: 600; color: var(--ink); }
  .ph { display: flex; justify-content: space-between; font-size: 13px; margin-bottom: 8px; color: var(--ink); }
  .stack { display: flex; height: 10px; border-radius: 99px; overflow: hidden; background: var(--sunken); box-shadow: var(--well); gap: 2px; }
  .stack i { display: block; height: 100%; transition: width 0.5s cubic-bezier(0.2, 0.8, 0.2, 1); }
  .part ul { list-style: none; margin: 10px 0 0; padding: 0; display: grid; gap: 6px; font-size: 12.5px; color: var(--body); }
  .part li { display: flex; align-items: center; gap: 8px; }
  .part li .num { margin-left: auto; color: var(--ink); }
  .sw { width: 8px; height: 8px; border-radius: 3px; display: inline-block; flex: none; }
  @media (prefers-reduced-motion: reduce) { .stack i { transition: none; } }
</style>
