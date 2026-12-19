<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { categoryParents } from "./api";
  import { loadParents, partsOf, rollRows, type Parents } from "./categoryTree";
  import { localToday } from "./localDate";
  import { cashFlow, categories, sideCashFlow, sideCategories, type CategoryRow, type Invoke, type PeriodRow, type SideFilter } from "./api";
  import type { Grain } from "./grain";
  import { formatCents } from "./money";
  import { formatRate, overallSavingsRate, savingsRate } from "./savingsRate";
  import { columnsChart } from "./tbchart";
  import { byTitle, cashFlowTiles, periodLabel, shares } from "./cashFlowTiles";
  import TbStatTiles from "../turtlebox/TbStatTiles.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { iconFor } from "../turtlebox/tb-icon";
  import { hue, type CardGroup, type CardItem } from "../turtlebox/tb-cards";

  let { grain, side = "all", today = localToday(), invoke }: { grain: Grain; side?: SideFilter; today?: Date; invoke?: Invoke } = $props();
  let rows = $state<PeriodRow[]>([]);
  let cats = $state<CategoryRow[]>([]);
  let incomeCats = $state<CategoryRow[]>([]);
  let parents = $state<Parents>({});
  $effect(() => {
    track("categories");
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  let ready = $state(false);
  let open = $state<string | number | null>(null);

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  /** Start of the window: roughly twelve periods back. */
  export function windowStart(t: Date, g: Grain): Date {
    const d = new Date(t);
    const back = { week: 12 * 7, month: 365, quarter: 3 * 365, year: 5 * 365 }[g];
    d.setUTCDate(d.getUTCDate() - back);
    return d;
  }

  $effect(() => {
    track(...MONEY);
    const g = grain;
    const sd = side;
    (async () => {
      try {
        rows = sd === "all" ? await cashFlow(iso(windowStart(today, g)), iso(today), g, invoke) : await sideCashFlow(iso(windowStart(today, g)), iso(today), g, sd, invoke);
        // Categories for the latest period that has activity.
        const last = [...rows].reverse().find((r) => r.count > 0);
        const load = (income: boolean) => (sd === "all" ? categories(iso(today), g, income, invoke) : sideCategories(iso(today), g, income, sd, invoke));
        cats = last ? await load(false) : [];
        incomeCats = last ? await load(true).catch(() => []) : [];
        ready = true;
      } catch {
        rows = [];
        ready = false;
      }
    })();
  });
  let active = $derived(rows.filter((r) => r.count > 0));
  let overall = $derived(overallSavingsRate(active));
  let tiles = $derived(cashFlowTiles(rows, grain));
  let chart = $derived({
    cats: rows.map((r) => periodLabel(r.period, grain)),
    series: [
      { name: "In", color: "var(--ok)", values: rows.map((r) => r.incomeCents / 100) },
      { name: "Out", color: "color-mix(in srgb, var(--danger) 60%, #f3c4b8)", values: rows.map((r) => r.spendingCents / 100) },
    ],
    height: 220,
    label: `Income and spending by ${grain}`,
  });

  type Row = CardItem & { parts: CategoryRow[] };
  function groupOf(key: string, title: string, color: string, list: CategoryRow[], tone: "ok" | "accent"): CardGroup<Row> {
    const rolled = rollRows(list, parents).filter((c) => c.cents > 0);
    const share = shares(rolled);
    const total = rolled.reduce((s, c) => s + c.cents, 0);
    return {
      key, title, color, total: formatCents(total, { whole: true }), note: `this ${grain}`,
      emptyText: key === "in" ? `Nothing came in this ${grain} yet.` : `Nothing went out this ${grain} yet.`,
      items: rolled.map((c) => {
        const parts = partsOf(list, parents, c.category);
        const subs = parts.filter((p) => p.category !== c.category).map((p) => p.category);
        return {
          key: `${key}:${c.category}`, title: c.category, parts,
          details: subs.length ? [subs.slice(0, 3).join(", ") + (subs.length > 3 ? ` and ${subs.length - 3} more` : "")] : [],
          amount: formatCents(c.cents, { whole: true }), amountTone: tone === "ok" ? "ok" : undefined,
          amountNote: `${share.get(c.category) ?? 0}% of money ${key}`,
          progress: { value: (share.get(c.category) ?? 0) / 100, tone },
        };
      }),
    };
  }
  let groups = $derived(
    [incomeCats.length ? groupOf("in", "Money in", "var(--ok)", incomeCats, "ok") : null, groupOf("out", "Money out", "var(--danger)", cats, "accent")].filter(
      (g): g is CardGroup<Row> => g !== null,
    ),
  );
</script>

{#snippet lead(item: Row)}
  <span class="cf-lead" style={`--h:${hue(item.title)}`}><TbIcon name={iconFor(item.title, String(item.key).startsWith("in:") ? "money-wavy" : "tag")} weight="duotone" /></span>
{/snippet}
{#snippet detail(item: Row)}
  {#if item.parts.length > 1 || (item.parts.length === 1 && item.parts[0].category !== item.title)}
    <ul class="parts">
      {#each item.parts as p (p.category)}<li><span>{p.category === item.title ? `${item.title} (itself)` : p.category}</span><span class="num">{formatCents(p.cents, { whole: true })}</span></li>{/each}
    </ul>
  {:else}
    <p class="muted">No subcategories. Add them on Categories to split this up.</p>
  {/if}
{/snippet}

{#if ready && active.length > 0}
  <TbStatTiles {tiles} label="Cash flow at a glance" testid="cashflow-tiles" />
  <section class="tb-section" data-testid="cashflow">
    <header class="cf-head">
      <h2>{byTitle(grain)}</h2>
      {#if overall !== null}
        <p class="rate" data-testid="savings-rate">You kept <b class="num" class:neg={overall < 0}>{formatRate(overall)}</b> of your income {active.length === 1 ? `in ${active[0].period}` : `over these ${active.length} ${grain}s`}.</p>
      {/if}
    </header>
    <div class="chart" use:columnsChart={chart} data-testid="cashflow-chart"></div>
    <details class="every">
      <summary>Every {grain}, in numbers</summary>
      <table>
        <thead><tr><th>Period</th><th class="r">Income</th><th class="r">Spending</th><th class="r">Net</th><th class="r" title="Net as a share of income">Saved</th></tr></thead>
        <tbody>
          {#each rows as r}
            <tr><td>{r.period}</td><td class="r num">{formatCents(r.incomeCents, { whole: true })}</td><td class="r num">{formatCents(r.spendingCents, { whole: true })}</td><td class="r num" class:neg={r.netCents < 0}>{formatCents(r.netCents, { whole: true })}</td><td class="r num" class:neg={r.netCents < 0 && r.incomeCents > 0}>{formatRate(savingsRate(r.incomeCents, r.netCents))}</td></tr>
          {/each}
        </tbody>
      </table>
    </details>
  </section>
  {#if cats.length > 0 || incomeCats.length > 0}
    <div class="cf-cats" data-testid="categories">
      <TbCardList {groups} label={`Money in and out this ${grain}`} noun={{ one: "category", many: "categories" }} {lead} {detail} bind:open storageKey="golden.cashflow.groups" />
    </div>
  {/if}
{/if}

<style>
  .cf-head { display: flex; justify-content: space-between; align-items: baseline; gap: 12px; flex-wrap: wrap; margin-bottom: 8px; }
  .cf-head h2 { margin: 0; }
  .rate { margin: 0; color: var(--muted); font-size: 13px; }
  .rate b { color: var(--ink); }
  .chart { margin: 4px 0 8px; }
  .every summary { cursor: pointer; color: var(--muted); font-size: 13px; padding: 6px 0; }
  .every summary:hover { color: var(--ink); }
  .cf-cats { margin-top: 18px; }
  .cf-lead { width: 100%; height: 100%; display: grid; place-items: center; color: #fff; background: linear-gradient(155deg, hsl(var(--h) 55% 62%), hsl(var(--h) 48% 42%)); }
  .cf-lead :global(.tb-icon) { width: 55%; height: 55%; --tb-icon-duo: #fff; }
  .parts { list-style: none; margin: 0; padding: 0; }
  .parts li { display: flex; justify-content: space-between; padding: 6px 0; font-size: 13px; color: var(--body); }
  .parts li + li { border-top: 1px solid color-mix(in srgb, var(--ink) 6%, transparent); }
  .muted { color: var(--muted); font-size: 13px; margin: 0; }
  .num { font-variant-numeric: tabular-nums; }
  .r { text-align: right; }
  .neg { color: var(--bad); }
  table { width: 100%; border-collapse: collapse; }
</style>
