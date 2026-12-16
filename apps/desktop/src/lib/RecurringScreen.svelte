<script lang="ts">
  import ScreenBody from "./ScreenBody.svelte";
  import RecurringList from "./RecurringList.svelte";
  import BillsCalendar from "./BillsCalendar.svelte";
  import WatchLists from "./WatchLists.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Recurring</h1>
<p class="sub">Bills, subscriptions and paychecks that repeat, and when the next ones are due.</p>
<ScreenBody hint="No repeating bills or paychecks found yet. Golden spots them once a payee shows up three times on a steady rhythm, so import a few months of statements.">
<BillsCalendar {invoke} />
<RecurringList {invoke} />
<WatchLists {invoke} />
</ScreenBody>

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
