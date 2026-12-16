<script lang="ts">
  import PeriodBar from "./PeriodBar.svelte";
  import Budgets from "./Budgets.svelte";
  import BusinessTax from "./BusinessTax.svelte";
  import type { Grain } from "./grain";
  import type { Invoke, SideFilter } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
  let business = $state(false);
</script>

<h1>Budget</h1>
<p class="sub">Set a limit for each category and see how much is left.</p>
<PeriodBar bind:grain bind:side bind:business {invoke} />
<Budgets {grain} {side} {invoke} />
{#if business && side !== "personal"}<BusinessTax {invoke} />{/if}

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
