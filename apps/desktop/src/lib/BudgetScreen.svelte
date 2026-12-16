<script lang="ts">
  import PeriodBar from "./PeriodBar.svelte";
  import BudgetGrid from "./BudgetGrid.svelte";
  import Budgets from "./Budgets.svelte";
  import ScreenBody from "./ScreenBody.svelte";
  import BusinessTax from "./BusinessTax.svelte";
  import { GRAINS, GRAIN_LABEL, type Grain } from "./grain";
  import type { Invoke, SideFilter } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
  let business = $state(false);
</script>

<h1>Budget</h1>
<p class="sub">Your cash flow month by month and year by year: what happened, and what is planned ahead.</p>
<PeriodBar bind:side bind:business grains={false} {invoke} />
<BudgetGrid {side} {invoke} />

<h2 class="limits">Limits and what's left</h2>
<div class="tb-seg grain" role="group" aria-label="Time grain">
  {#each GRAINS as g}
    <button type="button" aria-pressed={grain === g} onclick={() => (grain = g)}>{GRAIN_LABEL[g]}</button>
  {/each}
</div>
<ScreenBody hint="No limits yet. Once a statement is imported, each spending category shows here with a limit you can set and what is left of it.">
  <Budgets {grain} {side} {invoke} />
</ScreenBody>
{#if business && side !== "personal"}<BusinessTax {invoke} />{/if}

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .limits { margin-top: 28px; }
  .grain { margin-bottom: 12px; }
</style>
