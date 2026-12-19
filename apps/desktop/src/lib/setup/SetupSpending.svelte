<script lang="ts">
  // Setup, stage 2: where most of the spending goes. The biggest category groups, with the
  // merchants in each, and how many lines Golden wasn't sure about.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { getLineSources, listAllTransactions, type Invoke, type TxnRow } from "../api";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import LineDetail from "./LineDetail.svelte";
  import { lastYear, spendGroups, type SpendGroup } from "./setupData";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let lines = $state<TxnRow[]>([]);

  $effect(() => {
    track(...MONEY);
    listAllTransactions(...lastYear(), invoke)
      .then((r) => (lines = Array.isArray(r) ? r : []))
      .catch(() => (lines = []));
  });
  const SHOW = 4;
  let spending = $derived(lines.filter((l) => l.amountCents < 0 && l.category !== "Transfer" && !l.hidden));
  let sorted = $derived(spending.filter((l) => l.category));
  let groups = $derived(spendGroups(sorted));
  let top = $derived(groups.slice(0, SHOW));
  let total = $derived(groups.reduce((a, g) => a + g.monthlyCents, 0));
  let topShare = $derived(total > 0 ? Math.round((top.reduce((a, g) => a + g.monthlyCents, 0) / total) * 100) : 0);
  let share = $derived(spending.length ? Math.round((sorted.length / spending.length) * 100) : 0);
  let left = $derived(spending.length - sorted.length);
  const n = (x: number) => x.toLocaleString("en-US");
  const columns: Column<SpendGroup>[] = [
    { id: "merchants", label: "Merchants", cell: merchCell, nowrap: false },
    { id: "count", label: "Transactions", align: "right", kind: "number", width: "120px" },
    { id: "category", label: "Category", width: "170px" },
    { id: "monthlyCents", label: "Monthly", align: "right", cell: monthCell, width: "110px" },
  ];
  let expanded = $state<string | null>(null);
  const toggle = (r: SpendGroup) => (expanded = expanded === r.category ? null : r.category);
</script>

{#snippet drill(r: SpendGroup)}
  <LineDetail {invoke} label={`Lines behind ${r.category}`} load={() => getLineSources(sorted.filter((l) => l.category === r.category).map((l) => l.id), invoke)} />
{/snippet}

{#snippet merchCell(g: SpendGroup)}<span class="name">{g.merchants}</span>{/snippet}
{#snippet monthCell(g: SpendGroup)}<b class="amt">{formatCents(g.monthlyCents, { whole: true })}</b>{/snippet}

<SetupStat value={n(sorted.length)} unit="sorted for you" sub={`Out of ${n(spending.length)} transactions.${top.length ? ` These ${top.length} groups are ${topShare}% of your spending.` : ""}`} badge={`${share}%`} />
{#if top.length}<p class="count">{top.length} biggest {top.length === 1 ? "group" : "groups"}</p>{/if}
<TbList rows={top} {columns} key={(g) => g.category} bind:expanded onopen={toggle} expand={drill} label="Biggest spending groups" noun={{ one: "group", many: "groups" }} search={false} density="comfortable" emptyTitle="No spending yet" emptyBody="Groups show here once statements are in." />
{#if left > 0}
  <div class="line">
    <span>{n(left)} {left === 1 ? "transaction" : "transactions"} Golden wasn't sure about.</span>
    <button type="button" class="link" onclick={() => onnavigate?.("Transactions")}>Sort them now</button>
  </div>
{/if}

<style>
  .name { color: var(--ink); font-weight: 500; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .count { margin: 0; text-align: right; font-size: 13px; color: var(--muted); }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .link { border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
</style>
