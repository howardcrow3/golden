<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { getNetWorthSeries, type Invoke, type NetWorthSeries } from "./api";
  import { RANGES } from "./dashboard";
  import { formatCents } from "./money";
  import MiniLine from "./MiniLine.svelte";
  import { rangeChange, rangeRequest } from "./netWorthRange";
  import WidgetCard from "./WidgetCard.svelte";

  /** Net worth over a range the person picks; the range is kept with the dashboard. */
  let { invoke, onnavigate, range = "1y", onrange }: { invoke?: Invoke; onnavigate?: (page: string) => void; range?: string; onrange?: (r: string) => void } = $props();
  let series = $state<NetWorthSeries | null>(null);

  $effect(() => {
    track("accounts", "transactions");
    const { grain, periods } = rangeRequest(range);
    getNetWorthSeries(grain, periods, null, "all", invoke)
      .then((s) => (series = s && Array.isArray(s.periods) ? s : null))
      .catch(() => (series = null));
  });

  let c = $derived(rangeChange(series));
  let rangeLabel = $derived(RANGES.find((r) => r.value === range)?.label.toLowerCase() ?? "");
  let values = $derived(series?.periods.map((p) => p.netWorthCents) ?? []);
  const short = (end: string) => new Date(end + "T12:00:00Z").toLocaleDateString(undefined, { month: "short", day: series?.grain === "week" ? "numeric" : undefined, year: series?.grain === "week" ? undefined : "2-digit", timeZone: "UTC" });
  let heads = $derived(series?.periods.map((p) => short(p.end)) ?? []);
  let labels = $derived(values.length ? [0, Math.floor((values.length - 1) / 2), values.length - 1].filter((i, n, a) => a.indexOf(i) === n).map((i) => ({ i, text: heads[i] })) : []);
</script>

<WidgetCard
  title="Net worth"
  headline={c ? formatCents(c.now, { whole: true }) : ""}
  sub={c ? `${c.change >= 0 ? "Up" : "Down"} ${formatCents(Math.abs(c.change), { whole: true })}${c.pct !== null ? ` (${Math.abs(c.pct * 100).toFixed(1)}%)` : ""} over ${range === "all" ? "all time" : `the last ${rangeLabel}`}` : ""}
  tone={c ? (c.change >= 0 ? "up" : "down") : ""}
  page="Net worth"
  {onnavigate}
  choices={RANGES}
  choice={range}
  onchoice={onrange}
  testid="widget-net-worth"
>
  {#if values.length > 1}
    <MiniLine label="Net worth over time" count={values.length} {labels} {heads} lines={[{ name: "Net worth", values, color: "var(--s1)" }]} height={150} zero={false} />
  {:else if series}
    <p class="empty"><TbGoLink to="Add account">Add accounts and balances</TbGoLink> to follow your net worth here.</p>
  {/if}
</WidgetCard>

<style>
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
