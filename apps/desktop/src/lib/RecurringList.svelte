<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import Logo from "./Logo.svelte";
  import { localToday } from "./localDate";
  import { getRecurring, getRecurringLines, setLinesCategory, type Invoke, type Recurring } from "./api";
  import CategoryPick from "./CategoryPick.svelte";
  import { guessCategory, merchantName } from "./setup/setupData";
  import { formatCents } from "./money";
  import TbStatTiles from "../turtlebox/TbStatTiles.svelte";
  import { isBill, recurringGroups, recurringTiles, type RecurringCard } from "./recurringView";
  import TbCardList from "../turtlebox/TbCardList.svelte";

  let { invoke, today = localToday() }: { invoke?: Invoke; today?: Date } = $props();
  let rows = $state<Recurring[]>([]);

  const iso = (d: Date) => d.toISOString().slice(0, 10);
  const yearAgo = () => {
    const from = new Date(today);
    from.setFullYear(from.getFullYear() - 1);
    return from;
  };

  $effect(() => {
    track(...MONEY);
    getRecurring(iso(yearAgo()), iso(today), invoke)
      .then((r) => (rows = Array.isArray(r) ? r : []))
      .catch(() => (rows = []));
  });

  let error = $state("");
  let saved = $state("");
  /** File every line behind this item under `category`; Golden files its new lines there too. */
  async function file(r: Recurring, category: string) {
    error = "";
    saved = "";
    if (!category) return;
    try {
      const lines = await getRecurringLines(r.payee, r.typicalCents > 0, iso(yearAgo()), iso(today), invoke);
      const n = await setLinesCategory(lines.map((l) => l.id), category, invoke);
      saved = `${merchantName(r.payee)}: ${n} ${n === 1 ? "line" : "lines"} filed under ${category}.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let yearlyOut = $derived(rows.filter(isBill).reduce((s, r) => s + -r.yearlyCents, 0));
  let tiles = $derived(recurringTiles(rows, iso(today)));
  let groups = $derived(recurringGroups(rows));
</script>

{#snippet lead(item: RecurringCard)}
  <Logo name={item.title} size={30} />
{/snippet}
{#snippet actions(item: RecurringCard)}
  {@const guess = item.row.category ? "" : guessCategory(item.row.payee)}
  <span class="cat" data-no-open>
    <CategoryPick
      variant="cell"
      value={item.row.category || guess}
      suggested={!!guess}
      amountCents={item.row.typicalCents}
      {invoke}
      placeholder="Choose a category"
      label={`Category for ${item.title}`}
      testid="recurring-category"
      onpick={(c) => file(item.row, c)}
    />
  </span>
{/snippet}

{#if rows.length}
  <TbStatTiles {tiles} label="Recurring at a glance" testid="recurring-tiles" />
  <section class="r-wrap" data-testid="recurring">
    <p class="muted" data-testid="recurring-total">
      Bills and subscriptions add up to <b class="num">{formatCents(yearlyOut, { whole: true })}</b> a year, from the last 12 months of statements.
    </p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if saved}<p class="muted" role="status">{saved} Golden files its new lines there too.</p>{/if}
    <TbCardList {groups} label="What repeats" noun={{ one: "item", many: "items" }} {lead} {actions} storageKey="golden.recurring.groups" />
  </section>
{/if}

<style>
  .r-wrap { margin: 0 0 18px; display: grid; gap: 10px; }
  .muted { color: var(--muted); margin: 0; font-size: 13px; }
  .muted b { color: var(--ink); }
  .cat { display: inline-block; width: 170px; position: relative; z-index: 1; }
  .err { color: var(--bad); margin: 0; }
  .num { font-variant-numeric: tabular-nums; }
</style>
