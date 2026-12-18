<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { mineYoursOurs, setOwnerBudget, type Invoke, type MineYoursOurs } from "./api";
  import { formatCents } from "./money";
  import { localToday } from "./localDate";

  let { invoke, today = localToday() }: { invoke?: Invoke; today?: Date } = $props();

  type Range = "month" | "last" | "year";
  let range = $state<Range>("month");
  let data = $state<MineYoursOurs | null>(null);
  let error = $state("");
  let adding = $state<string | null>(null);
  let category = $state("");
  let amount = $state("");

  function iso(d: Date) {
    return d.toISOString().slice(0, 10);
  }

  function span(r: Range): [string, string] {
    const y = today.getUTCFullYear();
    const m = today.getUTCMonth();
    if (r === "year") return [`${y}-01-01`, iso(today)];
    if (r === "last") return [iso(new Date(Date.UTC(y, m - 1, 1, 12))), iso(new Date(Date.UTC(y, m, 0, 12)))];
    return [iso(new Date(Date.UTC(y, m, 1, 12))), iso(today)];
  }

  async function load() {
    error = "";
    try {
      const [f, t] = span(range);
      data = await mineYoursOurs(f, t, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    track(...MONEY, "household");
    void range;
    load();
  });

  async function save(owner: string, cat: string, cents: number | null) {
    error = "";
    try {
      await setOwnerBudget(owner, cat, cents, invoke);
      adding = null;
      category = "";
      amount = "";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function addBudget(owner: string) {
    const n = Number(amount.replace(/[$,\s]/g, ""));
    if (!category.trim() || !Number.isFinite(n) || n < 0) {
      error = "Type a category and a monthly amount.";
      return;
    }
    save(owner, category.trim(), Math.round(n * 100));
  }

  function topCategories(by: Record<string, number>) {
    return Object.entries(by)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 3);
  }
</script>

{#if data && data.owners.length > 2}
  <section class="tb-card myo" data-testid="mine-yours-ours">
    <div class="head">
      <h2>Mine, yours and ours</h2>
      <select aria-label="Period" bind:value={range}>
        <option value="month">This month</option>
        <option value="last">Last month</option>
        <option value="year">This year</option>
      </select>
    </div>
    <p class="hint">Each line counts once, under its owner, so these add up to the household.</p>
    <div class="cols">
      {#each data.owners as o (o.id)}
        <div class="col" data-testid={`owner-${o.id}`}>
          <h3>{o.label}</h3>
          <p>In {formatCents(o.incomeCents)} · Out {formatCents(o.spendingCents)}</p>
          {#if topCategories(o.byCategory).length}
            <ul>
              {#each topCategories(o.byCategory) as [c, v]}<li>{c}: {formatCents(v)}</li>{/each}
            </ul>
          {/if}
          {#if o.id !== "joint"}
            {#each o.budgets as b (b.category)}
              <div class="budget" class:over={b.spentCents > b.budgetCents}>
                <span>{b.category}: {formatCents(b.spentCents)} of {formatCents(b.budgetCents)}</span>
                <button type="button" class="link" aria-label={`Remove ${o.label}'s ${b.category} budget`} onclick={() => save(o.id, b.category, null)}>×</button>
              </div>
            {/each}
            {#if adding === o.id}
              <div class="add">
                <input aria-label="Category" bind:value={category} placeholder="Category" />
                <input aria-label="Monthly amount" bind:value={amount} placeholder="$ a month" inputmode="decimal" onkeydown={(e) => e.key === "Enter" && addBudget(o.id)} />
                <button type="button" onclick={() => addBudget(o.id)}>Add</button>
              </div>
            {:else}
              <button type="button" class="link" onclick={() => (adding = o.id)}>Add a budget for {o.label}</button>
            {/if}
          {/if}
        </div>
      {/each}
    </div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .myo { margin-top: 16px; }
  .head { display: flex; justify-content: space-between; align-items: center; }
  .head h2 { margin: 0; }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px; }
  .col h3 { margin: 0 0 4px; }
  .col ul { margin: 4px 0; padding-left: 18px; }
  .budget { display: flex; justify-content: space-between; align-items: center; }
  .budget.over span { color: var(--danger); }
  .add { display: flex; gap: 4px; flex-wrap: wrap; }
  .add input { width: 7rem; }
  .hint { color: var(--muted); font-size: 0.9rem; }
  .link { background: none; border: none; text-decoration: underline; cursor: pointer; padding: 0; }
  .err { color: var(--danger); }
</style>
