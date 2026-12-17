<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { localToday } from "./localDate";
  import { cashFlow, sideCashFlow, type Invoke, type PeriodRow, type SideFilter } from "./api";
  import type { Grain } from "./grain";
  import { formatCents } from "./money";

  let { grain, side = "all", today = localToday(), invoke }: { grain: Grain; side?: SideFilter; today?: Date; invoke?: Invoke } = $props();
  let latest = $state<PeriodRow | null>(null);

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    track(...MONEY);
    const g = grain;
    const sd = side;
    (async () => {
      try {
        const from = new Date(today);
        from.setUTCDate(from.getUTCDate() - { week: 14, month: 62, quarter: 190, year: 750 }[g]);
        const rows = sd === "all" ? await cashFlow(iso(from), iso(today), g, invoke) : await sideCashFlow(iso(from), iso(today), g, sd, invoke);
        latest = [...rows].reverse().find((r) => r.count > 0) ?? null;
      } catch {
        latest = null;
      }
    })();
  });

  /** Share of income kept, as a whole percent; null when there was no income. */
  export function savingsRate(r: PeriodRow): number | null {
    return r.incomeCents > 0 ? Math.round((r.netCents / r.incomeCents) * 100) : null;
  }
  let rate = $derived(latest ? savingsRate(latest) : null);
</script>

{#if latest}
  <section class="tb-section" data-testid="this-period">
    <h2>{latest.period}</h2>
    <div class="kpis">
      <div class="kpi"><span class="lab">Income</span><b class="val num" data-testid="tp-income">{formatCents(latest.incomeCents, { whole: true })}</b></div>
      <div class="kpi"><span class="lab">Spending</span><b class="val num" data-testid="tp-spending">{formatCents(latest.spendingCents, { whole: true })}</b></div>
      <div class="kpi"><span class="lab">Kept</span><b class="val num" class:neg={latest.netCents < 0} data-testid="tp-net">{formatCents(latest.netCents, { whole: true })}</b></div>
    </div>
    {#if rate !== null}
      <p class="rate" data-testid="tp-rate">{rate >= 0 ? `You kept ${rate}% of what came in.` : `You spent ${-rate}% more than came in.`}</p>
    {/if}
  </section>
{/if}

<style>
  .neg { color: var(--danger); }
  .rate { color: var(--muted); margin: 0; }
</style>
