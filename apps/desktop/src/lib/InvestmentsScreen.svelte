<script lang="ts">
  import Investments from "./Investments.svelte";
  import PortfolioReturns from "./PortfolioReturns.svelte";
  import Equity from "./Equity.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Investments</h1>
<p class="sub">What you hold, what it costs in fees, how it has done, and stock pay from work.</p>
<Investments {invoke} />
<PortfolioReturns {invoke} />
<Equity {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
