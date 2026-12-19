<script lang="ts">
  // Setup, stage 2: money moved between your own accounts on a schedule. Saving shows up as
  // saving, and card payments are left out of spending because the card's purchases already count.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getRecurring, getRecurringLines, type Invoke, type Recurring } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import LineDetail from "./LineDetail.svelte";
  import { cadenceLabel, isCardPayment, recurringWindow, merchantName, payRows, perMonth, transferRows } from "./setupData";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let rows = $state<Recurring[]>([]);
  let payMonthly = $state(0);

  $effect(() => {
    track(...MONEY);
    getRecurring(...recurringWindow(), invoke)
      .then((r) => {
        const all = Array.isArray(r) ? r : [];
        rows = transferRows(all);
        payMonthly = payRows(all).reduce((a, x) => a + perMonth(x.yearlyCents), 0);
      })
      .catch(() => (rows = []));
  });
  let saved = $derived(rows.filter((r) => !isCardPayment(r)).reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  let pct = $derived(payMonthly > 0 ? Math.round((saved / payMonthly) * 100) : 0);
  const columns: Column<Recurring>[] = [
    { id: "payee", label: "Transfer", cell: payeeCell, nowrap: false },
    { id: "cadence", label: "Schedule", format: (c: string) => cadenceLabel(c), width: "150px" },
    { id: "what", label: "What it is", value: (r) => (isCardPayment(r) ? "Card payment" : "Saving"), width: "160px" },
    { id: "yearlyCents", label: "Monthly", align: "right", cell: monthCell, width: "110px" },
  ];
  let expanded = $state<string | null>(null);
  const toggle = (r: Recurring) => (expanded = expanded === r.payee ? null : r.payee);
</script>

{#snippet drill(r: Recurring)}
  <LineDetail {invoke} label={`Lines behind ${merchantName(r.payee)}`} load={() => getRecurringLines(r.payee, false, ...recurringWindow(), invoke)} />
{/snippet}

{#snippet payeeCell(r: Recurring)}<span class="name">{merchantName(r.payee)}</span>{/snippet}
{#snippet monthCell(r: Recurring)}<b class="amt">{formatCents(perMonth(r.yearlyCents), { whole: true })}</b>{/snippet}

<SetupStat value={formatCents(saved, { whole: true })} unit="saved a month" sub={payMonthly ? `That is ${pct}% of your net income going to savings and investments.` : "Moved to savings and investments each month."} badge={payMonthly ? `${pct}%` : String(rows.length)} badgeLabel={payMonthly ? "" : "found"} />
{#if rows.length}<p class="count">{rows.length} {rows.length === 1 ? "transfer" : "transfers"}</p>{/if}
<TbList {rows} {columns} key={(r) => r.payee} bind:expanded onopen={toggle} expand={drill} label="Transfers Golden found" noun={{ one: "transfer", many: "transfers" }} search={false} density="comfortable" emptyTitle="No regular transfers found" emptyBody="If you move money to savings or pay a card each month, file one of those lines under Transfer and Golden finds the rest." />
<div class="line">
  <span>Card payments are left out of spending, because the card's own purchases already count.</span>
  <button type="button" class="link" onclick={() => onnavigate?.("Transactions")}>Change one in Transactions</button>
</div>

<style>
  .name { color: var(--ink); font-weight: 500; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .count { margin: 0; text-align: right; font-size: 13px; color: var(--muted); }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .link { border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
</style>
