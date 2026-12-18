<script lang="ts">
  import ScreenBody from "./ScreenBody.svelte";
  import RecurringList from "./RecurringList.svelte";
  import BillsCalendar from "./BillsCalendar.svelte";
  import WatchLists from "./WatchLists.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<header class="scr-head">
  <h1>Recurring</h1>
  <p class="sub">Bills, subscriptions and paychecks that repeat, and when the next ones are due.</p>
</header>
<ScreenBody hint="No repeating bills or paychecks found yet. Golden spots them once a payee shows up three times on a steady rhythm, so import a few months of statements." actions={[{ label: "Import a statement", to: "Documents" }, { label: "Connect a bank", to: "Banks" }]}>
<RecurringList {invoke} />
<BillsCalendar {invoke} />
<WatchLists {invoke} />
</ScreenBody>

<style>
  .scr-head { margin-bottom: 18px; }
  .scr-head h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; }
</style>
