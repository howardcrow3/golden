<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { PLAN, track } from "./dataChanges.svelte";
  // Compare tax strategies: every withdrawal order against every Roth conversion strategy, as a heatmap.
  import { taxPlanSearch, type Invoke, type TaxPlanRow, type TaxPlanSearch } from "./api";
  import { formatCents, formatPercent } from "./money";
  import { shortMoney } from "./planCharts";

  let { invoke }: { invoke?: Invoke } = $props();
  type Metric = "legacy" | "tax" | "chance";
  const METRICS: [Metric, string][] = [["legacy", "Left after tax"], ["tax", "Lifetime tax"], ["chance", "Chance the money lasts"]];
  const ORDER: Record<string, string> = {
    standard: "Cash and taxable, then pre-tax, then Roth",
    traditional_first: "Pre-tax first",
    roth_first: "Roth first",
    blended: "All three in proportion",
  };

  let data = $state<TaxPlanSearch | null>(null);
  let error = $state("");
  let metric = $state<Metric>("legacy");
  let picked = $state<TaxPlanRow | null>(null);

  $effect(() => {
    track(...PLAN);
    (async () => {
      try {
        const r = await taxPlanSearch(75, invoke);
        data = r && Array.isArray(r.rows) ? r : null;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  let orders = $derived(data ? [...new Set(data.rows.map((r) => r.withdrawalOrder))] : []);
  let conversions = $derived(data ? [...new Set(data.rows.map((r) => r.conversion))] : []);
  const value = (r: TaxPlanRow) => (metric === "legacy" ? r.legacyCents : metric === "tax" ? r.lifetimeTaxCents : r.successRate);
  let vals = $derived(data ? data.rows.map(value) : []);
  let lo = $derived(vals.length ? Math.min(...vals) : 0);
  let hi = $derived(vals.length ? Math.max(...vals) : 1);
  let current = $derived(data?.rows.find((r) => r.current) ?? null);
  let best = $derived.by(() => {
    if (!data?.rows.length) return null;
    return [...data.rows].sort((a, b) => (metric === "tax" ? value(a) - value(b) : value(b) - value(a)))[0];
  });
  const cell = (o: string, c: string) => data?.rows.find((r) => r.withdrawalOrder === o && r.conversion === c) ?? null;
  /** 0 = worst, 1 = best; lower lifetime tax is better. */
  function goodness(r: TaxPlanRow): number {
    if (hi === lo) return 1;
    const f = (value(r) - lo) / (hi - lo);
    return metric === "tax" ? 1 - f : f;
  }
  const show = (r: TaxPlanRow) => (metric === "chance" ? formatPercent(r.successRate, 0) : shortMoney(value(r)));
</script>

<div class="ts" data-testid="tax-strategies">
  <div class="tb-seg" role="group" aria-label="Compare by">
    {#each METRICS as [m, name]}<button type="button" aria-pressed={metric === m} onclick={() => (metric = m)}>{name}</button>{/each}
  </div>
  <p class="hint">Each square is one way to draw down your savings combined with one Roth conversion strategy (converting until 75), run through your plan. Greener is better on the measure you pick.</p>
  {#if error}
    <p class="err" role="alert">{error}</p>
  {:else if !data}
    <p class="hint">Trying every combination…</p>
  {:else}
    <div class="grid" role="table" aria-label="Tax strategies" style={`grid-template-columns: 220px repeat(${conversions.length}, minmax(90px, 1fr))`}>
      <div role="row" class="r"><span role="columnheader" class="h">Draw from \ Convert</span>{#each conversions as c}<span role="columnheader" class="h">{c}</span>{/each}</div>
      {#each orders as o}
        <div role="row" class="r">
          <span role="rowheader" class="h">{ORDER[o] ?? o}</span>
          {#each conversions as c}
            {@const r = cell(o, c)}
            {#if r}
              <button type="button" role="cell" class="c" class:mine={r.current} class:best={best === r}
                style={`background: color-mix(in srgb, var(--ok) ${Math.round(10 + 70 * goodness(r))}%, var(--surface))`}
                aria-label={`${ORDER[o] ?? o}, ${c}: ${show(r)}`} onclick={() => (picked = r)}>{show(r)}{#if r.current}<small>yours</small>{/if}</button>
            {:else}<span role="cell"></span>{/if}
          {/each}
        </div>
      {/each}
    </div>
    {#if best && current}
      <p data-testid="ts-best">
        Best on this measure: <strong>{ORDER[best.withdrawalOrder] ?? best.withdrawalOrder}</strong> with <strong>{best.conversion}</strong>
        {#if best === current}, which is what your plan does now.{:else if metric === "chance"} ({formatPercent(best.successRate, 0)} against your {formatPercent(current.successRate, 0)}).{:else if metric === "tax"} ({formatCents(current.lifetimeTaxCents - best.lifetimeTaxCents, { whole: true })} less tax than yours).{:else} ({formatCents(best.legacyCents - current.legacyCents, { whole: true })} more left after tax than yours).{/if}
      </p>
    {/if}
    {#if picked}
      <p class="cardx" data-testid="ts-picked">{ORDER[picked.withdrawalOrder] ?? picked.withdrawalOrder}, {picked.conversion}: lifetime tax {formatCents(picked.lifetimeTaxCents, { whole: true })}, left after tax {formatCents(picked.legacyCents, { whole: true })}, chance {formatPercent(picked.successRate, 0)}.</p>
    {/if}
    <p class="hint">Tried {data.tried} combinations. Change the withdrawal order on <TbGoLink to="Retirement">Retirement</TbGoLink>; plan conversions with the Roth explorer there.</p>
  {/if}
</div>

<style>
  .ts { display: grid; gap: 10px; }
  .grid { display: grid; gap: 3px; overflow-x: auto; }
  .r { display: contents; }
  .h { font-size: 11.5px; color: var(--muted); align-self: center; }
  .c { width: 100%; height: 40px; display: flex; flex-direction: column; align-items: center; justify-content: center; font-variant-numeric: tabular-nums; border: 1px solid var(--line); line-height: 1.1; }
  .c small { font-size: 10px; color: var(--muted); font-weight: 400; }
  .c.mine { border: 2px solid var(--ink); }
  .c.best { outline: 2px solid var(--ok); outline-offset: 1px; }
  .hint { color: var(--muted); margin: 0; font-size: 12px; }
</style>
