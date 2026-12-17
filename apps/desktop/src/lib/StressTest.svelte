<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import { stressTest, type Invoke, type StressResult } from "./api";
  import { formatCents } from "./money";

  let { invoke, refresh }: { invoke?: Invoke; refresh?: unknown } = $props();
  let data = $state<StressResult | null>(null);
  let error = $state("");

  $effect(() => {
    track(...PLAN);
    void refresh;
    (async () => {
      try {
        const r = await stressTest(invoke);
        data = r && Array.isArray(r.rows) ? r : null;
        error = "";
      } catch (e) {
        data = null;
        error = String(e);
      }
    })();
  });
</script>

{#if data}
  <section class="card" aria-label="Stress tests" data-testid="stress-test">
    <h3>Bad-luck tests</h3>
    <p class="hint">Your plan through a few bad stretches that start the year you retire ({data.retireYear}). Averages hide these; the order of returns matters most early in retirement.</p>
    <table>
      <thead><tr><th>What happens</th><th>Money lasts?</th><th class="num">Left at the end</th></tr></thead>
      <tbody>
        {#each data.rows as r (r.key)}
          <tr title={r.what}>
            <td><strong>{r.name}</strong><br /><span class="hint">{r.what}</span></td>
            <td class:bad={!r.succeeded} data-testid={`stress-${r.key}`}>{r.succeeded ? "Yes" : `Runs out in ${r.depletedYear}`}</td>
            <td class="num">{formatCents(r.finalCents, { whole: true })}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{:else if error}
  <p class="hint">Bad-luck tests need a saved plan.</p>
{/if}

<style>
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th, td { text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--line); vertical-align: top; }
  .num { text-align: right; }
  .hint { color: var(--muted); font-size: 12px; }
  .bad { color: var(--bad); }
</style>
