<script lang="ts">
  // Setup, stage 2: bills and subscriptions, each with a mark for the ones to cancel.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getCancelMarks, getRecurring, getRecurringLines, setCancelMark, type Invoke, type Recurring } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import LineDetail from "./LineDetail.svelte";
  import { billRows, lastYear, niceName, perMonth, whenLabel } from "./setupData";

  let { invoke, onnavigate, count = $bindable(0) }: { invoke?: Invoke; onnavigate?: (page: string) => void; count?: number } = $props();
  let rows = $state<Recurring[]>([]);
  let marks = $state<string[]>([]);
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...lastYear(), invoke)
      .then((r) => {
        rows = billRows(Array.isArray(r) ? r : []);
        count = rows.length;
      })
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
    { id: "payee", label: "Payment", cell: payeeCell, nowrap: false },
    { id: "when", label: "When", value: (r) => whenLabel(r), width: "130px" },
    { id: "category", label: "Category", value: (r) => r.category ?? "", width: "170px" },
    { id: "cancel", label: "Cancel?", cell: cancelCell, width: "100px", sortable: false },
    { id: "yearlyCents", label: "Monthly", align: "right", cell: monthCell, width: "100px" },
  ];
  let expanded = $state<string | null>(null);
  const toggle = (r: Recurring) => (expanded = expanded === r.payee ? null : r.payee);
</script>

{#snippet drill(r: Recurring)}
  <LineDetail {invoke} label={`Lines behind ${niceName(r.payee)}`} load={() => getRecurringLines(r.payee, false, ...lastYear(), invoke)} />
{/snippet}

{#snippet payeeCell(r: Recurring)}<span class="name">{niceName(r.payee)}</span>{/snippet}
{#snippet monthCell(r: Recurring)}<b class="amt">{formatCents(perMonth(r.yearlyCents), { whole: true })}</b>{/snippet}
{#snippet cancelCell(r: Recurring)}
  {@const on = marks.includes(r.payee)}
  <label class="cancel" class:on><input type="checkbox" checked={on} aria-label={`Mark ${r.payee} to cancel`} onchange={(e) => mark(r.payee, e.currentTarget.checked)} />Cancel</label>
{/snippet}

<SetupStat value={formatCents(monthly, { whole: true })} unit="a month" sub={`${rows.length} recurring ${rows.length === 1 ? "payment" : "payments"}.`} badge={String(rows.length)} badgeLabel="found" />
{#if marked > 0}<p class="count">{marked} marked to cancel</p>{/if}
<TbList {rows} {columns} key={(r) => r.payee} bind:expanded onopen={toggle} expand={drill} label="Bills and subscriptions Golden found" noun={{ one: "bill", many: "bills" }} search={false} density="comfortable" emptyTitle="No bills found yet" emptyBody="Bills and subscriptions show here once a few months of statements are in." />
<div class="line">
  {#if marked > 0}<b class="save" role="status">Cancelling the {marked} you marked saves {formatCents(saving, { whole: true })} a year.</b>{/if}
  <span>Golden never cancels anything for you. It only shows bills it has seen at least three times.</span>
  {#if onnavigate}<button type="button" class="link" onclick={() => onnavigate?.("Recurring")}>Add one by hand</button>{/if}
</div>
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .name { color: var(--ink); font-weight: 500; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .count { margin: 0; text-align: right; font-size: 13px; color: var(--muted); }
  .cancel { display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--muted); cursor: pointer; }
  .cancel input { margin: 0; accent-color: var(--danger); }
  .cancel.on { color: var(--danger); font-weight: 600; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .save { color: var(--danger); font-weight: 600; }
  .link { flex-basis: 100%; justify-content: flex-start; border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13px; text-decoration: underline; text-underline-offset: 2px; text-align: left; cursor: pointer; width: fit-content; }
  .err { color: var(--danger); }
</style>
