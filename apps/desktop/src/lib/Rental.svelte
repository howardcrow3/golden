<script lang="ts">
  import { formatCents, formatPercent, parseDollars } from "./money";
  import { rental } from "./rentalMath";

  /** `onadd` puts the net rent into the plan as taxable income (cents a year). */
  let { onadd }: { onadd?: (label: string, yearlyCents: number) => void } = $props();
  let open = $state(false);
  let price = $state("300,000");
  let down = $state("20");
  let rate = $state("6.5");
  let years = $state("30");
  let rent = $state("2,500");
  let vacancy = $state("5");
  let fixed = $state("6,000");
  let maintenance = $state("8");
  let management = $state("0");

  const num = (s: string) => Number(String(s).replace(/[%,\s]/g, ""));
  let r = $derived.by(() => {
    const p = parseDollars(price);
    const m = parseDollars(rent);
    const f = parseDollars(fixed);
    if (p === null || m === null || f === null) return null;
    const vals = [down, rate, years, vacancy, maintenance, management].map(num);
    if (vals.some((v) => !Number.isFinite(v) || v < 0)) return null;
    const [d, rt, y, v, mt, mg] = vals;
    return rental({ priceCents: p, downPct: d, ratePct: rt, years: y, rentMonthlyCents: m, vacancyPct: v, fixedYearlyCents: f, maintenancePct: mt, managementPct: mg });
  });
</script>

<section class="card" aria-label="Rental property">
  <button type="button" class="link" onclick={() => (open = !open)} aria-expanded={open}>{open ? "Hide" : "Check"} a rental property</button>
  {#if open}
    <div class="grid">
      <label>Price <input bind:value={price} aria-label="Rental price" inputmode="numeric" /></label>
      <label>Down % <input bind:value={down} aria-label="Rental down payment" size="4" /></label>
      <label>Rate % <input bind:value={rate} aria-label="Rental mortgage rate" size="4" /></label>
      <label>Years <input bind:value={years} aria-label="Rental mortgage years" size="4" /></label>
      <label>Rent a month <input bind:value={rent} aria-label="Monthly rent" inputmode="numeric" /></label>
      <label>Vacancy % <input bind:value={vacancy} aria-label="Vacancy" size="4" /></label>
      <label>Tax, insurance, HOA a year <input bind:value={fixed} aria-label="Rental fixed costs" inputmode="numeric" /></label>
      <label>Upkeep % of rent <input bind:value={maintenance} aria-label="Upkeep" size="4" /></label>
      <label>Management % of rent <input bind:value={management} aria-label="Management" size="4" /></label>
    </div>
    {#if r}
      <dl data-testid="rental-result">
        <dt>Rent after vacancy</dt><dd>{formatCents(r.grossRentCents, { whole: true })} a year</dd>
        <dt>Running costs</dt><dd>{formatCents(r.operatingCostsCents, { whole: true })}</dd>
        <dt>Net operating income</dt><dd>{formatCents(r.noiCents, { whole: true })} · cap rate {formatPercent(r.capRate, 1)}</dd>
        <dt>Mortgage</dt><dd>{formatCents(r.mortgageYearlyCents, { whole: true })} a year</dd>
        <dt>Cash flow</dt><dd class:bad={r.cashFlowCents < 0} data-testid="rental-flow">{formatCents(r.cashFlowCents, { whole: true })} a year · {formatPercent(r.cashOnCash, 1)} on {formatCents(r.cashInCents, { whole: true })} down</dd>
      </dl>
      {#if onadd && r.noiCents > 0}
        <button type="button" onclick={() => onadd?.("Rental income", r!.noiCents)}>Add {formatCents(r.noiCents, { whole: true })} a year of rent to the plan</button>
        <p class="hint">Added as taxable income before the mortgage. Put the down payment in planned costs and the mortgage payment in spending if you are buying.</p>
      {/if}
    {:else}
      <p class="hint">Enter dollar amounts and percentages.</p>
    {/if}
  {/if}
</section>

<style>
  .grid { display: flex; flex-wrap: wrap; gap: 10px; margin: 8px 0; }
  .grid label { display: flex; flex-direction: column; font-size: 12px; color: var(--muted); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; font-size: 13px; }
  dt { color: var(--muted); }
  dd { margin: 0; }
  .bad { color: var(--bad); }
  .hint { color: var(--muted); font-size: 12px; }
</style>
