<script lang="ts">
  import Debts from "./Debts.svelte";
  import Offset from "./Offset.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Loans</h1>
<p class="sub">Cards, loans and the mortgage: what you owe and how fast it can be paid off.</p>
<Debts {invoke} />
<Offset {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
