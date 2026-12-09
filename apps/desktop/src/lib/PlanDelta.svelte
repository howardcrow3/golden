<script lang="ts">
  import type { QuickPlanResult } from "./api";
  import { planDelta } from "./planDelta";

  let { before, after, ondismiss }: { before: QuickPlanResult; after: QuickPlanResult; ondismiss?: () => void } = $props();
  let lines = $derived(planDelta(before, after));
</script>

<div class="card delta" role="status" data-testid="plan-delta">
  <div class="head">
    <b>Plan updated</b>
    <button type="button" class="link" aria-label="Dismiss plan changes" onclick={() => ondismiss?.()}>×</button>
  </div>
  {#if lines.length === 0}
    <p class="muted">No real change in the results.</p>
  {:else}
    <ul>
      {#each lines as l (l.key)}
        <li class={l.tone}>{l.label}: <span class="num">{l.before}</span> → <span class="num">{l.after}</span></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .delta { margin: 12px 0; padding: 10px 14px; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  ul { margin: 6px 0 0; padding-left: 18px; }
  .good { color: var(--good, var(--accent)); }
  .bad { color: var(--bad); }
  .muted { color: var(--muted); margin: 6px 0 0; }
</style>
