<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  import TbStatTiles, { type StatTile } from "../turtlebox/TbStatTiles.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  // Reports: summary tiles for a period, then spending or income by category, or a map of money in and out.
  import { localToday } from "./localDate";
  import { categoryParents } from "./api";
  import { loadParents, partsOf, rollRows, topOf, type Parents } from "./categoryTree";
  import { categories, listTransactions, sideCategories, type CategoryRow, type Invoke, type SideFilter, type TxnRow } from "./api";
  import type { Grain } from "./grain";
  import { formatCents, formatPercent } from "./money";
  import PeriodBar from "./PeriodBar.svelte";
  import Donut from "./Donut.svelte";
  import FlowMap from "./FlowMap.svelte";
  import Estate from "./Estate.svelte";
  import { categoryFlow, periodBounds, periodLabel, slices } from "./reportsData";

  export type ReportTab = "spending" | "income" | "map" | "estate";
  const TABS: [ReportTab, string][] = [["spending", "Spending"], ["income", "Income"], ["map", "Cash flow map"], ["estate", "Estate"]];

  let { tab = "spending", ontab, today = localToday(), invoke }: { tab?: string; ontab?: (t: ReportTab) => void; today?: Date; invoke?: Invoke } = $props();
  let shown = $derived<ReportTab>(tab === "income" || tab === "map" || tab === "estate" ? tab : "spending");
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
  let offset = $state(0);
  let picked = $state("");
  let income = $state<CategoryRow[]>([]);
  let spending = $state<CategoryRow[]>([]);
  let txns = $state<TxnRow[]>([]);
  let parents = $state<Parents>({});
  $effect(() => {
    track("categories");
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  let ready = $state(false);

  const iso = (d: Date) => d.toISOString().slice(0, 10);
  let bounds = $derived(periodBounds(iso(today), grain, offset));
  let label = $derived(periodLabel(bounds.from, bounds.to, grain));

  $effect(() => {
    track(...MONEY);
    const { day, from, to } = bounds;
    const g = grain;
    const sd = side;
    (async () => {
      try {
        const get = (inc: boolean) => (sd === "all" ? categories(day, g, inc, invoke) : sideCategories(day, g, inc, sd, invoke));
        const [i, s] = await Promise.all([get(true), get(false)]);
        income = Array.isArray(i) ? i : [];
        spending = Array.isArray(s) ? s : [];
        ready = true;
      } catch {
        income = [];
        spending = [];
        ready = false;
      }
      try {
        const t = await listTransactions(from, to, false, invoke);
        txns = Array.isArray(t) ? t : [];
      } catch {
        txns = [];
      }
    })();
  });
  $effect(() => {
    void shown;
    void bounds;
    picked = "";
  });

  let inTotal = $derived(income.reduce((n, r) => n + Math.max(0, r.cents), 0));
  let outTotal = $derived(spending.reduce((n, r) => n + Math.max(0, r.cents), 0));
  let net = $derived(inTotal - outTotal);
  let rate = $derived(inTotal > 0 ? net / inTotal : null);
  // Subcategories roll up into their parent; picking a parent lists its parts below.
  let spendSlices = $derived(slices(rollRows(spending, parents)));
  let incomeSlices = $derived(slices(rollRows(income, parents)));
  let parts = $derived(picked && picked !== "Everything else" ? partsOf(shown === "income" ? income : spending, parents, picked) : []);
  let current = $derived(shown === "income" ? incomeSlices : spendSlices);
  let flow = $derived(categoryFlow(income, spending));

  /** Lines in the period on the chosen side of the ledger, narrowed to the picked category. */
  let lines = $derived.by(() => {
    const want = shown === "income" ? (c: number) => c > 0 : (c: number) => c < 0;
    const named = new Set(current.filter((s) => !s.other).map((s) => s.category));
    const cats = (t: TxnRow) => (t.splits?.length ? t.splits.map((p) => p.category) : [t.category ?? "Uncategorized"]).map((c) => topOf(c, parents));
    return txns
      .filter((t) => !t.refunded && want(t.amountCents))
      .filter((t) => !picked || (picked === "Everything else" ? cats(t).some((c) => !named.has(c)) : cats(t).includes(picked)))
      .sort((a, b) => Math.abs(b.amountCents) - Math.abs(a.amountCents));
  });
  let summary = $derived.by(() => {
    const n = lines.length;
    const sum = lines.reduce((s, t) => s + Math.abs(t.amountCents), 0);
    return { n, sum, largest: n ? Math.abs(lines[0].amountCents) : 0, average: n ? Math.round(sum / n) : 0 };
  });
  let tiles = $derived<StatTile[]>([
    { key: "in", icon: "arrow-down", tone: "ok", value: formatCents(inTotal, { whole: true }), label: "Income" },
    { key: "out", icon: "arrow-up", tone: "danger", value: formatCents(outTotal, { whole: true }), label: "Spending" },
    { key: "net", icon: "scales", inverse: true, value: formatCents(net, { whole: true }), label: "Net", note: net < 0 ? "more went out than came in" : "kept this period" },
    { key: "rate", icon: "piggy-bank", tone: "accent", value: rate === null ? "—" : formatPercent(rate), label: "Saved", note: "of income" },
  ]);
  function choose(t: ReportTab) {
    ontab?.(t);
  }
</script>

<h1>Reports</h1>
<div class="tb-seg tabs" role="group" aria-label="Report">
  {#each TABS as [t, name]}
    <button type="button" aria-pressed={shown === t} onclick={() => choose(t)}>{name}</button>
  {/each}
</div>
{#if shown === "estate"}
<Estate {invoke} />
{:else}
<PeriodBar bind:grain bind:side {invoke} />
<div class="period">
  <button type="button" class="step" aria-label="Previous period" onclick={() => offset--}>‹</button>
  <strong data-testid="report-period">{label}</strong>
  <button type="button" class="step" aria-label="Next period" disabled={offset >= 0} onclick={() => offset++}>›</button>
  {#if offset !== 0}<button type="button" class="link" onclick={() => (offset = 0)}>Back to now</button>{/if}
</div>

<TbStatTiles {tiles} label={`Totals for ${label}`} testid="report-tiles" />

{#if !ready || (inTotal === 0 && outTotal === 0)}
  <div class="tb-empty" data-testid="report-empty"><p>No income or spending in {label}. <TbGoLink to="Documents">Import a statement</TbGoLink>, or step back to an earlier period.</p></div>
{:else if shown === "map"}
  <section class="tb-section">
    <TbPanelHead icon="share-network" title={`Where the money went in ${label}`} />
    <FlowMap {flow} />
    {#if flow.drawn > 0}<p class="note">You spent {formatCents(flow.drawn, { whole: true })} more than came in, so the map shows it coming from savings.</p>{/if}
  </section>
{:else}
  <section class="tb-section">
    <TbPanelHead icon="chart-donut" tone={shown === "income" ? "ok" : "accent"} title={`${shown === "income" ? "Income" : "Spending"} by category, ${label}`} sub="Pick a slice to see its transactions" />
    {#if current.length}<Donut slices={current} label={shown === "income" ? "Income" : "Spending"} bind:picked />{:else}<p class="note">None in this period.</p>{/if}
    {#if parts.length > 1 || (parts.length === 1 && parts[0].category !== picked)}
      <ul class="parts" aria-label={`${picked} subcategories`}>
        {#each parts as p (p.category)}<li><span>{p.category === picked ? `${picked} (itself)` : p.category}</span><b class="num">{formatCents(p.cents, { whole: true })}</b></li>{/each}
      </ul>
    {/if}
  </section>
  <div class="below">
    <section class="tb-section">
      <TbPanelHead icon="list-bullets" title={picked ? `${picked} transactions` : "Biggest transactions"} />
      {#if lines.length}
        <table class="txns">
          <tbody>
            {#each lines.slice(0, 12) as t (t.id)}
              <tr><td class="day">{t.day}</td><td class="payee">{t.payee}</td><td class="cat">{t.category ?? "Uncategorized"}</td><td class="r num" class:neg={t.amountCents < 0}>{formatCents(t.amountCents)}</td></tr>
            {/each}
          </tbody>
        </table>
        {#if lines.length > 12}<p class="note">{lines.length - 12} more in Transactions.</p>{/if}
      {:else}<p class="note">No transactions to list.</p>{/if}
    </section>
    <section class="tb-section sum" data-testid="report-summary">
      <TbPanelHead icon="calculator" title="Summary" />
      <div class="line"><span>Transactions</span><b class="num">{summary.n}</b></div>
      <div class="line"><span>Largest</span><b class="num">{formatCents(summary.largest)}</b></div>
      <div class="line"><span>Average</span><b class="num">{formatCents(summary.average)}</b></div>
      <div class="line"><span>Total</span><b class="num">{formatCents(summary.sum)}</b></div>
    </section>
  </div>
{/if}

{/if}

<style>
  .parts { list-style: none; margin: 12px 0 0; padding: 0 0 0 14px; border-left: 2px solid var(--grid); max-width: 360px; }
  .parts li { display: flex; justify-content: space-between; padding: 3px 0; font-size: 13px; }
  .tabs { margin: 4px 0 16px; }
  .period { display: flex; align-items: center; gap: 8px; margin: -8px 0 16px; }
  .step { width: 26px; padding: 0; }
  .below { display: grid; grid-template-columns: 1fr 260px; gap: 16px; align-items: start; }
  .txns { width: 100%; font-size: 13px; }
  .txns td { padding: 7px 6px; border-bottom: 1px solid color-mix(in srgb, var(--line) 40%, transparent); }
  .day { color: var(--muted); white-space: nowrap; }
  .cat { color: var(--muted); }
  .r { text-align: right; }
  .neg { color: var(--danger); }
  .line { display: flex; justify-content: space-between; padding: 8px 0; border-bottom: 1px solid color-mix(in srgb, var(--line) 40%, transparent); font-size: 13px; }
  .line:last-child { border-bottom: 0; }
  .note { color: var(--muted); font-size: 13px; }
  section { margin-bottom: 16px; }
  @media (max-width: 900px) { .below { grid-template-columns: 1fr; } }
</style>
