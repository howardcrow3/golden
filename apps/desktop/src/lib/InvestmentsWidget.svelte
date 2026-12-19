<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { getHoldings, getNetWorthSeries, type Holding, type Invoke, type NetWorthSeries } from "./api";
  import { formatCents } from "./money";
  import WidgetCard from "./WidgetCard.svelte";

  /** Invested money (taxable, tax-deferred and tax-free accounts), this month's change, and the
   *  accounts that moved most; with no investment accounts, the largest saved holdings. */
  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let series = $state<NetWorthSeries | null>(null);
  let holdings = $state<Holding[]>([]);
  let loaded = $state(false);

  $effect(() => {
    track("accounts", "transactions");
    Promise.all([
      getNetWorthSeries("month", 2, null, "all", invoke).catch(() => null),
      getHoldings(invoke).catch(() => [] as Holding[]),
    ]).then(([s, h]) => {
      series = s && Array.isArray(s.periods) ? s : null;
      holdings = Array.isArray(h) ? h : [];
      loaded = true;
    });
  });

  const INVESTED = ["Taxable investments", "Tax-deferred", "Tax-free"];
  let idx = $derived(series ? series.assetClasses.map((c, i) => (INVESTED.includes(c) ? i : -1)).filter((i) => i >= 0) : []);
  let total = $derived(series?.periods.length ? idx.reduce((n, i) => n + (series!.periods.at(-1)!.assets[i] ?? 0), 0) : 0);
  let before = $derived(series && series.periods.length > 1 ? idx.reduce((n, i) => n + (series!.periods[0].assets[i] ?? 0), 0) : null);
  let change = $derived(before !== null && before !== 0 ? total - before : null);
  let movers = $derived(
    series
      ? series.accounts
          .filter((a) => !a.owed && idx.includes(a.class) && a.values.length)
          .map((a) => {
            const now = a.values.at(-1)!;
            const was = a.values.length > 1 ? a.values[0] : now;
            return { name: a.name, now, change: now - was, pct: was ? (now - was) / Math.abs(was) : null };
          })
          .sort((a, b) => Math.abs(b.change) - Math.abs(a.change) || b.now - a.now)
          .slice(0, 4)
      : [],
  );
  let held = $derived(total > 0 ? [] : [...holdings].sort((a, b) => b.valueCents - a.valueCents).slice(0, 4));
  let heldTotal = $derived(holdings.reduce((n, h) => n + h.valueCents, 0));
</script>

<WidgetCard
  title="Investments"
  headline={total > 0 ? formatCents(total, { whole: true }) : heldTotal > 0 ? formatCents(heldTotal, { whole: true }) : ""}
  sub={change !== null ? `${change >= 0 ? "Up" : "Down"} ${formatCents(Math.abs(change), { whole: true })} (${Math.abs((change / Math.abs(before!)) * 100).toFixed(1)}%) this month` : ""}
  tone={change === null ? "" : change >= 0 ? "up" : "down"}
  page="Investments"
  {onnavigate}
  testid="widget-investments"
>
  {#if movers.length}
    <h3>Top movers this month</h3>
    <ul>
      {#each movers as m (m.name)}
        <li>
          <span class="name">{m.name}</span>
          <span class="val">{formatCents(m.now, { whole: true })}</span>
          <span class="chip" class:up={m.change > 0} class:down={m.change < 0}>{m.pct === null ? "new" : `${m.change >= 0 ? "↑" : "↓"} ${Math.abs(m.pct * 100).toFixed(1)}%`}</span>
        </li>
      {/each}
    </ul>
  {:else if held.length}
    <h3>Largest holdings</h3>
    <ul>
      {#each held as h (h.name)}
        <li><span class="name">{h.name}</span><span class="val">{formatCents(h.valueCents, { whole: true })}</span><span class="chip">{heldTotal ? Math.round((h.valueCents / heldTotal) * 100) : 0}%</span></li>
      {/each}
    </ul>
  {:else if loaded}
    <p class="empty"><TbGoLink to="Add account">Add an investment account</TbGoLink> or <TbGoLink to="Investments">your holdings</TbGoLink> to see them here.</p>
  {/if}
</WidgetCard>

<style>
  h3 { margin: 4px 0 6px; font-size: 11px; font-weight: 500; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 1fr auto 72px; gap: 12px; align-items: center; padding: 7px 0; border-top: 1px solid var(--line); font-size: 13px; font-variant-numeric: tabular-nums; }
  li:first-child { border-top: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); }
  .chip { justify-self: end; font-size: 12px; padding: 2px 8px; border-radius: var(--r-pill); background: var(--selected); color: var(--body); }
  .chip.up { background: var(--ok-soft); color: var(--ok); }
  .chip.down { color: var(--danger); }
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
