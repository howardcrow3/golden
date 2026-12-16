<script lang="ts">
  import Investments from "./Investments.svelte";
  import PortfolioReturns from "./PortfolioReturns.svelte";
  import Equity from "./Equity.svelte";
  import AddButtons from "./AddButtons.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<div class="head"><h1>Investments</h1><AddButtons debt={false} /></div>
<p class="sub">What you hold, what it costs in fees, how it has done, and stock pay from work.</p>
<Investments {invoke} />
<PortfolioReturns {invoke} />
<Equity {invoke} />

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .head h1 { margin: 0 0 6px; }
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
