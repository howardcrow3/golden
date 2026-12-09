<script lang="ts">
  import type { Household, QuickPlanResult } from "./api";
  import { planMetrics } from "./planMetrics";

  let { household, result, thisYear }: { household: Household; result: QuickPlanResult; thisYear: number } = $props();
  let metrics = $derived(planMetrics(household, result, thisYear));
  const WORD = { good: "Good", watch: "Watch", act: "Act" } as const;
</script>

<section class="card" aria-label="Plan health" data-testid="plan-metrics">
  <h3>Plan health</h3>
  <ul>
    {#each metrics as m (m.key)}
      <li title={m.why}>
        <span>{m.label}</span>
        <span class="num">{m.value}</span>
        <span class={`pill ${m.rating}`} data-testid={`metric-${m.key}`}>{WORD[m.rating]}</span>
      </li>
    {/each}
  </ul>
</section>

<style>
  ul { list-style: none; padding: 0; margin: 0; }
  li { display: grid; grid-template-columns: 1fr auto 64px; gap: 12px; align-items: center; padding: 4px 0; border-bottom: 1px solid var(--line); }
  .pill { font-size: 12px; text-align: center; border-radius: 10px; padding: 1px 6px; border: 1px solid var(--line); }
  .good { color: var(--good, #067647); }
  .watch { color: var(--warn, #b54708); }
  .act { color: var(--bad); }
</style>
