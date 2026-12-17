<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { budgetGroups, setBudgetKind, type BudgetGroup, type BudgetKind, type Invoke, type SideFilter } from "./api";
  import { formatCents } from "./money";

  let { day, side = "all", version = 0, invoke }: { day: string; side?: SideFilter; version?: number; invoke?: Invoke } = $props();
  let groups = $state<BudgetGroup[]>([]);
  let error = $state("");

  const KINDS: { kind: BudgetKind; label: string }[] = [
    { kind: "fixed", label: "Fixed" },
    { kind: "flexible", label: "Flexible" },
    { kind: "nonMonthly", label: "Non-monthly" },
  ];
  const HELP: Record<BudgetKind, string> = {
    fixed: "About the same every month, like rent or a phone plan.",
    flexible: "Changes month to month, like groceries or eating out.",
    nonMonthly: "A few times a year, like insurance or gifts. Shown for the year so far too.",
  };

  $effect(() => {
    track(...MONEY);
    const d = day;
    const s = side;
    void version;
    (async () => {
      try {
        const g = await budgetGroups(d, invoke, s);
        groups = Array.isArray(g) ? g : [];
      } catch (e) {
        groups = [];
        error = String(e);
      }
    })();
  });

  async function move(category: string, kind: string) {
    error = "";
    try {
      await setBudgetKind(category, kind as BudgetKind | "", invoke);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div data-testid="budget-groups">
  {#each groups as g}
    <div class="group" data-testid="budget-group">
      <h3>
        <span>{g.label}</span>
        <span class="num" class:over={g.remainingCents < 0}>{formatCents(g.spentCents, { whole: true })} of {formatCents(g.budgetCents, { whole: true })}</span>
      </h3>
      <p class="muted small">{HELP[g.kind]}</p>
      {#each g.rows as r}
        <div class="row">
          <span>{r.category}</span>
          <span class="num" class:over={r.remainingCents < 0}>
            {formatCents(r.spentCents, { whole: true })} of {formatCents(r.budgetCents, { whole: true })}
            {#if g.kind === "nonMonthly"}
              <span class="muted small" data-testid="year-so-far">· this year {formatCents(r.yearSpentCents, { whole: true })} of {formatCents(r.yearBudgetCents, { whole: true })}</span>
            {/if}
          </span>
          <select value={r.guessed ? "" : r.kind} onchange={(e) => move(r.category, e.currentTarget.value)} aria-label={`Group for ${r.category}`}>
            <option value="">{KINDS.find((k) => k.kind === r.kind)?.label} (guessed)</option>
            {#each KINDS as k}<option value={k.kind}>{k.label}</option>{/each}
          </select>
        </div>
      {/each}
    </div>
  {/each}
  {#if error}<p role="alert" class="err">{error}</p>{/if}
</div>

<style>
  .group { padding: 8px 0 12px; border-bottom: 1px solid var(--line); }
  h3 { display: flex; justify-content: space-between; margin: 6px 0 2px; font-size: 15px; }
  .row { display: grid; grid-template-columns: 1fr auto auto; gap: 12px; align-items: center; padding: 4px 0; }
  .over { color: var(--bad); }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .err { color: var(--bad); }
</style>
