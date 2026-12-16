<script lang="ts">
  import RecurringList from "./RecurringList.svelte";
  import BillsCalendar from "./BillsCalendar.svelte";
  import WatchLists from "./WatchLists.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Recurring</h1>
<p class="sub">Bills, subscriptions and paychecks that repeat, and when the next ones are due.</p>
<BillsCalendar {invoke} />
<RecurringList {invoke} />
<WatchLists {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
