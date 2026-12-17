<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import WeeklyRecap from "./WeeklyRecap.svelte";
  import ThisPeriod from "./ThisPeriod.svelte";
  import GettingStarted from "./GettingStarted.svelte";
  import PlanSentence from "./PlanSentence.svelte";
  import PlanCheck from "./PlanCheck.svelte";
  import BalanceSheet from "./BalanceSheet.svelte";
  import NextWeeks from "./NextWeeks.svelte";
  import SafeToSpend from "./SafeToSpend.svelte";
  import Insights from "./Insights.svelte";
  import MonthClose from "./MonthClose.svelte";
  import SideSwitch from "./SideSwitch.svelte";
  import SpendingWidget from "./SpendingWidget.svelte";
  import BudgetWidget from "./BudgetWidget.svelte";
  import NetWorthWidget from "./NetWorthWidget.svelte";
  import InvestmentsWidget from "./InvestmentsWidget.svelte";
  import GoalsWidget from "./GoalsWidget.svelte";
  import RecurringWidget from "./RecurringWidget.svelte";
  import Allocate from "./Allocate.svelte";
  import CustomizeDashboard from "./CustomizeDashboard.svelte";
  import StatTiles from "./StatTiles.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { businessEnabled, type Invoke, type SideFilter } from "./api";
  import { loadSideView, saveSideView } from "./sideView";
  import { FOCI, loadFocus, saveFocus } from "./focus";
  import { columnOf, normalize, setSetting, setting, type Column, type DashboardLayout } from "./dashboard";
  import { loadDashboard, saveDashboard } from "./dashboardStore";
  import type { Grain } from "./grain";

  let { onnavigate, invoke }: { onnavigate?: (page: string) => void; invoke?: Invoke } = $props();
  // Personal / Business / All, only once "I have a business" is on.
  let business = $state(false);
  let side = $state<SideFilter>(loadSideView());
  let shownSide = $derived<SideFilter>(business ? side : "all");
  let layout = $state<DashboardLayout>(normalize(null));
  let ready = $state(false);
  let customizing = $state(false);
  let saveError = $state("");

  $effect(() => {
    loadDashboard(invoke).then((l) => {
      layout = l;
      ready = true;
    });
  });
  function update(l: DashboardLayout) {
    layout = l;
    saveError = "";
    saveDashboard(l, invoke).catch((e) => (saveError = `The layout wasn't saved: ${e}`));
  }
  let focus = $state(FOCI.find((x) => x.key === loadFocus()) ?? null);
  $effect(() => {
    track("settings");
    businessEnabled(invoke)
      .then((on) => (business = on))
      .catch(() => (business = false));
  });
  const hour = new Date().getHours();
  const greeting = hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });
  let both = $derived(columnOf(layout, 0).length > 0 && columnOf(layout, 1).length > 0);
</script>

