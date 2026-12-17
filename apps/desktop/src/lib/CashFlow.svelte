<script lang="ts">
  import { categoryParents } from "./api";
  import { loadParents, partsOf, rollRows, type Parents } from "./categoryTree";
  import { localToday } from "./localDate";
  import { cashFlow, categories, sideCashFlow, sideCategories, type CategoryRow, type Invoke, type PeriodRow, type SideFilter } from "./api";
  import type { Grain } from "./grain";
  import { formatCents } from "./money";
  import { formatRate, overallSavingsRate, savingsRate } from "./savingsRate";
  import { columnsChart } from "./tbchart";

  let { grain, side = "all", today = localToday(), invoke }: { grain: Grain; side?: SideFilter; today?: Date; invoke?: Invoke } = $props();
  let rows = $state<PeriodRow[]>([]);
  let cats = $state<CategoryRow[]>([]);
  let parents = $state<Parents>({});
  $effect(() => {
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  // Subcategories roll up into their parent, listed underneath it.
  let rolled = $derived(rollRows(cats, parents));
  let ready = $state(false);

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  /** Start of the window: roughly twelve periods back. */
  export function windowStart(t: Date, g: Grain): Date {
    const d = new Date(t);
    const back = { week: 12 * 7, month: 365, quarter: 3 * 365, year: 5 * 365 }[g];
    d.setUTCDate(d.getUTCDate() - back);
    return d;
  }

  $effect(() => {
    const g = grain;
    const sd = side;
    (async () => {
      try {
        rows = sd === "all" ? await cashFlow(iso(windowStart(today, g)), iso(today), g, invoke) : await sideCashFlow(iso(windowStart(today, g)), iso(today), g, sd, invoke);
        // Categories for the latest period that has activity.
        const last = [...rows].reverse().find((r) => r.count > 0);
        cats = last ? (sd === "all" ? await categories(iso(today), g, false, invoke) : await sideCategories(iso(today), g, false, sd, invoke)) : [];
        ready = true;
      } catch {
        rows = [];
        ready = false;
      }
    })();
  });
  let active = $derived(rows.filter((r) => r.count > 0));
  let overall = $derived(overallSavingsRate(active));
  let chart = $derived({
    cats: rows.map((r) => r.period),
    series: [
      { name: "Income", color: "var(--s1)", values: rows.map((r) => r.incomeCents / 100) },
      { name: "Spending", color: "var(--s2)", values: rows.map((r) => r.spendingCents / 100) },
    ],
    height: 200,
    label: `Income and spending by ${grain}`,
  });
</script>

{#if ready && active.length > 0}
  <section class="tb-section" data-testid="cashflow">
    <h2>Cash flow by {grain}</h2>
    {#if overall !== null}
      <p class="rate" data-testid="savings-rate">You kept <b class="num" class:neg={overall < 0}>{formatRate(overall)}</b> of your income {active.length === 1 ? `in ${active[0].period}` : `over these ${active.length} ${grain}s`}.</p>
    {/if}
    <div class="chart" use:columnsChart={chart} data-testid="cashflow-chart"></div>
    <table>
      <thead><tr><th>Period</th><th class="r">Income</th><th class="r">Spending</th><th class="r">Net</th><th class="r" title="Net as a share of income">Saved</th></tr></thead>
      <tbody>
        {#each rows as r}
          <tr><td>{r.period}</td><td class="r num">{formatCents(r.incomeCents, { whole: true })}</td><td class="r num">{formatCents(r.spendingCents, { whole: true })}</td><td class="r num" class:neg={r.netCents < 0}>{formatCents(r.netCents, { whole: true })}</td><td class="r num" class:neg={r.netCents < 0 && r.incomeCents > 0}>{formatRate(savingsRate(r.incomeCents, r.netCents))}</td></tr>
        {/each}
      </tbody>
    </table>
  </section>
  {#if cats.length > 0}
    <section class="tb-section" data-testid="categories">
      <h2>Spending by category this {grain}</h2>
      {#each rolled as c (c.category)}
        {@const parts = partsOf(cats, parents, c.category)}
        <div class="line"><span>{c.category}</span><b class="num">{formatCents(c.cents, { whole: true })}</b></div>
        {#if parts.length > 1 || (parts.length === 1 && parts[0].category !== c.category)}
          {#each parts as p (p.category)}<div class="line sub"><span>{p.category === c.category ? `${c.category} (itself)` : p.category}</span><span class="num">{formatCents(p.cents, { whole: true })}</span></div>{/each}
        {/if}
      {/each}
    </section>
  {/if}
{/if}

<style>
  .line.sub { padding-left: 18px; font-size: 13px; color: var(--muted); }
  section { margin-top: 16px; }
  .chart { margin-bottom: 12px; }
  .rate { margin: 0 0 10px; color: var(--muted); }
  .rate b { color: var(--ink); }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 6px 0; border-bottom: 1px solid var(--line); text-align: left; font-weight: normal; }
  th { color: var(--muted); font-size: 12px; }
  .r { text-align: right; }
  .neg { color: var(--bad); }
  .line { display: flex; justify-content: space-between; padding: 6px 0; border-bottom: 1px solid var(--line); }
</style>
