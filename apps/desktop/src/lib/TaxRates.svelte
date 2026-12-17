<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  // Income by tax rate: a heatmap of how much income lands in each federal bracket, year by year.
  import { taxByRate, type Household, type Invoke, type YearByRate, type YearPoint } from "./api";
  import { formatCents, formatPercent } from "./money";
  import { shortMoney } from "./planCharts";
  import { lifetimeByRate } from "./taxLifetime";

  let { years, filing = "married_joint", filingAssumed = false, invoke }: { years: YearPoint[]; filing?: Household["filing"]; filingAssumed?: boolean; invoke?: Invoke } = $props();
  const FILINGS: [Household["filing"], string][] = [["single", "Single"], ["married_joint", "Married filing jointly"], ["married_separate", "Married filing separately"], ["head_of_household", "Head of household"]];

  let fs = $state<Household["filing"]>("married_joint");
  $effect(() => { fs = filing; });
  let rows = $state<YearByRate[]>([]);
  let error = $state("");
  let picked = $state<YearByRate | null>(null);

  $effect(() => {
    track(...PLAN);
    const f = fs;
    const ys = years.map((y) => ({ year: y.year, agiCents: y.agiCents ?? 0 }));
    (async () => {
      try {
        rows = await taxByRate(f, ys, invoke);
        error = "";
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  let rates = $derived(rows[0]?.slices.map((s) => s.rate) ?? []);
  let top = $derived(Math.max(1, ...rows.flatMap((r) => r.slices.map((s) => s.cents))));
  let used = $derived(rates.filter((_, k) => rows.some((r) => r.slices[k].cents > 0)));
  let life = $derived(lifetimeByRate(rows));
  let lifetimeTax = $derived(life.taxCents);
  let topRate = $derived(Math.max(0, ...rows.map((r) => [...r.slices].reverse().find((s) => s.cents > 0)?.rate ?? 0)));
  const label = (rate: number) => (rate === 0 ? "Not taxed" : formatPercent(rate, 0));
  const shade = (cents: number) => (cents <= 0 ? "transparent" : `color-mix(in srgb, var(--s2) ${Math.round(12 + 88 * Math.sqrt(cents / top))}%, transparent)`);
  const every = $derived(Math.max(1, Math.ceil(rows.length / 12)));
</script>

<div class="tr" data-testid="tax-rates">
  <div class="bar">
    <label>Filing as
      <select bind:value={fs} aria-label="Filing status">
        {#each FILINGS as [v, name]}<option value={v}>{name}</option>{/each}
      </select>
    </label>
    {#if filingAssumed}<span class="assume" data-testid="tr-assumed">Assumed: change it to match how you file.</span>{/if}
  </div>
  <p class="hint">Federal income tax only. The standard deduction comes off first, then 2026 brackets apply in the plan's dollars. Capital gains rates, credits and state tax are left out.</p>

  {#if error}
    <p class="err" role="alert">{error}</p>
  {:else if rows.length}
    <div class="kpis">
      <div class="kpi"><span class="lab">Federal income tax over the plan</span><span class="val" data-testid="tr-total">{formatCents(lifetimeTax, { whole: true })}</span></div>
      <div class="kpi"><span class="lab">Average rate on all income</span><span class="val" data-testid="tr-avg">{formatPercent(life.averageRate, 1)}</span></div>
      <div class="kpi"><span class="lab">Highest bracket reached</span><span class="val" data-testid="tr-top">{label(topRate)}</span></div>
    </div>
    <table class="life" data-testid="tr-lifetime">
      <caption>Over the whole plan</caption>
      <thead><tr><th scope="col">Rate</th><th scope="col">Income taxed at it</th><th scope="col">Share of income</th><th scope="col">Tax</th><th scope="col">Years reached</th></tr></thead>
      <tbody>
        {#each life.brackets as b}
          <tr>
            <th scope="row">{label(b.rate)}</th>
            <td>{formatCents(b.incomeCents, { whole: true })}</td>
            <td><span class="share"><span style:width="{Math.round(b.share * 100)}%"></span></span>{formatPercent(b.share, 0)}</td>
            <td>{b.rate ? formatCents(b.taxCents, { whole: true }) : "None"}</td>
            <td>{b.years} of {rows.length}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <div class="heat" role="table" aria-label="Income by tax rate and year" style={`grid-template-columns: 80px repeat(${rows.length}, minmax(14px, 1fr))`}>
      <div role="row" class="r">
        <span role="columnheader"></span>
        {#each rows as r, i}<span role="columnheader" class="yr">{i % every === 0 ? r.year : ""}</span>{/each}
      </div>
      {#each [...rates.keys()].reverse() as k}
        {#if used.includes(rates[k])}
          <div role="row" class="r">
            <span role="rowheader" class="rate">{label(rates[k])}</span>
            {#each rows as r}
              <button type="button" role="cell" class="c" style={`background:${shade(r.slices[k].cents)}`}
                aria-label={`${r.year}: ${formatCents(r.slices[k].cents, { whole: true })} taxed at ${label(rates[k])}`}
                title={`${r.year}: ${shortMoney(r.slices[k].cents)} at ${label(rates[k])}`} onclick={() => (picked = r)}></button>
            {/each}
          </div>
        {/if}
      {/each}
      <div role="row" class="r">
        <span role="rowheader" class="rate">Effective</span>
        {#each rows as r}<span role="cell" class="eff">{formatPercent(r.effectiveRate, 0)}</span>{/each}
      </div>
    </div>
    {#if picked}
      <div class="cardx" data-testid="tr-year">
        <strong>{picked.year}</strong>: income {formatCents(picked.agiCents, { whole: true })}, taxable {formatCents(picked.taxableCents, { whole: true })}, tax {formatCents(picked.taxCents, { whole: true })} ({formatPercent(picked.effectiveRate, 1)}).
        <ul>
          {#each picked.slices.filter((s) => s.cents > 0) as s}<li>{label(s.rate)}: {formatCents(s.cents, { whole: true })}</li>{/each}
        </ul>
      </div>
    {:else}
      <p class="hint">Darker squares hold more income. Click a square to see that year.</p>
    {/if}
  {/if}
</div>

<style>
  .tr { display: grid; gap: 10px; }
  .bar { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .assume { background: var(--selected); border: 1px solid var(--line); border-radius: var(--r-md); padding: 3px 8px; font-size: 12px; }
  .heat { display: grid; gap: 2px; overflow-x: auto; }
  .r { display: contents; }
  .rate, .yr { font-size: 11px; color: var(--muted); align-self: center; }
  .yr { text-align: center; }
  .c { height: 22px; width: 100%; padding: 0; border: 1px solid var(--line); border-radius: 2px; min-width: 0; }
  .eff { font-size: 10px; text-align: center; color: var(--body); font-variant-numeric: tabular-nums; }
  .hint { color: var(--muted); margin: 0; font-size: 12px; }
  ul { margin: 6px 0 0; padding-left: 18px; }
  .life { border-collapse: collapse; font-size: 12.5px; font-variant-numeric: tabular-nums; }
  .life caption { text-align: left; font-weight: 600; margin-bottom: 4px; }
  .life th, .life td { text-align: right; padding: 3px 12px 3px 0; border-bottom: 1px solid var(--line); }
  .life th:first-child { text-align: left; }
  .share { display: inline-block; width: 60px; height: 6px; background: var(--line); border-radius: 3px; margin-right: 6px; vertical-align: middle; overflow: hidden; }
  .share span { display: block; height: 100%; background: var(--s2); }
</style>
