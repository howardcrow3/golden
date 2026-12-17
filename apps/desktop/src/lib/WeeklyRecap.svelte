<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { markRecapSeen, weeklyRecap, type Invoke, type WeeklyRecap } from "./api";
  import { formatCents } from "./money";
  import RecapEmail from "./RecapEmail.svelte";

  /** The Monday recap: last week against the week before, bills due, budget pace, and saving moves. */
  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let r = $state<WeeklyRecap | null>(null);
  let open = $state(false);

  $effect(() => {
    track(...MONEY);
    (async () => {
      try {
        const got = await weeklyRecap(invoke);
        r = got && typeof got.weekOf === "string" ? got : null;
      } catch {
        r = null;
      }
    })();
  });

  const fmt = (c: number) => formatCents(c, { whole: true });
  let change = $derived(r ? r.spentCents - r.priorWeekCents : 0);
  let weekName = $derived(r ? new Date(r.weekOf + "T00:00:00").toLocaleDateString(undefined, { month: "short", day: "numeric" }) : "");

  async function close() {
    if (!r) return;
    await markRecapSeen(r.weekOf, invoke).catch(() => {});
    r = { ...r, seen: true };
    open = false;
  }
</script>

{#if r && (!r.seen || open)}
  <section class="card recap" data-testid="weekly-recap">
    <h2>Your week from {weekName}</h2>
    <p>
      You spent <strong>{fmt(r.spentCents)}</strong>{#if r.priorWeekCents > 0}, {change === 0 ? "the same as" : `${fmt(Math.abs(change))} ${change > 0 ? "more than" : "less than"}`} the week before{/if}.
      {#if r.budget && r.budget.budgetCents > 0}
        This month you've used {Math.round((r.budget.spentCents * 100) / r.budget.budgetCents)}% of your budget with {r.budget.monthGonePct}% of the month gone.
      {/if}
    </p>
    {#if r.bills.length}
      <h3>Due in the next 7 days</h3>
      <ul>{#each r.bills as b}<li>{b.payee} · {fmt(b.cents)} · {b.day}</li>{/each}</ul>
    {/if}
    {#if r.moves.length}
      <h3>Savings found</h3>
      <ul data-testid="saving-moves">
        {#each r.moves as m}
          <li>{m.text} <span class="muted">About {fmt(m.yearlyCents)} a year.</span>{#if onnavigate} <button type="button" class="link" onclick={() => onnavigate?.(m.page)}>Open {m.page}</button>{/if}</li>
        {/each}
      </ul>
    {/if}
    <button type="button" class="link" onclick={close}>Done for this week</button>
    <RecapEmail {invoke} />
  </section>
{:else if r}
  <p class="again"><button type="button" class="link" onclick={() => (open = true)}>Show this week's recap</button></p>
{/if}

<style>
  .recap ul { padding-left: 18px; margin: 4px 0 10px; font-size: 13px; }
  .recap h3 { font-size: 13px; margin: 10px 0 2px; }
  .muted { color: var(--muted); }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .again { font-size: 12.5px; margin: 0 0 8px; }
</style>
