<script lang="ts">
  import PeriodBar from "./PeriodBar.svelte";
  import BudgetGrid from "./BudgetGrid.svelte";
  import Budgets from "./Budgets.svelte";
  import ScreenBody from "./ScreenBody.svelte";
  import TbStatTiles, { type StatTile } from "../turtlebox/TbStatTiles.svelte";
  import BusinessTax from "./BusinessTax.svelte";
  import { GRAINS, GRAIN_LABEL, type Grain } from "./grain";
  import type { Invoke, SideFilter } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
  let business = $state(false);
  let tiles = $state<StatTile[]>([]);
</script>

<header class="scr-head">
  <div>
    <h1>Budget</h1>
    <p class="sub">What you planned, what you spent, and what's left.</p>
  </div>
  <div class="tools">
    <PeriodBar bind:side bind:business grains={false} {invoke} />
    <div class="tb-seg" role="group" aria-label="Time grain">
      {#each GRAINS as g}
        <button type="button" aria-pressed={grain === g} onclick={() => (grain = g)}>{GRAIN_LABEL[g]}</button>
      {/each}
    </div>
  </div>
</header>
<TbStatTiles {tiles} label="Budget at a glance" testid="budget-tiles" />
<ScreenBody hint="No limits yet. Once a statement is imported, each spending category shows here with a limit you can set and what is left of it." actions={[{ label: "Import a statement", to: "Documents" }, { label: "Connect a bank", to: "Banks" }]}>
  <Budgets {grain} {side} {invoke} bind:tiles />
</ScreenBody>
<BudgetGrid {side} {invoke} />
{#if business && side !== "personal"}<BusinessTax {invoke} />{/if}

<style>
  .scr-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 18px; }
  .scr-head h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; }
  .tools { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .tools :global(.bar) { margin-bottom: 0; }
</style>
