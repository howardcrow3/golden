<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import Logo from "./Logo.svelte";
  import { localToday } from "./localDate";
  import { getCancelMarks, getRecurring, setCancelMark, type Invoke, type Recurring } from "./api";
  import { formatCents } from "./money";
  import TbStatTiles from "../turtlebox/TbStatTiles.svelte";
  import { recurringGroups, recurringTiles, type RecurringCard } from "./recurringView";
  import TbCardList from "../turtlebox/TbCardList.svelte";

  let { invoke, today = localToday() }: { invoke?: Invoke; today?: Date } = $props();
  let rows = $state<Recurring[]>([]);

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    track(...MONEY);
    const from = new Date(today);
    from.setFullYear(from.getFullYear() - 1);
    getRecurring(iso(from), iso(today), invoke)
      .then((r) => (rows = Array.isArray(r) ? r : []))
      .catch(() => (rows = []));
  });

  let marks = $state<string[]>([]);
  let error = $state("");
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
  let cancelling = $derived(rows.filter((r) => r.typicalCents < 0 && marks.includes(r.payee)));
  let savings = $derived(cancelling.reduce((s, r) => s + -r.yearlyCents, 0));

  let out = $derived(rows.filter((r) => r.typicalCents < 0));
  let yearlyOut = $derived(out.reduce((s, r) => s + -r.yearlyCents, 0));
  let tiles = $derived(recurringTiles(rows, marks, iso(today)));
  let groups = $derived(recurringGroups(rows, marks));
</script>

{#snippet lead(item: RecurringCard)}
  <Logo name={item.title} size={30} />
{/snippet}
{#snippet actions(item: RecurringCard)}
  {#if item.row.typicalCents < 0}
    <label class="cancel" title="Mark it to cancel and see what that saves">
      <input type="checkbox" checked={marks.includes(item.title)} aria-label={`Mark ${item.title} to cancel`} onchange={(e) => mark(item.title, e.currentTarget.checked)} />
      Cancel
    </label>
  {/if}
{/snippet}

{#if rows.length}
  <TbStatTiles {tiles} label="Recurring at a glance" testid="recurring-tiles" />
  <section class="r-wrap" data-testid="recurring">
    <p class="muted" data-testid="recurring-total">
      Regular payments add up to <b class="num">{formatCents(yearlyOut, { whole: true })}</b> a year, from the last 12 months of statements.
      {#if cancelling.length}
        <span data-testid="recurring-savings">Cancelling {cancelling.length === 1 ? "the one you marked" : `the ${cancelling.length} you marked`} would save <b class="num">{formatCents(savings, { whole: true })}</b> a year.</span>
      {/if}
    </p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <TbCardList {groups} label="What repeats" noun={{ one: "item", many: "items" }} {lead} {actions} storageKey="golden.recurring.groups" />
  </section>
{/if}

<style>
  .r-wrap { margin: 0 0 18px; display: grid; gap: 10px; }
  .muted { color: var(--muted); margin: 0; font-size: 13px; }
  .muted b { color: var(--ink); }
  .cancel { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); cursor: pointer; position: relative; z-index: 1; }
  .err { color: var(--bad); margin: 0; }
  .num { font-variant-numeric: tabular-nums; }
</style>
