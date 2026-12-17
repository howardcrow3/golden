<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import { planSummary, type Invoke, type PlanSummary } from "./api";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let s = $state<PlanSummary | null>(null);

  $effect(() => {
    track(...PLAN);
    planSummary(invoke)
      .then((r) => (s = r && typeof r.sentence === "string" ? r : null))
      // A plan that can't run yet (missing birthdates, say) shows nothing here.
      .catch(() => (s = null));
  });
</script>

{#if s}
  <div class="plan-sentence {s.tone}" data-testid="plan-sentence">
    <p>{s.sentence}</p>
    {#if onnavigate}<button type="button" class="link" onclick={() => onnavigate("Retirement")}>{s.example ? "Make it yours" : "See the plan"}</button>{/if}
  </div>
{/if}

<style>
  .plan-sentence { display: flex; gap: 12px; align-items: center; justify-content: space-between; border-left: 4px solid var(--muted); padding: 8px 12px; margin: 0 0 16px; background: transparent; }
  .plan-sentence p { margin: 0; font-size: 15px; flex: 1; min-width: 0; }
  .plan-sentence button { flex-shrink: 0; white-space: nowrap; }
  .good { border-left-color: var(--good, var(--accent)); }
  .ok { border-left-color: var(--warn, #c9a227); }
  .bad { border-left-color: var(--bad); }
</style>
