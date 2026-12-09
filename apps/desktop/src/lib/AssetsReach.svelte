<script lang="ts">
  import type { QuickPlanResult } from "./api";
  import { formatCents, parseDollars } from "./money";

  /** "Retire when savings reach $X": when the middle outcome first gets there. */
  let {
    result,
    retireAge = null,
    onretire,
  }: {
    result: QuickPlanResult;
    /** The first person's planned retirement age; the button shows only when the target comes sooner. */
    retireAge?: number | null;
    /** Retire at the age the target is reached. Before retirement the plan is unchanged, so the answer holds. */
    onretire?: (age: number) => void;
  } = $props();
  let target = $state("1,000,000");
  let hit = $derived.by(() => {
    const c = parseDollars(target);
    if (c === null || c <= 0) return null;
    const row = result.years.find((y) => (y.p50Cents ?? y.balanceCents) >= c);
    return { cents: c, row: row ?? null };
  });
</script>

<div class="reach" data-testid="assets-reach">
  <label>When do my savings reach <input bind:value={target} aria-label="Savings target" inputmode="numeric" size="10" />?</label>
  {#if hit}
    <p data-testid="assets-reach-answer">
      {#if hit.row}
        In {hit.row.year}, at age {hit.row.age}, in the middle outcome (today's dollars).
        {#if onretire && retireAge != null && hit.row.age < retireAge}
          <button type="button" onclick={() => onretire?.(hit!.row!.age)}>Retire at {hit.row.age} instead of {retireAge}</button>
        {/if}
      {:else}
        Not within the plan: the middle outcome never reaches {formatCents(hit.cents, { whole: true })}.
      {/if}
    </p>
  {/if}
</div>

<style>
  .reach { font-size: 13px; margin: 8px 0; }
</style>
