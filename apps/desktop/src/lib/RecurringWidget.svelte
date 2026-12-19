<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  import { getRecurring, type Invoke } from "./api";
  import { localToday } from "./localDate";
  import { formatCents } from "./money";
  import { upcoming, type Upcoming } from "./upcoming";
  import WidgetCard from "./WidgetCard.svelte";

  /** The next bills, subscriptions and pay that repeat in the statements. */
  let { invoke, onnavigate, today = localToday() }: { invoke?: Invoke; onnavigate?: (page: string) => void; today?: Date } = $props();
  let items = $state<Upcoming[] | null>(null);
  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    track(...MONEY);
    const day = iso(today);
    const from = new Date(today);
    from.setUTCFullYear(from.getUTCFullYear() - 1);
    getRecurring(iso(from), day, invoke)
      .then((r) => (items = upcoming(Array.isArray(r) ? r : [], day, 5).slice(0, 6)))
      .catch(() => (items = []));
  });

  let outTotal = $derived(items?.filter((i) => i.date <= iso(new Date(today.getTime() + 30 * 86_400_000)) && i.cents < 0).reduce((n, i) => n - i.cents, 0) ?? 0);
  const when = (d: string) => new Date(d + "T12:00:00Z").toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric", timeZone: "UTC" });
</script>

<WidgetCard title="Recurring" headline={outTotal > 0 ? `${formatCents(outTotal, { whole: true })} due soon` : ""} page="Recurring" {onnavigate} testid="widget-recurring">
  {#if items && items.length}
    <ul>
      {#each items as i (i.date + i.payee)}
        <li>
          <span class="when">{when(i.date)}</span>
          <span class="name">{i.payee}</span>
          <span class="val" class:in={i.cents > 0}>{i.cents > 0 ? "+" : ""}{formatCents(Math.abs(i.cents), { whole: true })}</span>
        </li>
      {/each}
    </ul>
  {:else if items}
    <p class="empty">Bills and subscriptions show here once a few months of <TbGoLink to="Documents">statements</TbGoLink> are in.</p>
  {/if}
</WidgetCard>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 92px 1fr auto; gap: 10px; padding: 7px 0; border-top: 1px solid var(--line); font-size: 13px; font-variant-numeric: tabular-nums; }
  li:first-child { border-top: 0; }
  .when { color: var(--muted); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); }
  .val { color: var(--ink); }
  .val.in { color: var(--ok); }
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
