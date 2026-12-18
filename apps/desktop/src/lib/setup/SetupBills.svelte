<script lang="ts">
  // Setup, stage 2: bills and subscriptions, each with a mark for the ones to cancel.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getCancelMarks, getRecurring, setCancelMark, type Invoke, type Recurring } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { billRows, cadenceLabel, lastYear, perMonth } from "./setupData";

  let { invoke }: { invoke?: Invoke } = $props();
  let rows = $state<Recurring[]>([]);
  let marks = $state<string[]>([]);
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...lastYear(), invoke)
      .then((r) => (rows = billRows(Array.isArray(r) ? r : [])))
      .catch(() => (rows = []));
  });
  $effect(() => {
    track("transactions");
    getCancelMarks(invoke)
      .then((m) => (marks = Array.isArray(m) ? m : []))
      .catch(() => (marks = []));
  });
  async function mark(payee: string, on: boolean) {
    error = "";
    try {
      marks = await setCancelMark(payee, on, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  let monthly = $derived(rows.reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  let saving = $derived(rows.filter((r) => marks.includes(r.payee)).reduce((a, r) => a + Math.abs(r.yearlyCents), 0));
  let marked = $derived(rows.filter((r) => marks.includes(r.payee)).length);
  const columns: Column<Recurring>[] = [
    { id: "payee", label: "Bill or subscription", nowrap: false },
    { id: "cadence", label: "Schedule", format: (c: string) => cadenceLabel(c), width: "140px" },
    { id: "lastSeen", label: "Last paid", width: "110px" },
    { id: "category", label: "Category", value: (r) => r.category ?? "", width: "140px" },
    { id: "typicalCents", label: "Each time", align: "right", format: (c: number) => formatCents(Math.abs(c)), width: "110px" },
    { id: "cancel", label: "Cancel?", cell: cancelCell, width: "80px", align: "center", sortable: false },
  ];
</script>

{#snippet cancelCell(r: Recurring)}
  <input type="checkbox" checked={marks.includes(r.payee)} aria-label={`Mark ${r.payee} to cancel`} onchange={(e) => mark(r.payee, e.currentTarget.checked)} />
{/snippet}

<SetupStat value={formatCents(monthly, { whole: true })} unit="a month" sub={`${rows.length} recurring ${rows.length === 1 ? "payment" : "payments"}.`} badge={String(rows.length)} badgeLabel="found" />
<TbList {rows} {columns} key={(r) => r.payee} label="Bills and subscriptions Golden found" noun={{ one: "bill", many: "bills" }} search={false} density="comfortable" emptyTitle="No bills found yet" emptyBody="Bills and subscriptions show here once a few months of statements are in." />
{#if marked > 0}
  <p class="save" role="status">Cancelling the {marked} you marked saves {formatCents(saving, { whole: true })} a year. Golden reminds you before each one renews.</p>
{:else}
  <p class="hint">Tick Cancel? on any you don't use. Golden reminds you before each one renews.</p>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .save { margin: 10px 0 0; padding: 10px 14px; border-radius: 12px; background: var(--ok-soft); color: var(--ok); font-weight: 600; font-size: 13.5px; }
  .hint { margin: 10px 0 0; font-size: 12.5px; color: var(--muted); }
  .err { color: var(--danger); }
</style>
