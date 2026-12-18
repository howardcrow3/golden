<script lang="ts">
  // Setup, stage 2: the paychecks Golden found, and whose pay each one is. The names start the
  // household in stage 3.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getRecurring, onboarding, setOnboardingPayName, type Invoke, type Recurring } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { cadenceLabel, lastYear, niceName, payRows, perMonth } from "./setupData";

  let { invoke }: { invoke?: Invoke } = $props();
  let rows = $state<Recurring[]>([]);
  let names = $state<Record<string, string>>({});
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...lastYear(), invoke)
      .then((r) => (rows = payRows(Array.isArray(r) ? r : [])))
      .catch(() => (rows = []));
  });
  $effect(() => {
    onboarding(invoke)
      .then((o) => (names = { ...(o.payNames ?? {}) }))
      .catch(() => {});
  });
  async function name(payee: string, value: string) {
    error = "";
    try {
      names = { ...(await setOnboardingPayName(payee, value || null, invoke)).payNames };
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  let monthly = $derived(rows.reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  let known = $derived([...new Set(Object.values(names))]);
  let n = $derived(rows.length);
  const columns: Column<Recurring>[] = [
    { id: "payee", label: "Deposit", cell: payeeCell, nowrap: false },
    { id: "cadence", label: "Schedule", format: (c: string) => cadenceLabel(c), width: "170px" },
    { id: "whose", label: "Whose", cell: whoseCell, width: "170px", sortable: false },
    { id: "typicalCents", label: "Each time", align: "right", cell: eachCell, width: "120px" },
  ];
</script>

{#snippet payeeCell(r: Recurring)}<span class="name">{niceName(r.payee)}</span>{/snippet}
{#snippet eachCell(r: Recurring)}<b class="amt">{formatCents(r.typicalCents, { whole: true })}</b>{/snippet}
{#snippet whoseCell(r: Recurring)}
  <input class="who" list="setup-pay-names" value={names[r.payee] ?? ""} placeholder="Choose" aria-label={`Whose pay is ${r.payee}`} data-plain onchange={(e) => name(r.payee, e.currentTarget.value)} />
{/snippet}

<SetupStat value={formatCents(monthly, { whole: true })} unit="net a month" sub={`Monthly net income: what lands in your accounts after tax, from ${n} ${n === 1 ? "paycheck" : "paychecks"}.`} badge={String(n)} badgeLabel={n === 1 ? "paycheck" : "paychecks"} />
<datalist id="setup-pay-names">{#each known as k (k)}<option value={k}></option>{/each}</datalist>
<TbList {rows} {columns} key={(r) => r.payee} label="Pay Golden found" noun={{ one: "paycheck", many: "paychecks" }} search={false} density="comfortable" emptyTitle="No paychecks found yet" emptyBody="Pay shows here once a few months of statements are in. If you don't get paid on a schedule, choose I have no regular pay." />
<p class="line">Whose pay comes from the deposit's name when Golden can tell. Golden saves the names for stage 3.</p>
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .name { color: var(--ink); font-weight: 500; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .who { width: 100%; height: 28px; }
  .line { margin: 0; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .err { color: var(--danger); }
</style>
