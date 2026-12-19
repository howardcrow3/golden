<script lang="ts">
  // The dark card beside the setup list (turtlebox-ui TbRevealedSoFar): each reveal seen so far in
  // one line, and the next one. Golden works out the lines; click one to see that reveal again.
  import { cashFlow, getNetWorthSeries, getRecurring, listAccounts, type Invoke } from "../api";
  import { formatCents } from "../money";
  import TbRevealedSoFar from "../../turtlebox/TbRevealedSoFar.svelte";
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

<TbRevealedSoFar
  seen={[1, 2, 3].filter((n) => n < stage).map((n) => ({ n, name: NAMES[n], line: lines[n] }))}
  next={stage <= 3 ? NAMES[stage] : ""}
  empty={stage < 2 ? "Finish stage 1 to see everything you own, minus everything you owe." : ""}
  {onopen}
/>
