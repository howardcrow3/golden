<script lang="ts">
  import CategoryPick from "../CategoryPick.svelte";
  // Setup, stage 2: bills and spending on one screen, to check the picture is right. First what
  // comes back on a schedule, then everything else by merchant. Categories change right in the
  // lists. Mortgage payments go to the home step instead.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { categoryChoices, getLineSources, getRecurring, getRecurringLines, listAllTransactions, setLinesCategory, type Invoke, type Recurring, type TxnRow } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import LineDetail from "./LineDetail.svelte";
  import { billRows, guessCategory, isMortgage, lastYear, merchantGroups, merchantName, perMonth, recurringWindow, whenLabel, type MerchantGroup } from "./setupData";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let rec = $state<Recurring[]>([]);
  let lines = $state<TxnRow[]>([]);
  let choices = $state<string[]>([]);
  let error = $state("");
  let saved = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...recurringWindow(), invoke)
      .then((r) => (rec = Array.isArray(r) ? r : []))
      .catch(() => (rec = []));
    listAllTransactions(...lastYear(), invoke)
      .then((r) => (lines = Array.isArray(r) ? r : []))
      .catch(() => (lines = []));
  });
  $effect(() => {
    track("categories");
    categoryChoices(invoke)
      .then((c) => (choices = Array.isArray(c) ? c : []))
      .catch(() => (choices = []));
  });

  let allBills = $derived(billRows(rec));
  let mortgages = $derived(allBills.filter(isMortgage));
  let bills = $derived(allBills.filter((r) => !isMortgage(r)));
  let billNames = $derived(new Set(allBills.map((r) => merchantName(r.payee))));
  let spending = $derived(lines.filter((l) => l.amountCents < 0 && l.category !== "Transfer" && !l.hidden));
  // Everything else: spending that isn't one of the bills above or a mortgage payment.
  let everyday = $derived(merchantGroups(spending.filter((l) => !isMortgage(l) && !billNames.has(merchantName(l.payee)))));
  let sorted = $derived(spending.filter((l) => l.category).length);
  let unsorted = $derived(spending.length - sorted);
  let share = $derived(spending.length ? Math.round((sorted / spending.length) * 100) : 0);
  let billsMonthly = $derived(bills.reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  let mortgageMonthly = $derived(mortgages.reduce((a, r) => a + perMonth(r.yearlyCents), 0));
  let everydayMonthly = $derived(everyday.reduce((a, g) => a + g.monthlyCents, 0));
  const n = (x: number) => x.toLocaleString("en-US");

  async function recategorize(ids: Promise<number[]> | number[], category: string, name: string) {
    error = "";
    saved = "";
    if (!category) return;
    try {
      const changed = await setLinesCategory(await ids, category, invoke);
      saved = `${name}: ${changed} ${changed === 1 ? "line" : "lines"} filed under ${category}. Golden files its new lines there too.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  // Golden's guesses show as chosen ("Suggested"); this files them all at once.
  let suggestions = $derived([
    ...bills.filter((r) => !r.category && guessCategory(r.payee)).map((r) => ({ name: merchantName(r.payee), category: guessCategory(r.payee), ids: () => billIds(r) })),
    ...everyday.filter((g) => !g.category && guessCategory(g.merchant)).map((g) => ({ name: g.merchant, category: guessCategory(g.merchant), ids: () => Promise.resolve(g.ids) })),
  ]);
  async function keepSuggestions() {
    error = "";
    saved = "";
    const todo = suggestions;
    try {
      let lines = 0;
      for (const s of todo) lines += await setLinesCategory(await s.ids(), s.category, invoke);
      saved = `Kept ${todo.length} ${todo.length === 1 ? "suggestion" : "suggestions"}: ${lines} ${lines === 1 ? "line" : "lines"} filed. Golden files their new lines there too.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const billIds = (r: Recurring) => getRecurringLines(r.payee, false, ...recurringWindow(), invoke).then((ls) => ls.map((l) => l.id));

  const billColumns: Column<Recurring>[] = [
    { id: "payee", label: "Payment", value: (r) => merchantName(r.payee), cell: payeeCell, nowrap: false },
    { id: "when", label: "When", value: (r) => whenLabel(r), width: "130px" },
    { id: "category", label: "Category", value: (r) => r.category ?? "", cell: billCat, width: "200px", sortable: false },
    { id: "yearlyCents", label: "Monthly", align: "right", cell: billMonth, width: "100px" },
  ];
  const groupColumns: Column<MerchantGroup>[] = [
    { id: "merchant", label: "Merchant", cell: merchCell, nowrap: false },
    { id: "count", label: "Transactions", align: "right", kind: "number", width: "120px" },
    { id: "category", label: "Category", cell: groupCat, width: "200px", sortable: false },
    { id: "monthlyCents", label: "Monthly", align: "right", cell: groupMonth, width: "100px" },
  ];
  let openBill = $state<string | null>(null);
  let openGroup = $state<string | null>(null);
</script>

{#snippet catSelect(value: string, guess: string, label: string, onpick: (c: string) => void)}
  <CategoryPick variant="cell" value={value || guess} suggested={!value && !!guess} names={choices} {invoke} amountCents={-1} placeholder="Not sorted yet" {label} testid="setup-category" onpick={(c) => c && onpick(c)} />
{/snippet}

{#snippet payeeCell(r: Recurring)}<span class="name">{merchantName(r.payee)}</span>{/snippet}
{#snippet billMonth(r: Recurring)}<b class="amt">{formatCents(perMonth(r.yearlyCents), { whole: true })}</b>{/snippet}
{#snippet billCat(r: Recurring)}{@render catSelect(r.category ?? "", guessCategory(r.payee), `Category for ${merchantName(r.payee)}`, (c) => recategorize(billIds(r), c, merchantName(r.payee)))}{/snippet}
{#snippet billDrill(r: Recurring)}
  <LineDetail {invoke} label={`Lines behind ${merchantName(r.payee)}`} load={() => getRecurringLines(r.payee, false, ...recurringWindow(), invoke)} />
{/snippet}

{#snippet merchCell(g: MerchantGroup)}<span class="name">{g.merchant}</span>{#if g.unsorted && g.category}<span class="sub">{g.unsorted} not sorted</span>{/if}{/snippet}
{#snippet groupMonth(g: MerchantGroup)}<b class="amt">{formatCents(g.monthlyCents, { whole: true })}</b>{/snippet}
{#snippet groupCat(g: MerchantGroup)}{@render catSelect(g.category, guessCategory(g.merchant), `Category for ${g.merchant}`, (c) => recategorize(g.ids, c, g.merchant))}{/snippet}
{#snippet groupDrill(g: MerchantGroup)}
  <LineDetail {invoke} label={`Lines behind ${g.merchant}`} load={() => getLineSources(g.ids, invoke)} />
{/snippet}

<SetupStat value={formatCents(billsMonthly + everydayMonthly, { whole: true })} unit="out a month" sub={`${n(bills.length)} ${bills.length === 1 ? "bill" : "bills"} and ${n(everyday.length)} other ${everyday.length === 1 ? "merchant" : "merchants"}, from ${n(spending.length)} transactions in the last year. ${n(sorted)} of them have a category.`} badge={`${share}%`} badgeLabel="sorted" />

<h3 class="head">Comes back on a schedule <span>{formatCents(billsMonthly, { whole: true })} a month</span></h3>
<TbList rows={bills} columns={billColumns} key={(r) => r.payee} bind:expanded={openBill} onopen={(r) => (openBill = openBill === r.payee ? null : r.payee)} expand={billDrill} label="Bills and subscriptions Golden found" noun={{ one: "bill", many: "bills" }} search={false} density="comfortable" emptyTitle="No bills found yet" emptyBody="Bills and subscriptions show here once a few months of statements are in." />
{#if mortgages.length}
  <p class="note">Mortgage {mortgages.length === 1 ? "payment" : "payments"} ({mortgages.map((r) => `${merchantName(r.payee)} ${formatCents(perMonth(r.yearlyCents), { whole: true })}`).join(", ")}, {formatCents(mortgageMonthly, { whole: true })} a month) {mortgages.length === 1 ? "goes" : "go"} to the home step in stage 3.</p>
{/if}

<h3 class="head">Everything else, by merchant <span>{formatCents(everydayMonthly, { whole: true })} a month</span></h3>
<TbList rows={everyday} columns={groupColumns} key={(g) => g.merchant} bind:expanded={openGroup} onopen={(g) => (openGroup = openGroup === g.merchant ? null : g.merchant)} expand={groupDrill} label="Spending by merchant" noun={{ one: "merchant", many: "merchants" }} search="Find a merchant" density="comfortable" maxHeight="520px" emptyTitle="No spending yet" emptyBody="Merchants show here once statements are in." />

{#if suggestions.length}
  <p class="keep">
    <span>Golden suggested a category for {n(suggestions.length)} {suggestions.length === 1 ? "merchant" : "merchants"}, marked Suggested. Change any that are wrong, or choose one to confirm it.</span>
    <button type="button" data-testid="keep-suggestions" onclick={keepSuggestions}>Keep all suggestions</button>
  </p>
{/if}
{#if saved}<p class="ok" role="status">{saved}</p>{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}
<div class="line">
  <span>
    {#if unsorted > 0}{n(unsorted)} {unsorted === 1 ? "transaction has" : "transactions have"} no category yet. Pick one in the lists above and Golden files that merchant's other lines too.{:else}Every transaction has a category.{/if}
    Click a row to see each line and the statement it came from. A bill shows once Golden has seen it three times, or twice for one that comes once or twice a year.
  </span>
  {#if onnavigate}<button type="button" class="link" onclick={() => onnavigate?.("Recurring")}>Add a bill by hand</button>{/if}
</div>

<style>
  .head { margin: 6px 0 0; display: flex; justify-content: space-between; align-items: baseline; font-size: 15px; color: var(--ink); }
  .head span { font-size: 13px; font-weight: 500; color: var(--muted); font-variant-numeric: tabular-nums; }
  .name { color: var(--ink); font-weight: 500; }
  .sub { display: block; font-size: 12px; color: var(--muted); }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .note { margin: 0; font-size: 13px; color: var(--muted); }
  .keep { margin: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; font-size: 13px; color: var(--muted); }
  .ok { margin: 0; font-size: 13px; color: var(--ok, var(--ink)); }
  .err { margin: 0; color: var(--danger); }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .link { flex-basis: 100%; justify-content: flex-start; border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13px; text-decoration: underline; text-underline-offset: 2px; text-align: left; cursor: pointer; width: fit-content; }
</style>
