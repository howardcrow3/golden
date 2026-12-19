<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { applyBudgetFill, budgetFill, type BudgetFill, type Invoke, type SideFilter } from "./api";
  import { formatCents, parseDollars } from "./money";

  let { day, side = "all", invoke, ondone, oncancel }: { day: string; side?: SideFilter; invoke?: Invoke; ondone?: (n: number) => void; oncancel?: () => void } = $props();

  let months = $state(6);
  let fill = $state<BudgetFill | null>(null);
  let picked = $state<Record<string, boolean>>({});
  let amounts = $state<Record<string, string>>({});
  let setTotal = $state(true);
  let error = $state("");
  let busy = $state(false);

  const monthName = (k: string | null) => {
    if (!k) return "";
    const [y, m] = k.split("-").map(Number);
    return new Date(Date.UTC(y, m - 1, 1)).toLocaleString("en-US", { month: "short", year: "numeric", timeZone: "UTC" });
  };

  $effect(() => {
    track("transactions", "categories");
    const n = months;
    (async () => {
      error = "";
      try {
        const f = await budgetFill(day, n, invoke, side);
        fill = f;
        const p: Record<string, boolean> = {};
        const a: Record<string, string> = {};
        for (const r of f.rows) {
          // Pick categories that have no budget yet; leave ones you already set alone.
          p[r.category] = r.currentCents == null;
          a[r.category] = String(Math.round(r.averageCents / 100));
        }
        picked = p;
        amounts = a;
      } catch (e) {
        fill = null;
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  let chosen = $derived(fill ? fill.rows.filter((r) => picked[r.category]) : []);

  async function apply() {
    error = "";
    const picks: { category: string; monthlyCents: number }[] = [];
    for (const r of chosen) {
      const c = parseDollars(amounts[r.category] ?? "");
      if (c === null || c < 0) {
        error = `Enter a dollar amount for ${r.category}.`;
        return;
      }
      picks.push({ category: r.category, monthlyCents: c });
    }
    busy = true;
    try {
      await applyBudgetFill(picks, setTotal, invoke, side);
      ondone?.(picks.length);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="fill-panel" data-testid="budget-fill">
  <div class="top">
    <b>Start from what you really spent</b>
    <label>Average of the last
      <select bind:value={months} aria-label="Months to average">
        <option value={3}>3 months</option>
        <option value={6}>6 months</option>
        <option value={12}>12 months</option>
      </select>
    </label>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if fill && fill.months === 0}
    <p class="muted">There isn't a whole month of history yet. <TbGoLink to="Documents">Import a statement</TbGoLink> that covers a full month first.</p>
  {:else if fill}
    <p class="muted small">{fill.months === 1 ? monthName(fill.toMonth) : `${monthName(fill.fromMonth)} to ${monthName(fill.toMonth)}`}{fill.months < months ? ` (only ${fill.months} whole ${fill.months === 1 ? "month" : "months"} of history so far)` : ""}. Rounded up to whole dollars; change any amount before you set it.</p>
    <table>
      <thead><tr><th></th><th>Category</th><th class="r">Average</th><th class="r">Last month</th><th class="r">Now</th><th class="r">Budget per month</th></tr></thead>
      <tbody>
        {#each fill.rows as r (r.category)}
          <tr data-testid="fill-row">
            <td><input type="checkbox" bind:checked={picked[r.category]} aria-label={`Set ${r.category}`} /></td>
            <td>{r.category}{#if r.monthsWithSpending < fill.months} <span class="muted small">({r.monthsWithSpending} of {fill.months} months)</span>{/if}</td>
            <td class="r num">{formatCents(r.averageCents, { whole: true })}</td>
            <td class="r num">{formatCents(r.lastMonthCents, { whole: true })}</td>
            <td class="r num muted">{r.currentCents == null ? "—" : formatCents(r.currentCents, { whole: true })}</td>
            <td class="r"><input class="amt" bind:value={amounts[r.category]} inputmode="decimal" aria-label={`Budget for ${r.category}`} disabled={!picked[r.category]} /></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <label class="check"><input type="checkbox" bind:checked={setTotal} /> Also set the overall budget to the sum of all category budgets</label>
    <div class="btns">
      <button type="button" disabled={busy || chosen.length === 0} onclick={apply}>Set {chosen.length} {chosen.length === 1 ? "budget" : "budgets"}</button>
      <button type="button" onclick={() => oncancel?.()}>Cancel</button>
    </div>
  {/if}
</div>

<style>
  .fill-panel { border: 1px solid var(--line); border-radius: 8px; padding: 12px; margin: 12px 0; }
  .top { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  table { width: 100%; margin: 8px 0; }
  .r { text-align: right; }
  .amt { width: 6rem; text-align: right; }
  .btns { display: flex; gap: 8px; margin-top: 8px; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .err { color: var(--bad); }
</style>
