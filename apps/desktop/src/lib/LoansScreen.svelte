<script lang="ts">
  import ScreenBody from "./ScreenBody.svelte";
  import Debts from "./Debts.svelte";
  import Offset from "./Offset.svelte";
  import StudentLoans from "./StudentLoans.svelte";
  import AddButtons from "./AddButtons.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<div class="head"><h1>Loans</h1><AddButtons asset={false} /></div>
<p class="sub">Cards, loans and the mortgage: what you owe and how fast it can be paid off.</p>
<ScreenBody hint="No cards or loans with a balance yet. Import a card or loan statement and Golden shows what you owe and the fastest way to pay it off." actions={[{ label: "Add a debt", to: "Add debt" }, { label: "Import a statement", to: "Documents" }]}>
<Debts {invoke} />
</ScreenBody>
<StudentLoans {invoke} />
<Offset {invoke} />

<style>
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .head h1 { margin: 0 0 6px; }
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
