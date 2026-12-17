<script lang="ts">
  import { onDataChange, PLAN } from "./dataChanges.svelte";
  import { taxPlanSearch, type Invoke, type TaxPlanSearch } from "./api";
  import { formatCents, formatPercent } from "./money";

  let { invoke, refresh, onuse }: { invoke?: Invoke; refresh?: unknown; onuse?: (order: string) => void } = $props();
  let data = $state<TaxPlanSearch | null>(null);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    void refresh;
    data = null;
  });
  // A result on screen is worked out again when the plan's data changes anywhere.
  $effect(() =>
    onDataChange(PLAN, () => {
      if (data) void search();
    }),
  );

  const ORDER: Record<string, string> = {
    standard: "Cash and taxable, then pre-tax, then Roth",
    traditional_first: "Pre-tax first",
    roth_first: "Roth first",
    blended: "All three in proportion",
  };

  async function search() {
    busy = true;
    error = "";
    try {
      const r = await taxPlanSearch(75, invoke);
      data = r && Array.isArray(r.rows) ? r : null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  let current = $derived(data?.rows.find((r) => r.current) ?? null);
</script>

<section class="card" aria-label="Find a better tax plan" data-testid="tax-plan-search">
  <h3>Find a better tax plan</h3>
  <p class="hint">Tries every withdrawal order with every Roth conversion strategy (converting until 75) and ranks them by what's left after tax, keeping only plans about as safe as yours.</p>
  <button type="button" onclick={search} disabled={busy}>{busy ? "Searching…" : "Search"}</button>
  {#if data && current}
    <p class="hint">Tried {data.tried} combinations.</p>
    <table>
      <thead><tr><th>Draw from</th><th>Roth conversions</th><th class="num">Lifetime tax</th><th class="num">Left after tax</th><th class="num">Chance</th><th></th></tr></thead>
      <tbody>
        {#each data.rows.slice(0, 5) as r}
          <tr class:current={r.current}>
            <td>{ORDER[r.withdrawalOrder] ?? r.withdrawalOrder}</td>
            <td>{r.conversion}</td>
            <td class="num">{formatCents(r.lifetimeTaxCents, { whole: true })}</td>
            <td class="num">{formatCents(r.legacyCents, { whole: true })}{#if !r.current && r.legacyCents > current.legacyCents} <span class="good">+{formatCents(r.legacyCents - current.legacyCents, { whole: true })}</span>{/if}</td>
            <td class="num">{formatPercent(r.successRate, 0)}</td>
            <td>{#if r.current}<em>Yours</em>{:else if onuse && r.withdrawalOrder !== current.withdrawalOrder}<button type="button" class="link" onclick={() => onuse?.(r.withdrawalOrder)}>Use this order</button>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if !data.rows.slice(0, 5).some((r) => r.current)}<p class="hint">Yours: {formatCents(current.legacyCents, { whole: true })} left after tax, {formatCents(current.lifetimeTaxCents, { whole: true })} lifetime tax.</p>{/if}
    <p class="hint">Conversions are planned with the Roth explorer above; the plan itself doesn't convert yet.</p>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th, td { text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--line); }
  .num { text-align: right; }
  tr.current { background: var(--line); }
  .good { color: var(--good, #067647); font-size: 12px; }
  .hint { color: var(--muted); font-size: 12px; }
  .err { color: var(--bad); }
</style>
