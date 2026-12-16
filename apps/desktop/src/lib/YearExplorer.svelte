<script lang="ts">
  // Explore a year: slide through the plan and see one year's figures together.
  import type { Milestone, YearPoint } from "./api";
  import { formatCents, formatPercent } from "./money";
  import { yearDetail } from "./planCharts";

  let { years, milestones = [], start = 0 }: { years: YearPoint[]; milestones?: Milestone[]; start?: number } = $props();
  let index = $state(0);
  $effect(() => { index = Math.min(Math.max(0, start), Math.max(0, years.length - 1)); });
  let d = $derived(yearDetail(years, index));
  let marks = $derived(d ? milestones.filter((m) => m.year === d.year) : []);
  let topIncome = $derived(d ? Math.max(1, ...d.income.map((r) => r.cents)) : 1);
  const money = (c: number) => formatCents(c, { whole: true });
</script>

{#if !d}
  <p class="hint">The plan has no years to show yet.</p>
{:else}
  <div class="ye" data-testid="year-explorer">
    <div class="pickyear">
      <button type="button" class="step" aria-label="Previous year" disabled={index === 0} onclick={() => index--}>‹</button>
      <input type="range" min="0" max={years.length - 1} bind:value={index} aria-label="Year" />
      <button type="button" class="step" aria-label="Next year" disabled={index >= years.length - 1} onclick={() => index++}>›</button>
      <strong data-testid="ye-year">{d.year} · age {d.age}</strong>
    </div>
    {#if marks.length}
      <p class="marks" data-testid="ye-marks">{#each marks as m, i}{i ? " · " : ""}{m.label}{/each}</p>
    {/if}

    <div class="kpis">
      <div class="kpi"><span class="lab">Saved at year end</span><span class="val" data-testid="ye-balance">{money(d.balanceCents)}</span>
        {#if d.range}<span class="delta">Range {money(d.range.p10)} to {money(d.range.p90)}</span>{/if}</div>
      <div class="kpi"><span class="lab">Money coming in</span><span class="val">{money(d.incomeTotal)}</span></div>
      <div class="kpi"><span class="lab">Spending</span><span class="val">{money(d.spendingCents)}</span>
        {#if d.medicareCents}<span class="delta">incl. Medicare {money(d.medicareCents)}</span>{/if}</div>
      <div class="kpi"><span class="lab">Taxes</span><span class="val" data-testid="ye-taxes">{money(d.taxesCents)}</span>
        <span class="delta">Effective {formatPercent(d.effectiveRate, 1)} · next dollar {formatPercent(d.marginalRate, 0)}</span></div>
    </div>

    <div class="cols">
      <section class="cardx">
        <h2>Where the money comes from</h2>
        <div class="tb-hbars">
          {#each d.income as r}
            <div class="tb-hrow wide"><span class="tb-hname">{r.label}</span>
              <span class="tb-htrack"><span class="tb-hbar" style={`width:${(Math.max(0, r.cents) / topIncome) * 100}%`}></span></span>
              <span class="tb-hval">{money(r.cents)}</span></div>
          {/each}
        </div>
      </section>
      <section class="cardx">
        <h2>The year in numbers</h2>
        <table class="tb-table" data-testid="ye-table">
          <tbody>
            <tr><td>Saved at the start</td><td>{money(d.startBalanceCents)}</td></tr>
            <tr><td>Income on the tax return</td><td>{money(d.agiCents)}</td></tr>
            <tr><td>Income tax</td><td>{money(d.incomeTaxCents)}</td></tr>
            <tr><td>Withdrawal rate</td><td>{d.withdrawalRate === null ? "None" : formatPercent(d.withdrawalRate, 1)}</td></tr>
            <tr><td>Left over after spending and taxes</td><td class:neg={d.leftOverCents < 0}>{money(d.leftOverCents)}</td></tr>
          </tbody>
        </table>
      </section>
    </div>
  </div>
{/if}

<style>
  .ye { display: grid; gap: 12px; }
  .pickyear { display: flex; gap: 8px; align-items: center; }
  .pickyear input[type="range"] { flex: 1; height: auto; padding: 0; border: none; background: none; }
  .marks { margin: 0; color: var(--accent); font-weight: 500; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .wide { grid-template-columns: 170px 1fr 100px; }
  .neg { color: var(--danger); }
  .hint { color: var(--muted); }
</style>
