<script lang="ts">
  import WeeklyRecap from "./WeeklyRecap.svelte";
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
  import { CARDS, loadLayout, move, saveLayout, toggle, type Layout } from "./overviewLayout";

  let { onnavigate, invoke }: { onnavigate?: (page: string) => void; invoke?: Invoke } = $props();
  let grain = $state<Grain>("month");
  // Personal / Business / All, only once "I have a business" is on.
  let business = $state(false);
  let side = $state<SideFilter>(loadSideView());
  let shownSide = $derived<SideFilter>(business ? side : "all");
  let layout = $state<Layout>(loadLayout());
  let customizing = $state(false);
  function update(l: Layout) {
    layout = l;
    saveLayout(l);
  }
  const labelOf = (k: string) => CARDS.find((c) => c.key === k)?.label ?? k;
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
    <button type="button" onclick={() => onnavigate("Documents")}>Import a statement</button>
  </nav>
{/if}

<GettingStarted {onnavigate} />
<ThisPeriod {grain} side={shownSide} />

{#snippet card(k: string)}
  {#if k === "recap"}<WeeklyRecap {onnavigate} />
  {:else if k === "insights"}<Insights />
  {:else if k === "close"}<MonthClose />
  {:else if k === "balance"}<BalanceSheet />
  {:else if k === "safe"}<SafeToSpend personal={business} />
  {:else if k === "next"}<NextWeeks />
  {:else if k === "bills"}<BillsCalendar />
  {:else if k === "recurring"}<RecurringList />
  {:else if k === "watch"}<WatchLists />
  {:else if k === "goals"}<Goals />
  {:else if k === "debts"}<Debts />
  {:else if k === "offset"}<Offset />
  {:else if k === "equity"}<Equity />
  {:else if k === "forecast"}<Forecast />
  {:else if k === "budgets"}<Budgets {grain} side={shownSide} />{#if business && shownSide !== "personal"}<BusinessTax {invoke} />{/if}
  {:else if k === "cashflow"}<CashFlow {grain} side={shownSide} />
  {/if}
{/snippet}

{#each layout.order.filter((k) => !layout.hidden.includes(k)) as k (k)}{@render card(k)}{/each}

<p><button type="button" class="link" onclick={() => (customizing = !customizing)} aria-expanded={customizing}>{customizing ? "Done" : "Choose and order cards"}</button></p>
{#if customizing}
  <ul class="layout" data-testid="overview-layout">
    {#each layout.order as k, i (k)}
      <li>
        <label><input type="checkbox" checked={!layout.hidden.includes(k)} onchange={() => update(toggle(layout, k))} aria-label={`Show ${labelOf(k)}`} /> {labelOf(k)}</label>
        <button type="button" disabled={i === 0} onclick={() => update(move(layout, k, -1))} aria-label={`Move ${labelOf(k)} up`}>↑</button>
        <button type="button" disabled={i === layout.order.length - 1} onclick={() => update(move(layout, k, 1))} aria-label={`Move ${labelOf(k)} down`}>↓</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .quick { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 20px; }
  .grain { margin-bottom: 20px; }
  .layout { list-style: none; padding: 0; columns: 2; font-size: 13px; }
  .layout li { display: flex; gap: 6px; align-items: center; break-inside: avoid; }
</style>
