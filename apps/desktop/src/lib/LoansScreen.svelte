<script lang="ts">
  import Debts from "./Debts.svelte";
  import Offset from "./Offset.svelte";
  import AddButtons from "./AddButtons.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<div class="head"><h1>Loans</h1><AddButtons asset={false} /></div>
<p class="sub">Cards, loans and the mortgage: what you owe and how fast it can be paid off.</p>
<Debts {invoke} />
<Offset {invoke} />

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .head h1 { margin: 0 0 6px; }
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
