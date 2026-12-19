<script lang="ts">
  import CategoryPick from "./CategoryPick.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  import { categoryParents } from "./api";
  import { loadParents, type Parents } from "./categoryTree";
  import { localToday } from "./localDate";
  import { budgetStatus, categories, getRecurring, categoryChoices, saveReport, setBudget, setBudgetRollover, sideCategories, TOTAL_BUDGET, type BudgetRow, type Invoke, type SideFilter } from "./api";
  import { type Grain } from "./grain";
  import { formatCents, parseDollars } from "./money";
  import { budgetCsv } from "./report";
  import BudgetFill from "./BudgetFill.svelte";
  import BudgetGroups from "./BudgetGroups.svelte";
  import { expectedIncome, leftToAssign } from "./budgetAssign";
  import { monthEnd } from "./spendToday";
  import { upcoming } from "./upcoming";
  import { STARTER } from "./budgetGrid";
  import { budgetGroups, budgetTiles, type BudgetCard } from "./budgetView";
  import type { StatTile } from "../turtlebox/TbStatTiles.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { iconFor } from "../turtlebox/tb-icon";
  import { hue } from "../turtlebox/tb-cards";

  let { grain, side = "all", today = localToday(), invoke, tiles = $bindable([]) }: { grain: Grain; side?: SideFilter; today?: Date; invoke?: Invoke; tiles?: StatTile[] } = $props();
  let rows = $state<BudgetRow[]>([]);
  let parents = $state<Parents>({});
  $effect(() => {
    track("categories");
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  let choices = $state<string[]>([]);
  let available = $state(false);
  let category = $state(TOTAL_BUDGET);
  let amount = $state("");
  let error = $state("");
  let savedTo = $state("");
  let filling = $state(false);
  let filled = $state("");
  let incomeCents = $state<number | null>(null);
  const GROUPED_KEY = "golden.budgets.grouped";
  let grouped = $state(readGrouped());
  function readGrouped(): boolean {
    try { return localStorage.getItem(GROUPED_KEY) === "1"; } catch { return false; }
  }
  function setGrouped(on: boolean) {
    grouped = on;
    try { localStorage.setItem(GROUPED_KEY, on ? "1" : "0"); } catch { /* ignore */ }
  }
  let open = $state<string | number | null>(null);
  let groups = $derived(budgetGroups(rows, parents, grain));
  $effect(() => {
    tiles = available ? budgetTiles(rows, parents, grain, iso(today), incomeCents) : [];
  });
  async function setOne(cat: string, text: string) {
    await setStarter(cat, text);
  }
  let assign = $derived(incomeCents === null ? null : leftToAssign(incomeCents, rows, parents));

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    track(...MONEY);
    const g = grain;
    const sd = side;
    (async () => {
      try {
        rows = await budgetStatus(iso(today), g, invoke, sd);
        choices = await categoryChoices(invoke);
        available = true;
        try {
          const inc = g === "month" ? (sd === "all" ? await categories(iso(today), "month", true, invoke) : await sideCategories(iso(today), "month", true, sd, invoke)) : [];
          const received = g === "month" && Array.isArray(inc) ? inc.reduce((n, c) => n + c.cents, 0) : null;
          let coming: ReturnType<typeof upcoming> = [];
          if (received !== null) {
            try {
              const day = iso(today);
              const from = new Date(today);
              from.setFullYear(from.getFullYear() - 1);
              coming = upcoming(await getRecurring(iso(from), day, invoke), day, 6);
            } catch {
              coming = [];
            }
          }
          incomeCents = received === null ? null : expectedIncome(received, coming, monthEnd(iso(today)));
        } catch {
          incomeCents = null;
        }
      } catch {
        rows = [];
        available = false;
      }
    })();
  });

  /** Share of the budget used, capped for the bar. */
  export function usedPercent(r: BudgetRow): number {
    if (r.budgetCents <= 0) return 0;
    return Math.min(100, Math.round((r.spentCents / r.budgetCents) * 100));
  }

  async function toggleRoll(r: BudgetRow, on: boolean) {
    error = "";
    try {
      await setBudgetRollover(r.category === "Total" ? TOTAL_BUDGET : r.category, on, invoke, side);
    } catch (e) {
      error = String(e);
    }
  }

  async function exportCsv() {
    error = "";
    try {
      const day = iso(today);
      savedTo = await saveReport(`Golden budget ${grain} ${day}`, "csv", budgetCsv(rows, `${grain} of ${day}`), invoke);
    } catch (e) {
      error = String(e);
    }
  }

  /** Spending categories shown at $0 before any budget exists, so the list shows its shape. */
  const starterRows = STARTER.filter((s) => s.group !== "income").map((s) => s.category);
  async function setStarter(cat: string, text: string) {
    error = "";
    const t = text.trim();
    if (!t) return;
    const cents = parseDollars(t);
    if (cents === null || cents < 0) {
      error = `"${text}" is not an amount.`;
      return;
    }
    try {
      await setBudget(cat, cents, invoke, side);
    } catch (e) {
      error = String(e);
    }
  }

  async function save() {
    error = "";
    const dollars = parseDollars(amount);
    if (dollars === null || dollars < 0) {
      error = "Enter the monthly budget as a dollar amount, or 0 to remove it.";
      return;
    }
    // The box is entered per month; show it per month regardless of the grain toggle.
    try {
      await setBudget(category, dollars, invoke, side);
      amount = "";
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#snippet lead(item: BudgetCard)}
  <span class="b-lead" style={`--h:${hue(item.title)}`}><TbIcon name={iconFor(item.title, "tag")} weight="duotone" /></span>
{/snippet}
{#snippet detail(item: BudgetCard)}
  <div class="b-detail" data-testid="budget-detail">
    <label>Budget per month
      <input class="per" aria-label={`${item.title} budget per month`} placeholder={formatCents(item.row.budgetCents, { whole: true })} inputmode="decimal" onchange={(e) => setOne(item.title, e.currentTarget.value)} onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />
    </label>
    {#if grain === "month"}
      <label class="roll"><input type="checkbox" checked={!!item.row.rolls} onchange={(e) => toggleRoll(item.row, e.currentTarget.checked)} aria-label={`Roll over ${item.title}`} /> Roll what's left into next month</label>
    {/if}
  </div>
{/snippet}

{#if available}
  <section class="b-wrap" data-testid="budgets">
    <header class="b-head">
      <h2>{side === "business" ? "Business budgets" : side === "personal" ? "Personal budgets" : "Budgets"} this {grain}</h2>
      {#if !filling}<button type="button" onclick={() => { filled = ""; filling = true; }}>Fill from my spending</button>{/if}
    </header>
    {#if rows.length === 0}
      <p class="muted" data-testid="budgets-starter">Starter categories at $0, so you can see how this will look. Type a monthly amount next to any of them, or start from your average spending.</p>
      {#each starterRows as c}
        <div class="row starter" data-testid="budget-starter-row">
          <div class="head">
            <span class="sname">{c}</span>
            <span class="num">{formatCents(0, { whole: true })} of
              <input class="per" aria-label={`${c} budget per month`} placeholder="$0" inputmode="decimal" onchange={(e) => setStarter(c, e.currentTarget.value)} onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />
            </span>
          </div>
          <div class="bar"><div class="fill" style:width="0%"></div></div>
        </div>
      {/each}
    {/if}
    {#if filling}
      <BudgetFill day={iso(today)} {side} {invoke} oncancel={() => (filling = false)} ondone={(n) => { filling = false; filled = `${n} ${n === 1 ? "budget" : "budgets"} set from your spending.`; }} />
    {/if}
    {#if filled}<p role="status" class="muted small">{filled}</p>{/if}
    {#if assign && rows.some((r) => r.category !== "Total")}
      <p class="assign" data-testid="left-to-assign" class:over={assign.leftCents < 0}>
        {#if assign.leftCents >= 0}
          {formatCents(assign.leftCents, { whole: true })} of this month's expected income ({formatCents(incomeCents ?? 0, { whole: true })}) has no job yet.
        {:else}
          Your category budgets are {formatCents(-assign.leftCents, { whole: true })} more than this month's expected income ({formatCents(incomeCents ?? 0, { whole: true })}).
        {/if}
      </p>
    {/if}
    {#if grain === "month" && rows.some((r) => r.category !== "Total")}
      <label class="small muted"><input type="checkbox" checked={grouped} onchange={(e) => setGrouped(e.currentTarget.checked)} /> Group as fixed, flexible and non-monthly</label>
    {/if}
    {#if grouped && grain === "month" && rows.some((r) => r.category !== "Total")}
      <BudgetGroups day={iso(today)} {side} {invoke} />
    {:else}
    <TbCardList {groups} label={`Budgets this ${grain}`} noun={{ one: "category", many: "categories" }} {lead} {detail} bind:open storageKey="golden.budgets.groups" />
    {/if}
    <div class="tb-section b-set">
    <h3>Set a budget</h3>
    <form
      class="set"
      onsubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <label>
        Category
        <CategoryPick value={category === TOTAL_BUDGET ? "" : category} names={choices} {invoke} amountCents={-1} placeholder="Everything (overall)" allowClear label="Budget category" testid="budget-category" onpick={(v) => (category = v || TOTAL_BUDGET)} />
      </label>
      <label>
        Per month
        <input bind:value={amount} inputmode="decimal" placeholder="e.g. 400" />
      </label>
      <button type="submit">Set budget</button>
    </form>
    {#if rows.length > 0}
      <p><button type="button" onclick={exportCsv}>Export budget as CSV</button></p>
    {/if}
    {#if savedTo}<p class="muted small" data-testid="budget-saved">Saved to {savedTo}</p>{/if}
    {#if error}<p role="alert" class="err">{error}</p>{/if}
    </div>
  </section>
{/if}

<style>
  .b-wrap { margin-top: 16px; display: grid; gap: 12px; }
  .b-head { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .b-head h2 { margin: 0; }
  .b-set h3 { margin: 0 0 4px; font-size: 14px; }
  .b-lead { width: 100%; height: 100%; display: grid; place-items: center; color: #fff; background: linear-gradient(155deg, hsl(var(--h) 55% 62%), hsl(var(--h) 48% 42%)); }
  .b-lead :global(.tb-icon) { width: 55%; height: 55%; --tb-icon-duo: #fff; }
  .b-detail { display: flex; gap: 18px; align-items: center; flex-wrap: wrap; font-size: 13px; color: var(--body); padding: 4px 0; }
  .b-detail label { display: inline-flex; gap: 8px; align-items: center; }
  .row { padding: 8px 0; border-bottom: 1px solid var(--line); }
  .assign { margin: 4px 0 8px; color: var(--muted); }
  .assign.over { color: var(--bad); }
  .roll { margin-left: 12px; }
  .head { display: flex; justify-content: space-between; }
  .bar { height: 8px; background: var(--line); border-radius: 4px; margin: 6px 0 2px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); }
  .fill.over { background: var(--bad); }
  .over { color: var(--bad); }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .set { display: flex; gap: 12px; align-items: end; margin-top: 14px; flex-wrap: wrap; }
  .set label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .err { color: var(--bad); }
  .starter .sname { color: var(--muted); font-style: italic; }
  .per { width: 84px; height: 26px; text-align: right; padding: 0 6px; font: inherit; }
</style>
