<script lang="ts">
  // The dark card beside the setup list: each reveal seen so far in one line, and the next one.
  // Click a line to see that reveal again.
  import { cashFlow, getNetWorthSeries, getRecurring, listAccounts, type Invoke } from "../api";
  import { formatCents } from "../money";
  import { cashFlowReveal } from "../onboarding";
  import { isCardPayment, recurringWindow, perMonth, transferRows } from "./setupData";

  let { stage, invoke, onopen }: { stage: number; invoke?: Invoke; onopen: (n: number) => void } = $props();

  const NAMES = ["", "Your money, all in one place", "Where every dollar goes", "Your net worth, back and forward"];
  let lines = $state<string[]>(["", "", "", ""]);

  function lastFullMonths(n: number): [string, string] {
    const now = new Date();
    const end = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 0));
    const start = new Date(Date.UTC(end.getUTCFullYear(), end.getUTCMonth() - (n - 1), 1));
    return [start.toISOString().slice(0, 10), end.toISOString().slice(0, 10)];
  }

  $effect(() => {
    const done = stage;
    if (done < 2) return;
    Promise.all([getNetWorthSeries("month", 0, null, "all", invoke), listAccounts(invoke)])
      .then(([s, a]) => {
        const nw = s.periods[s.periods.length - 1]?.netWorthCents ?? 0;
        const line = `Net worth ${formatCents(nw, { whole: true })} · ${a.length} ${a.length === 1 ? "account" : "accounts"}`;
        lines[1] = line;
        if (done >= 4) lines[3] = line.split(" · ")[0];
      })
      .catch(() => {});
    if (done < 3) return;
    Promise.all([cashFlow(...lastFullMonths(3), "month", invoke), getRecurring(...recurringWindow(), invoke)])
      .then(([rows, rec]) => {
        const cf = cashFlowReveal(rows);
        const saved = transferRows(rec).filter((r) => !isCardPayment(r)).reduce((a, r) => a + perMonth(r.yearlyCents), 0);
        lines[2] = cf && cf.inCents > 0 ? `Saving ${Math.round((saved / cf.inCents) * 100)}% of pay` : "An average month";
      })
      .catch(() => {});
  });
</script>

<section class="revealed" aria-labelledby="revealed-title">
  <h2 id="revealed-title">Revealed so far</h2>
  {#if stage < 2}<p class="none">Finish stage 1 to see everything you own, minus everything you owe.</p>{/if}
  {#each [1, 2, 3].filter((n) => n < stage) as n (n)}
    <button type="button" class="line" onclick={() => onopen(n)} aria-label={`See ${NAMES[n].toLowerCase()} again`}>
      <b>{NAMES[n]}</b>{#if lines[n]}<small>{lines[n]}</small>{/if}
    </button>
  {/each}
  {#if stage <= 3}<p class="next">Next: {NAMES[stage].toLowerCase()}</p>{/if}
</section>

<style>
  .revealed { background: #1c1b18; color: #f3eee4; border-radius: 20px; padding: 20px 22px; display: flex; flex-direction: column; gap: 12px; box-shadow: var(--elev-1); }
  h2 { margin: 0 0 2px; font-size: 15px; font-weight: 600; color: #f3eee4; text-transform: none; letter-spacing: 0; }
  .line { all: unset; display: flex; flex-direction: column; gap: 2px; cursor: pointer; }
  .line b { font-size: 13.5px; font-weight: 600; }
  .line small { font-size: 12.5px; color: #b5ad9f; }
  .line:hover b { text-decoration: underline; }
  .line:focus-visible { outline: 2px solid #d4a853; outline-offset: 4px; border-radius: 4px; }
  .none { margin: 0; font-size: 12.5px; color: #b5ad9f; line-height: 1.5; }
  .next { margin: 2px 0 0; font-size: 12.5px; color: #d4a853; }
</style>
