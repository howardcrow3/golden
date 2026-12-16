<script lang="ts">
  // Explore the plan: build charts from any figure, look at one year in detail, or see a whole life mapped out.
  // Works before anything is entered: the example household stands in, and says so.
  import { getHousehold, householdIsSaved, runPlan, type Household, type Invoke, type PersonRow, type QuickPlanResult } from "./api";
  import ChartBuilder from "./ChartBuilder.svelte";
  import YearExplorer from "./YearExplorer.svelte";
  import LifeMap from "./LifeMap.svelte";
  import TaxRates from "./TaxRates.svelte";
  import TaxStrategyGrid from "./TaxStrategyGrid.svelte";

  export type ExploreTab = "charts" | "year" | "life" | "tax" | "strategies";
  const TABS: [ExploreTab, string][] = [["charts", "Charts"], ["year", "A year"], ["life", "Life map"], ["tax", "Tax rates"], ["strategies", "Tax strategies"]];
  const RUNS = 300;

  let { tab = "charts", ontab, onnavigate, invoke }: { tab?: string; ontab?: (t: ExploreTab) => void; onnavigate?: (page: string) => void; invoke?: Invoke } = $props();
  let shown = $derived<ExploreTab>(TABS.some(([t]) => t === tab) ? (tab as ExploreTab) : "charts");
  let plan = $state<QuickPlanResult | null>(null);
  let example = $state(false);
  let people = $state<PersonRow[]>([]);
  let filing = $state<Household["filing"] | null>(null);
  let error = $state("");

  $effect(() => {
    (async () => {
      try {
        const [r, saved] = await Promise.all([runPlan(RUNS, invoke), householdIsSaved(invoke).catch(() => true)]);
        plan = r;
        example = !saved;
        const h = await getHousehold(invoke).catch(() => null);
        people = h?.people ?? [];
        filing = h?.filing ?? null;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });
</script>

<h1>Explore the plan</h1>
<div class="tb-seg tabs" role="group" aria-label="Explore">
  {#each TABS as [t, name]}
    <button type="button" aria-pressed={shown === t} onclick={() => ontab?.(t)}>{name}</button>
  {/each}
</div>

{#if example}
  <p class="assume" data-testid="explore-example">
    These figures come from an example household, so every number here is an assumption.
    <button type="button" class="link" onclick={() => onnavigate?.("Retirement")}>Enter your own details</button> to make them yours.
  </p>
{/if}

{#if error}
  <p class="err" role="alert">{error}</p>
{:else if !plan}
  <p class="hint">Working out the plan…</p>
{:else if shown === "charts"}
  <ChartBuilder years={plan.years} />
{:else if shown === "year"}
  <YearExplorer years={plan.years} milestones={plan.milestones ?? []} />
{:else if shown === "life"}
  <LifeMap {people} milestones={plan.milestones ?? []} horizonAge={plan.horizonAge} />
{:else if shown === "strategies"}
  <TaxStrategyGrid {invoke} />
{:else if shown === "tax"}
  <TaxRates years={plan.years} filing={filing ?? (people.length > 1 ? "married_joint" : "single")} filingAssumed={example || !filing} {invoke} />
{/if}

<style>
  .tabs { margin: 4px 0 12px; }
  .assume { background: var(--selected); border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px 12px; margin: 0 0 12px; font-size: 12.5px; }
  .hint { color: var(--muted); }
</style>
