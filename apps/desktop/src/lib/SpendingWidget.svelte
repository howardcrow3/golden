<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  import { spendingPace, type Invoke, type SpendingPace } from "./api";
  import { localToday } from "./localDate";
  import { formatCents } from "./money";
  import MiniLine from "./MiniLine.svelte";
  import WidgetCard from "./WidgetCard.svelte";

  /** Spending day by day through this month, with last month behind it. */
  let { invoke, onnavigate, compare = "last", today = localToday() }: { invoke?: Invoke; onnavigate?: (page: string) => void; compare?: string; today?: Date } = $props();
  let pace = $state<SpendingPace | null>(null);
  let failed = $state(false);

  $effect(() => {
    track(...MONEY);
    spendingPace(today.toISOString().slice(0, 10), invoke)
      .then((p) => (pace = p && Array.isArray(p.thisDays) ? p : null))
      .catch(() => (failed = true));
  });

  const month = (iso: string) => new Date(iso + "T12:00:00Z").toLocaleDateString(undefined, { month: "long", timeZone: "UTC" });
  let withLast = $derived(compare !== "none");
  let count = $derived(pace ? Math.max(withLast ? pace.lastDays.length : 0, new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth() + 1, 0)).getUTCDate()) : 0);
  let diff = $derived(pace ? pace.thisTotal - pace.lastSameDay : 0);
  let sub = $derived(
    !pace || !withLast || pace.lastTotal === 0
      ? ""
      : diff === 0
        ? "Same as this time last month"
        : `${formatCents(Math.abs(diff), { whole: true })} ${diff < 0 ? "less" : "more"} than this time last month`,
  );
  let labels = $derived(count ? [0, 7, 14, 21, count - 1].filter((i, n, a) => i < count && a.indexOf(i) === n).map((i) => ({ i, text: `Day ${i + 1}` })) : []);
  let heads = $derived(Array.from({ length: count }, (_, i) => `Day ${i + 1}`));
</script>

<WidgetCard
  title="Spending"
  headline={pace ? `${formatCents(pace.thisTotal, { whole: true })} this month` : ""}
  {sub}
  tone={diff < 0 ? "up" : diff > 0 ? "down" : ""}
  page="Cash flow"
  {onnavigate}
  testid="widget-spending"
>
  {#if pace && (pace.thisTotal > 0 || pace.lastTotal > 0)}
    <MiniLine
      label={`Spending in ${month(pace.thisMonth)}${withLast ? ` and ${month(pace.lastMonth)}` : ""}`}
      {count}
      {labels}
      {heads}
      lines={[
        ...(withLast ? [{ name: "Last month", values: pace.lastDays, color: "var(--control)", dashed: true }] : []),
        { name: "This month", values: pace.thisDays, color: "var(--s2)" },
      ]}
    />
  {:else if failed || pace}
    <p class="empty">No spending yet this month. <TbGoLink to="Documents">Import a statement</TbGoLink> to see the month build up.</p>
  {/if}
</WidgetCard>

<style>
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
