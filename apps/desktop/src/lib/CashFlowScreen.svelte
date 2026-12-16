<script lang="ts">
  import PeriodBar from "./PeriodBar.svelte";
  import CashFlow from "./CashFlow.svelte";
  import Forecast from "./Forecast.svelte";
  import NextWeeks from "./NextWeeks.svelte";
  import MineYoursOurs from "./MineYoursOurs.svelte";
  import type { Grain } from "./grain";
  import type { Invoke, SideFilter } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
</script>

<h1>Cash flow</h1>
<p class="sub">What came in, what went out and what you kept, period by period.</p>
<PeriodBar bind:grain bind:side {invoke} />
<CashFlow {grain} {side} {invoke} />
<MineYoursOurs {invoke} />
<NextWeeks />
<Forecast {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
