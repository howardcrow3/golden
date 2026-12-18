<script lang="ts">
  import ScreenBody from "./ScreenBody.svelte";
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

<header class="scr-head">
  <div>
    <h1>Cash flow</h1>
    <p class="sub">Money in, money out, and what you kept.</p>
  </div>
  <div class="tools"><PeriodBar bind:grain bind:side {invoke} /></div>
</header>
<ScreenBody hint="Nothing to show yet. Import a bank or card statement on Documents and your income and spending appear here." actions={[{ label: "Import a statement", to: "Documents" }, { label: "Connect a bank", to: "Banks" }, { label: "Add a transaction", to: "Transactions" }]}>
<CashFlow {grain} {side} {invoke} />
<MineYoursOurs {invoke} />
<NextWeeks />
<Forecast {invoke} />
</ScreenBody>

<style>
  .scr-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 18px; }
  .scr-head h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; }
  .tools :global(.bar) { margin-bottom: 0; }
</style>
