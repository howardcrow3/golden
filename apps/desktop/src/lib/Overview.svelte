<script lang="ts">
  import { GRAINS, GRAIN_LABEL, type Grain } from "./grain";
  import ThisPeriod from "./ThisPeriod.svelte";
  import GettingStarted from "./GettingStarted.svelte";
  import PlanSentence from "./PlanSentence.svelte";
  import PlanCheck from "./PlanCheck.svelte";
  import CashFlow from "./CashFlow.svelte";
  import Budgets from "./Budgets.svelte";
  import Forecast from "./Forecast.svelte";
  import BalanceSheet from "./BalanceSheet.svelte";
  import RecurringList from "./RecurringList.svelte";
  import WatchLists from "./WatchLists.svelte";
  import NextWeeks from "./NextWeeks.svelte";
  import BillsCalendar from "./BillsCalendar.svelte";
  import SafeToSpend from "./SafeToSpend.svelte";
  import Debts from "./Debts.svelte";
  import Offset from "./Offset.svelte";
  import Equity from "./Equity.svelte";
  import Insights from "./Insights.svelte";
  import Goals from "./Goals.svelte";
  import MonthClose from "./MonthClose.svelte";
  import SideSwitch from "./SideSwitch.svelte";
  import BusinessTax from "./BusinessTax.svelte";
  import { businessEnabled, type Invoke, type SideFilter } from "./api";
  import { loadSideView, saveSideView } from "./sideView";
  import { FOCI, loadFocus, saveFocus } from "./focus";

  let { onnavigate, invoke }: { onnavigate?: (page: string) => void; invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  // Personal / Business / All, only once "I have a business" is on.
  let business = $state(false);
  let side = $state<SideFilter>(loadSideView());
  let shownSide = $derived<SideFilter>(business ? side : "all");
  let focus = $state(FOCI.find((x) => x.key === loadFocus()) ?? null);
  $effect(() => {
    businessEnabled(invoke)
      .then((on) => (business = on))
      .catch(() => (business = false));
  });
</script>

<h1>Overview</h1>
<p class="sub">Import a statement to see your own numbers here.</p>
{#if focus && onnavigate}
  <section class="tb-section focus" data-testid="focus-card" aria-label="Your question">
    <p><strong>You wanted to know: {focus.label}</strong></p>
    <button type="button" onclick={() => onnavigate(focus!.page)}>Open {focus.page}</button>
    <button type="button" onclick={() => onnavigate("Ask")}>Ask Golden</button>
    <button type="button" class="link" onclick={() => { saveFocus(""); focus = null; }}>Hide</button>
  </section>
{/if}
<PlanSentence {invoke} {onnavigate} />
<PlanCheck {invoke} {onnavigate} />

<div class="tb-seg grain" role="group" aria-label="Time grain">
  {#each GRAINS as g}
    <button aria-pressed={grain === g} onclick={() => (grain = g)}>{GRAIN_LABEL[g]}</button>
  {/each}
</div>
{#if business}<div class="grain"><SideSwitch bind:value={side} onchange={saveSideView} /></div>{/if}

{#if onnavigate}
  <nav class="quick" aria-label="Quick actions">
    <button type="button" onclick={() => onnavigate("Ask")}>Ask about your money</button>
    <button type="button" onclick={() => onnavigate("What if")}>Try a what if</button>
    <button type="button" onclick={() => onnavigate("Import")}>Import a statement</button>
  </nav>
{/if}

<GettingStarted {onnavigate} />
<ThisPeriod {grain} side={shownSide} />

<Insights />
<MonthClose />
<BalanceSheet />
<SafeToSpend personal={business} />
<NextWeeks />
<BillsCalendar />
<RecurringList />
<WatchLists />
<Goals />
<Debts />
<Offset />
<Equity />
<Forecast />

<Budgets {grain} side={shownSide} />

{#if business && shownSide !== "personal"}<BusinessTax {invoke} />{/if}

<CashFlow {grain} side={shownSide} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .quick { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 20px; }
  .grain { margin-bottom: 20px; }
</style>
