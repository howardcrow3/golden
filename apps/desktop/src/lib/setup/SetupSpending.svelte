<script lang="ts">
  // Setup, stage 2: everyday spending sorted into categories, and how many lines still need one.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { listAllTransactions, type Invoke, type TxnRow } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { lastYear } from "./setupData";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let lines = $state<TxnRow[]>([]);

  $effect(() => {
    track(...MONEY);
    listAllTransactions(...lastYear(), invoke)
      .then((r) => (lines = Array.isArray(r) ? r : []))
      .catch(() => (lines = []));
  });
  type Cat = { category: string; count: number; cents: number };
  let spending = $derived(lines.filter((l) => l.amountCents < 0 && l.category !== "Transfer" && !l.hidden));
  let sorted = $derived(spending.filter((l) => l.category));
  let cats = $derived.by((): Cat[] => {
    const m = new Map<string, Cat>();
    for (const l of sorted) {
      const c = m.get(l.category!) ?? { category: l.category!, count: 0, cents: 0 };
      c.count += 1;
      c.cents += -l.amountCents;
      m.set(l.category!, c);
    }
    return [...m.values()].sort((a, b) => b.cents - a.cents);
  });
  let share = $derived(spending.length ? Math.round((sorted.length / spending.length) * 100) : 0);
  let left = $derived(spending.length - sorted.length);
  const columns: Column<Cat>[] = [
    { id: "category", label: "Category" },
    { id: "count", label: "Lines", align: "right", kind: "number", width: "90px" },
    { id: "cents", label: "Last 12 months", align: "right", kind: "number", format: (c: number) => formatCents(c, { whole: true }), width: "150px" },
  ];
</script>

<SetupStat value={sorted.length.toLocaleString("en-US")} label="Sorted for you" sub={left ? `${left.toLocaleString("en-US")} still need a category.` : "Every line has a category."} badge={`${share}%`} />
<TbList rows={cats} {columns} key={(c) => c.category} label="Spending by category" noun={{ one: "category", many: "categories" }} search={false} density="comfortable" maxHeight="360px" emptyTitle="No spending yet" emptyBody="Categories show here once statements are in." />
{#if left > 0}
  <p class="more">
    <button type="button" onclick={() => onnavigate?.("Transactions")}>Sort the other {left.toLocaleString("en-US")}</button>
    <span class="hint">Golden learns from each one you file, so the next statement sorts itself.</span>
  </p>
{/if}

<style>
  .more { display: flex; align-items: center; gap: 12px; margin: 12px 0 0; }
  .hint { font-size: 12.5px; color: var(--muted); }
</style>
