<script lang="ts">
  // Setup, stage 2: money moved between your own accounts on a schedule (saving, investing, card
  // payments). They're kept out of spending so the totals stay honest.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getRecurring, type Invoke, type Recurring } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { cadenceLabel, lastYear, perMonth, transferRows } from "./setupData";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let rows = $state<Recurring[]>([]);

  $effect(() => {
    track(...MONEY);
    getRecurring(...lastYear(), invoke)
      .then((r) => (rows = transferRows(Array.isArray(r) ? r : [])))
      .catch(() => (rows = []));
  });
  let monthly = $derived(rows.reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  const columns: Column<Recurring>[] = [
    { id: "payee", label: "Transfer", nowrap: false },
    { id: "cadence", label: "Schedule", format: (c: string) => cadenceLabel(c), width: "150px" },
    { id: "lastSeen", label: "Last moved", width: "120px" },
    { id: "typicalCents", label: "Each time", align: "right", format: (c: number) => formatCents(Math.abs(c), { whole: true }), width: "120px" },
  ];
</script>

<SetupStat value={formatCents(monthly, { whole: true })} label="Moved between your accounts each month" sub="Saving, investing and card payments. None of it counts as spending." badge={`${rows.length} found`} />
<TbList {rows} {columns} key={(r) => r.payee} label="Transfers Golden found" noun={{ one: "transfer", many: "transfers" }} search={false} density="comfortable" emptyTitle="No regular transfers found" emptyBody="If you move money to savings or pay a card each month, file one of those lines under Transfer and Golden finds the rest." />
<p class="hint">Something here that's really spending, or a transfer Golden missed? <button type="button" class="link" onclick={() => onnavigate?.("Transactions")}>Change its category in Transactions</button>.</p>

<style>
  .hint { margin: 10px 0 0; font-size: 12.5px; color: var(--muted); }
  .link { border: 0; background: none; height: auto; padding: 0; color: var(--ink); font-size: inherit; text-decoration: underline; cursor: pointer; }
</style>