<div class="ov2">
<div class="top">
  <div>
    <h1>Overview</h1>
    <p class="sub">{greeting}. {today}. Here is where your money stands.</p>
  </div>
  <div class="actions">
    {#if business}<SideSwitch bind:value={side} onchange={saveSideView} />{/if}
    <button type="button" class="customize" onclick={() => (customizing = true)} aria-haspopup="dialog" data-testid="customize-open">
      <TbIcon name="sliders-horizontal" size={15} />
      Customize
    </button>
  </div>
</div>

<StatTiles {invoke} {onnavigate} />

{#if focus && onnavigate}
  <section class="tb-section focus" data-testid="focus-card" aria-label="Your question">
    <p><strong>You wanted to know: {focus.label}</strong></p>
    <button type="button" onclick={() => onnavigate(focus!.page)}>Open {focus.page}</button>
    <button type="button" onclick={() => onnavigate("Ask")}>Ask Golden</button>
    <button type="button" class="link" onclick={() => { saveFocus(""); focus = null; }}>Hide</button>
  </section>
{/if}

{#if onnavigate}
  <nav class="quick" aria-label="Quick actions">
    <button type="button" onclick={() => onnavigate("Ask")}><TbIcon name="chat-centered-text" weight="duotone" size={15} />Ask about your money</button>
    <button type="button" onclick={() => onnavigate("What if")}><TbIcon name="magic-wand" weight="duotone" size={15} />Try a what if</button>
    <button type="button" onclick={() => onnavigate("Documents")}><TbIcon name="upload-simple" weight="duotone" size={15} />Import a statement</button>
  </nav>
{/if}
{#if saveError}<p class="tb-notice" role="alert">{saveError}</p>{/if}

{#snippet widget(k: string)}
  {#if k === "recap"}<div class="frame"><WeeklyRecap {invoke} {onnavigate} /></div>
  {:else if k === "spending"}<SpendingWidget {invoke} {onnavigate} compare={setting(layout, k, "compare")} />
  {:else if k === "investments"}<InvestmentsWidget {invoke} {onnavigate} />
  {:else if k === "net-worth"}<NetWorthWidget {invoke} {onnavigate} range={setting(layout, k, "range")} onrange={(r) => update(setSetting(layout, k, "range", r))} />
  {:else if k === "period"}
    <div class="frame legacy">
      <div class="tb-seg" role="group" aria-label="Time grain">
        {#each [["week", "Week"], ["month", "Month"], ["quarter", "Quarter"], ["year", "Year"]] as [g, name]}
          <button aria-pressed={setting(layout, k, "grain") === g} onclick={() => update(setSetting(layout, k, "grain", g))}>{name}</button>
        {/each}
      </div>
      <ThisPeriod grain={setting(layout, k, "grain") as Grain} side={shownSide} {invoke} />
    </div>
  {:else if k === "insights"}<div class="frame"><Insights {invoke} /></div>
  {:else if k === "close"}<div class="frame"><MonthClose {invoke} /></div>
  {:else if k === "balance"}<div class="frame"><BalanceSheet {invoke} /></div>
  {:else if k === "budget"}<BudgetWidget {invoke} {onnavigate} />
  {:else if k === "goals"}<GoalsWidget {invoke} {onnavigate} />
  {:else if k === "recurring"}<RecurringWidget {invoke} {onnavigate} />
  {:else if k === "getting-started"}<div class="frame"><GettingStarted {invoke} {onnavigate} /></div>
  {:else if k === "plan"}<div class="frame legacy"><PlanSentence {invoke} {onnavigate} /><PlanCheck {invoke} {onnavigate} /></div>
  {:else if k === "safe"}<div class="frame"><SafeToSpend personal={business} {invoke} /></div>
  {:else if k === "next"}<div class="frame"><NextWeeks {invoke} /></div>
  {:else if k === "suggestions"}<div class="frame"><Allocate {invoke} /></div>
  {/if}
{/snippet}

{#if ready}
  <div class="board" class:one={!both} data-testid="dashboard">
    {#each [0, 1] as c}
      {@const col = columnOf(layout, c as Column)}
      {#if col.length}
        <div class="column" data-column={c}>
          {#each col as w (w.key)}<div class="slot" data-widget={w.key}>{@render widget(w.key)}</div>{/each}
        </div>
      {/if}
    {/each}
  </div>
  {#if !layout.widgets.some((w) => !w.hidden)}
    <p class="none">Every widget is turned off. <button type="button" class="link" onclick={() => (customizing = true)}>Customize the dashboard</button> to bring some back.</p>
  {/if}
{/if}

{#if customizing}
  <CustomizeDashboard {layout} onchange={update} onclose={() => (customizing = false)} />
{/if}
</div>

<style>
  /* Design 2.0: the screen sits on the canvas, panels are raised with no outlines. */
  .ov2 { display: block; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .top h1 { letter-spacing: -0.02em; }
  .actions { display: flex; gap: 8px; align-items: center; }
  .customize, .quick button {
    all: unset; box-sizing: border-box; display: inline-flex; gap: 7px; align-items: center; height: 34px; padding: 0 14px; border-radius: 12px; cursor: pointer;
    font-size: 12.5px; font-weight: 500; color: var(--ink); background: var(--raised); box-shadow: var(--sheen), var(--elev-1); transition: box-shadow 0.15s ease, transform 0.15s ease;
  }
  .customize:hover, .quick button:hover { box-shadow: var(--sheen), var(--elev-2); transform: translateY(-1px); }
  .customize:focus-visible, .quick button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .quick button :global(.tb-icon) { color: var(--accent); }
  .sub { color: var(--muted); margin: 0 0 18px; }
  .quick { display: flex; gap: 10px; flex-wrap: wrap; margin-bottom: 18px; }
  .board { display: grid; grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); gap: 18px; align-items: start; }
  .board.one { grid-template-columns: minmax(0, 1fr); }
  .column { display: grid; gap: 18px; min-width: 0; align-content: start; }
  .slot { min-width: 0; }
  .slot:empty { display: none; }
  /* Older cards bring their own spacing; inside the grid the gap does that job. */
  .slot :global(> section), .slot :global(> .card), .slot :global(> .legacy > section) { margin-bottom: 0; }
  .legacy { display: grid; gap: 12px; }
  /* Older cards are plain sections; on the dashboard they sit in the same frame as the rest,
     and a card that has nothing to say (such as Getting started when done) takes no room. */
  .frame { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); padding: 18px 20px; min-width: 0; }
  .frame :global(h2) { font-size: 15px; font-weight: 600; letter-spacing: -0.01em; text-transform: none; color: var(--ink); }
  .frame:not(:has(section, div, p, table, ul)) { display: none; }
  .frame :global(section) { margin-bottom: 0; }
  .frame :global(.tb-section), .frame :global(.card) { border: 0; padding: 0; background: none; box-shadow: none; }
  .none { color: var(--muted); }
  .link { border: none; background: none; padding: 0; text-decoration: underline; cursor: pointer; color: inherit; font: inherit; }
  @media (max-width: 980px) { .board { grid-template-columns: minmax(0, 1fr); } }
</style>
