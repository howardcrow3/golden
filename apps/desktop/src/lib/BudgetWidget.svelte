<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  import { categoryParents } from "./api";
  import { loadParents, onceEach } from "./categoryTree";
  import { budgetStatus, categories, getGoals, getRecurring, type BudgetRow, type GoalRow, type Invoke } from "./api";
  import { expectedIncome } from "./budgetAssign";
  import { localToday } from "./localDate";
  import { formatCents } from "./money";
  import { monthEnd } from "./spendToday";
  import { upcoming } from "./upcoming";
  import WidgetCard from "./WidgetCard.svelte";

  /** This month's budget at a glance: income in, spending against the budget, goal saving. */
  let { invoke, onnavigate, today = localToday() }: { invoke?: Invoke; onnavigate?: (page: string) => void; today?: Date } = $props();
  type Row = { name: string; done: number; of: number; doneWord: string; leftWord: string };
  let rows = $state<Row[] | null>(null);
  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    track(...MONEY, "goals", "plans");
    (async () => {
      const day = iso(today);
      const out: Row[] = [];
      try {
        const inc = await categories(day, "month", true, invoke);
        const received = inc.reduce((n, c) => n + c.cents, 0);
        const from = new Date(today);
        from.setUTCFullYear(from.getUTCFullYear() - 1);
        const coming = upcoming(await getRecurring(iso(from), day, invoke).catch(() => []), day, 6);
        const expected = expectedIncome(received, coming, monthEnd(day));
        if (expected > 0) out.push({ name: "Income", done: received, of: expected, doneWord: "earned", leftWord: "to come" });
      } catch {
        /* no income line */
      }
      try {
        const b: BudgetRow[] = await budgetStatus(day, "month", invoke);
        const total = b.find((r) => r.category === "Total");
        const parents = await loadParents(() => categoryParents(invoke));
        const parts = onceEach(b.filter((r) => r.category !== "Total"), parents);
        const budget = total?.budgetCents ?? parts.reduce((n, r) => n + r.budgetCents, 0);
        const spent = total?.spentCents ?? parts.reduce((n, r) => n + r.spentCents, 0);
        if (budget > 0) out.push({ name: "Expenses", done: spent, of: budget, doneWord: "spent", leftWord: "left" });
      } catch {
        /* no expenses line */
      }
      try {
        const g: GoalRow[] = await getGoals(invoke);
        const need = g.filter((x) => x.status !== "done").reduce((n, x) => n + Math.max(0, x.monthlyNeededCents), 0);
        if (need > 0) out.push({ name: "Goals", done: 0, of: need, doneWord: "a month to stay on track", leftWord: "" });
      } catch {
        /* no goals line */
      }
      rows = out;
    })();
  });

  const monthName = $derived(today.toLocaleDateString(undefined, { month: "long", year: "numeric", timeZone: "UTC" }));
  const share = (r: Row) => (r.of > 0 ? Math.min(1, Math.max(0, r.done / r.of)) : 0);
</script>

<WidgetCard title="Budget" headline={monthName} page="Budget" {onnavigate} testid="widget-budget">
  {#if rows && rows.length}
    <div class="rows">
      {#each rows as r (r.name)}
        <div class="row" class:over={r.leftWord === "left" && r.done > r.of}>
          <div class="top"><span>{r.name}</span>{#if r.name !== "Goals"}<span class="muted">{formatCents(r.of, { whole: true })} {r.name === "Income" ? "expected" : "budget"}</span>{/if}</div>
          {#if r.name !== "Goals"}
            <div class="tb-progress" role="progressbar" aria-label={`${r.name} so far`} aria-valuenow={Math.round(share(r) * 100)} aria-valuemin="0" aria-valuemax="100" style={`--v:${share(r)}`}><i></i></div>
            <div class="bottom">
              <b>{formatCents(r.done, { whole: true })} {r.doneWord}</b>
              <span class="left">{r.done > r.of ? `${formatCents(r.done - r.of, { whole: true })} over` : `${formatCents(r.of - r.done, { whole: true })} ${r.leftWord}`}</span>
            </div>
          {:else}
            <div class="bottom"><b>{formatCents(r.of, { whole: true })} {r.doneWord}</b></div>
          {/if}
        </div>
      {/each}
    </div>
  {:else if rows}
    <p class="empty"><TbGoLink to="Budget">Set a monthly budget</TbGoLink> to see how the month is going.</p>
  {/if}
</WidgetCard>

<style>
  .rows { display: grid; gap: 14px; }
  .row { display: grid; gap: 6px; font-size: 13px; }
  .top, .bottom { display: flex; justify-content: space-between; gap: 8px; font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); }
  .bottom b { font-weight: 600; color: var(--ink); }
  .left { color: var(--ok); }
  .over .left { color: var(--danger); }
  .over .tb-progress > i { background: var(--danger); }
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
