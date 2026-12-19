<script lang="ts">
  // Setup, stage 2: the paychecks Golden found, and whose pay each one is. The names start the
  // household in stage 3.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getRecurring, getRecurringLines, onboarding, setNotPay, setOnboardingPayName, type Invoke, type Recurring } from "../api";
  import LineDetail from "./LineDetail.svelte";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { cadenceLabel, recurringWindow, merchantName, notPayRows, payRows, perMonth } from "./setupData";

  let { invoke }: { invoke?: Invoke } = $props();
  let all = $state<Recurring[]>([]);
  let rows = $derived(payRows(all));
  let notPay = $derived(notPayRows(all));
  let expanded = $state<string | null>(null);
  let names = $state<Record<string, string>>({});
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...recurringWindow(), invoke)
      .then((r) => (all = Array.isArray(r) ? r : []))
      .catch(() => (all = []));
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
  async function markNotPay(payee: string, value: boolean) {
    error = "";
    try {
      await setNotPay(payee, value, invoke);
      if (value && expanded === payee) expanded = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const toggle = (r: Recurring) => (expanded = expanded === r.payee ? null : r.payee);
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

{#snippet payeeCell(r: Recurring)}<span class="name"><span class="chev" aria-hidden="true">{expanded === r.payee ? "▾" : "▸"}</span>{merchantName(r.payee)}</span>{#if r.account}<span class="acct">Into {r.account}</span>{/if}{/snippet}
{#snippet notPayBtn(r: Recurring)}<button type="button" class="quiet" aria-label={`${merchantName(r.payee)} is not pay`} onclick={() => markNotPay(r.payee, true)}>Not pay</button>{/snippet}
{#snippet drill(r: Recurring)}
  <LineDetail {invoke} label={`Lines behind ${merchantName(r.payee)}`} load={() => getRecurringLines(r.payee, true, ...recurringWindow(), invoke)} />
{/snippet}
{#snippet eachCell(r: Recurring)}<b class="amt">{formatCents(r.typicalCents, { whole: true })}</b>{/snippet}
{#snippet whoseCell(r: Recurring)}
  <input class="who" list="setup-pay-names" value={names[r.payee] ?? ""} placeholder="Choose" aria-label={`Whose pay is ${r.payee}`} data-plain onchange={(e) => name(r.payee, e.currentTarget.value)} />
{/snippet}

<SetupStat value={formatCents(monthly, { whole: true })} unit="net a month" sub={`Monthly net income: what lands in your accounts after tax, from ${n} ${n === 1 ? "paycheck" : "paychecks"}.`} badge={String(n)} badgeLabel={n === 1 ? "paycheck" : "paychecks"} />
<datalist id="setup-pay-names">{#each known as k (k)}<option value={k}></option>{/each}</datalist>
<TbList {rows} {columns} key={(r) => r.payee} bind:expanded onopen={toggle} expand={drill} actions={notPayBtn} label="Pay Golden found" noun={{ one: "paycheck", many: "paychecks" }} search={false} density="comfortable" emptyTitle="No paychecks found yet" emptyBody="Pay shows here once a few months of statements are in. If you don't get paid on a schedule, choose I have no regular pay." />
{#if notPay.length}
  <p class="later">Not counted as pay:
    {#each notPay as r, i (r.payee)}{#if i}, {/if}{merchantName(r.payee)} <button type="button" class="undo" aria-label={`Count ${merchantName(r.payee)} as pay again`} onclick={() => markNotPay(r.payee, false)}>Undo</button>{/each}
  </p>
{/if}
<p class="line">Click a deposit to see each line and the statement it came from. If one isn't pay, choose Not pay. Whose pay comes from the deposit's name when Golden can tell, and Golden saves the names for stage 3.</p>
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .name { color: var(--ink); font-weight: 500; }
  .chev { display: inline-block; width: 14px; color: var(--muted); font-size: 11px; }
  .acct { display: block; padding-left: 14px; font-size: 12px; color: var(--muted); }
  .quiet { font-size: 12.5px; }
  .later { margin: 0; font-size: 13px; color: var(--muted); }
  .undo { all: unset; cursor: pointer; color: var(--ink); text-decoration: underline; text-underline-offset: 2px; align-self: center; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .who { width: 100%; height: 28px; }
  .line { margin: 0; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .err { color: var(--danger); }
</style>
