<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { MONEY, track } from "./dataChanges.svelte";
  // The budget as a spreadsheet: income and expenses by category, one column per month or year.
  // Columns behind today show what happened; columns ahead show the plan, and a month ahead can be typed into.
  import { slide } from "svelte/transition";
  import { localToday } from "./localDate";
  import { budgetGrid, categoryParents, setBudgetKind, setBudgetMonths, setPlannedIncome, type BudgetGridData, type GridRow, type Invoke, type SideFilter } from "./api";
  import { formatCents, parseDollars } from "./money";
  import { GROUPS, VIEWS, nestGrid, ordinal, withStarter, periodName, rangeTitle, sum, sumOnce, value, when, windowStart, type GridView } from "./budgetGrid";
  import { loadParents } from "./categoryTree";

  let { side = "all", today = localToday(), invoke }: { side?: SideFilter; today?: Date; invoke?: Invoke } = $props();
  let view = $state<GridView>("month");
  let offset = $state(0);
  let data = $state<BudgetGridData | null>(null);
  // Before any statement, basic categories show at $0 so the layout is visible and can be typed into.
  let shaped = $derived(data ? withStarter(data) : null);
  let grid = $derived(shaped?.grid ?? null);
  let starter = $derived(shaped?.starter ?? new Set<string>());
  let error = $state("");
  let version = $state(0);
  let closed = $state<string[]>([]);
  let showUnbudgeted = $state<string[]>([]);
  let todayKey = $derived(`${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}`);
  /** Subcategory -> parent, so subcategories sit under their parent and plans count once. */
  let parents = $state<Record<string, string>>({});
  $effect(() => {
    track("categories");
    void version;
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  const total = (rows: GridRow[], i: number, w: -1 | 0 | 1) => sumOnce(rows, i, w, parents);
  const reduce = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  $effect(() => {
    track(...MONEY);
    const v = VIEWS[view];
    const from = windowStart(today, view, offset);
    const sd = side;
    void version;
    budgetGrid(from, v.grain, v.count, invoke, sd)
      .then((g) => {
        data = g && Array.isArray(g.rows) && Array.isArray(g.periods) ? g : null;
        error = "";
      })
      .catch((e) => {
        data = null;
        error = String(e);
      });
  });

  function pick(v: GridView) {
    view = v;
    offset = 0;
  }
  const flip = (k: string, list: string[]) => (list.includes(k) ? list.filter((x) => x !== k) : [...list, k]);
  let cols = $derived(grid ? grid.periods.map((_, i) => when(grid!, i, todayKey)) : []);
  let income = $derived(grid ? grid.rows.filter((r) => r.group === "income") : []);
  let expenses = $derived(grid ? grid.rows.filter((r) => r.group !== "income") : []);
  let sections = $derived([
    { key: "income", label: "Income", rows: income },
    ...GROUPS.map((g) => ({ key: g.key, label: g.label, rows: expenses.filter((r) => r.group === g.key) })),
  ].filter((s) => s.rows.length > 0));
  let editable = $derived(grid?.grain === "month");
  /** Past columns with nothing at all in them (before the first statement) show a dash, not $0. */
  let blank = $derived(grid && starter.size === 0 ? grid.periods.map((_, i) => cols[i] === -1 && grid!.rows.every((r) => !r.cells[i]?.actualCents)) : []);
  const money = (n: number, i: number) => (blank[i] ? "–" : formatCents(n, { whole: true }));

  async function save(row: GridRow, i: number, text: string) {
    if (!grid) return;
    const t = text.trim();
    const cents = t === "" ? null : parseDollars(t);
    if (t !== "" && (cents === null || cents < 0)) {
      error = `"${text}" is not an amount.`;
      return;
    }
    if (cents === row.cells[i].plannedCents && row.cells[i].source === "set") return;
    try {
      if (starter.has(row.category)) {
        // A starter row isn't saved anywhere yet. Income is planned as a monthly amount; spending keeps
        // the group it was shown in and gets this month's amount.
        if (row.group === "income") {
          await setPlannedIncome(row.category, cents ?? 0, invoke, side);
          error = "";
          version++;
          return;
        }
        if (cents === null) return;
        await setBudgetKind(row.category, row.group, invoke);
      }
      await setBudgetMonths(row.category, [grid.periods[i]], cents, invoke, side);
      error = "";
      version++;
    } catch (e) {
      error = String(e);
    }
  }
  /** Copy a month's plan to every later month shown. */
  async function fillRight(row: GridRow, i: number) {
    if (!grid) return;
    const months = grid.periods.slice(i + 1);
    try {
      await setBudgetMonths(row.category, months, row.cells[i].plannedCents, invoke, side);
      version++;
    } catch (e) {
      error = String(e);
    }
  }
  const cellTitle = (r: GridRow, i: number) => {
    const c = r.cells[i];
    const from = { set: "typed for this month", budget: "monthly budget", recurring: "recurring bills and paychecks", mixed: "several sources", "": "nothing planned" }[c.source];
    return `Actual ${formatCents(c.actualCents, { whole: true })} · Planned ${formatCents(c.plannedCents, { whole: true })} (${from})`;
  };
  const over = (r: GridRow, i: number) => r.group !== "income" && r.cells[i].plannedCents > 0 && r.cells[i].actualCents > r.cells[i].plannedCents;
</script>

<section class="grid-wrap tb-section" data-testid="budget-grid">
  <header class="gbar">
    <div class="title" role="heading" aria-level="2">{grid ? rangeTitle(grid.periods) : "Budget"}</div>
    <div class="steps">
      <button type="button" class="step" aria-label="Earlier" onclick={() => (offset -= VIEWS[view].step)}>←</button>
      <button type="button" class="step" aria-label="Later" onclick={() => (offset += VIEWS[view].step)}>→</button>
      <button type="button" onclick={() => (offset = 0)} disabled={offset === 0}>Today</button>
    </div>
    <div class="tb-seg" role="group" aria-label="Columns">
      {#each Object.entries(VIEWS) as [k, v]}
        <button type="button" aria-pressed={view === k} onclick={() => pick(k as GridView)}>{v.label}</button>
      {/each}
    </div>
  </header>
  {#if error}<p class="tb-notice" role="alert">{error}</p>{/if}

  {#if grid && grid.rows.length}
    {#if starter.size}
      <p class="tb-notice starter" data-testid="budget-starter">Starter categories at $0, so you can see how the budget will look. Type an amount in any month ahead to plan it. Your own categories take over once you import a statement.</p>
    {/if}
    <div class="scroller">
      <table class="sheet" style={`--cols:${grid.periods.length}`}>
        {#each sections as s, si (s.key)}
          {@const open = !closed.includes(s.key)}
          {@const planned = s.rows.filter((r) => r.budgeted)}
          {@const extra = s.rows.filter((r) => !r.budgeted)}
          {@const showExtra = showUnbudgeted.includes(s.key)}
          {#if si === 0 || (s.key !== "income" && sections[si - 1].key === "income")}
            <thead>
              <tr class="band">
                <th scope="col" class="name">{s.key === "income" ? "Income" : "Expenses"}</th>
                {#each grid.periods as p, i}<th scope="col" class="num" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{periodName(p)}</th>{/each}
              </tr>
            </thead>
          {/if}
          <tbody>
            <tr class="group">
              <th scope="row" class="name">
                <button type="button" class="fold" aria-expanded={open} onclick={() => (closed = flip(s.key, closed))}>
                  <svg class="chev" class:open viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 3 7.5 6 4.5 9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
                  {s.label}
                </button>
              </th>
              {#each grid.periods as _, i}<td class="num strong" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{money(total(s.rows, i, cols[i]), i)}</td>{/each}
            </tr>
          </tbody>
          {#if open}
            <tbody transition:slide={{ duration: reduce ? 0 : 160 }}>
              {#each nestGrid(showExtra ? [...planned, ...extra] : planned, parents) as it (it.kind === "row" ? it.row.category : `p:${it.name}`)}
                {#if it.kind === "parent" && !it.head}
                  <tr class="cat phead sub">
                    <th scope="row" class="name"><span class="cname">{it.name}</span></th>
                    {#each grid.periods as _, i}<td class="num" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{money(total(it.rows, i, cols[i]), i)}</td>{/each}
                  </tr>
                {:else}
                  {@const r = it.kind === "row" ? it.row : it.head!}
                  {@const depth = it.kind === "row" ? it.depth : 0}
                  {@const kids = it.kind === "parent" ? it.rows : null}
                  <tr class="cat" class:kid={depth === 1} class:phead={!!kids} class:unplanned={!r.budgeted} class:starter-row={starter.has(r.category)}>
                    <th scope="row" class="name"><span class="cname">{r.category}</span>{#if r.dueDay}<span class="due">({ordinal(r.dueDay)})</span>{/if}</th>
                    {#each r.cells as c, i}
                      <td class="num" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0} class:over={over(r, i)} title={cellTitle(r, i)}>
                        {#if cols[i] === 1 && editable}
                          <span class="edit">
                            <input class:set={c.source === "set"} aria-label={`${r.category} planned for ${periodName(grid.periods[i])}`} value={c.plannedCents ? formatCents(c.plannedCents, { whole: true }) : ""} placeholder="$0" inputmode="decimal" onchange={(e) => save(r, i, e.currentTarget.value)} onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />
                            {#if i < r.cells.length - 1 && c.plannedCents > 0}<button type="button" class="fill" title="Use this amount for every later month shown" aria-label={`Use ${periodName(grid.periods[i])} amount for later months`} onclick={() => fillRight(r, i)}>→</button>{/if}
                          </span>
                        {:else if cols[i] === 0}
                          <span class="pair">{formatCents(kids ? sum(kids, i, 0) : c.actualCents, { whole: true })}{#if c.plannedCents}<small>&nbsp;of {formatCents(c.plannedCents, { whole: true })}</small>{/if}</span>
                        {:else}
                          {money(kids && cols[i] === -1 ? sum(kids, i, -1) : value(r, i, cols[i]), i)}
                        {/if}
                      </td>
                    {/each}
                  </tr>
                {/if}
              {/each}
              {#if extra.length}
                <tr class="more">
                  <th scope="row" class="name"><button type="button" class="unb" onclick={() => (showUnbudgeted = flip(s.key, showUnbudgeted))}>{showExtra ? "Hide" : "Show"} {extra.length} unbudgeted</button></th>
                  {#each grid.periods as _, i}<td class="num muted" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{showExtra ? "" : money(total(extra, i, cols[i]), i)}</td>{/each}
                </tr>
              {/if}
            </tbody>
          {/if}
          {#if s.key === "income" || si === sections.length - 1}
            {@const rows = s.key === "income" ? income : expenses}
            <tbody>
              <tr class="total">
                <th scope="row" class="name">{s.key === "income" ? "Total income" : "Total expenses"}</th>
                {#each grid.periods as _, i}<td class="num" class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{money(total(rows, i, cols[i]), i)}</td>{/each}
              </tr>
            </tbody>
          {/if}
        {/each}
        <tbody>
          <tr class="left">
            <th scope="row" class="name">Left over</th>
            {#each grid.periods as _, i}
              {@const n = total(income, i, cols[i]) - total(expenses, i, cols[i])}
              <td class="num" class:neg={n < 0} class:now={cols[i] === 0} class:after-now={cols[i] === 1 && cols[i - 1] === 0}>{money(n, i)}</td>
            {/each}
          </tr>
        </tbody>
      </table>
    </div>
    <p class="hint">Months behind today show what happened. Months ahead show the plan: your budget, else the bills and paychecks Golden found repeating. Type in a month ahead to change just that month; leave it empty to go back to the usual amount.</p>
  {:else if grid}
    <div class="tb-empty"><p>Nothing to show yet. <TbGoLink to="Documents">Import a statement</TbGoLink>, or set a budget below.</p></div>
  {/if}
</section>

<style>
  .grid-wrap { margin-bottom: 24px; }
  .gbar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin-bottom: 12px; }
  .title { flex: 1 1 auto; font-size: 18px; font-weight: 600; color: var(--ink); }
  .steps { display: flex; gap: 4px; }
  .step { width: 28px; padding: 0; }
  .scroller { overflow-x: auto; border: 1px solid var(--line); border-radius: var(--r-md, 10px); background: var(--surface); }
  .sheet { border-collapse: separate; border-spacing: 0; width: max-content; min-width: 100%; font-size: 13px; }
  .sheet th, .sheet td { padding: 0 12px; height: 34px; white-space: nowrap; border-bottom: 1px solid var(--line); }
  .name { position: sticky; left: 0; z-index: 1; background: var(--surface); text-align: left; min-width: 220px; max-width: 260px; font-weight: 450; border-right: 1px solid var(--line); }
  .num { text-align: right; min-width: 96px; font-variant-numeric: tabular-nums; }
  .band th { height: 30px; background: var(--hover); color: var(--muted); font-size: 12px; font-weight: 500; }
  .band .name { background: var(--hover); }
  .group th, .group td { height: 40px; font-weight: 600; color: var(--ink); }
  .strong { font-weight: 600; }
  .fold { display: inline-flex; align-items: center; gap: 6px; border: 0; background: transparent; padding: 0; font: inherit; color: inherit; cursor: pointer; }
  .chev { width: 12px; height: 12px; transition: transform 160ms ease; }
  .chev.open { transform: rotate(90deg); }
  .cat.kid .name { padding-left: 48px; }
  .cat.phead th, .cat.phead td { font-weight: 600; color: var(--ink); }
  .cat .name { padding-left: 30px; color: var(--body); overflow: hidden; text-overflow: ellipsis; }
  .due { color: var(--muted); margin-left: 4px; }
  .unplanned .cname { color: var(--muted); }
  .more .name { padding-left: 30px; }
  .unb { border: 0; background: transparent; padding: 0; height: auto; font: inherit; color: var(--muted); cursor: pointer; }
  .unb:hover { color: var(--ink); text-decoration: underline; }
  .muted { color: var(--muted); }
  .total th, .total td { font-weight: 600; color: var(--ink); height: 40px; background: var(--paper); }
  .total .name { background: var(--paper); }
  .left th, .left td { font-weight: 600; color: var(--ink); height: 42px; border-bottom: 0; }
  .neg, .over { color: var(--danger); }
  /* The column holding today, and a rule between what happened and what is planned. */
  td.now, th.now { background: color-mix(in srgb, var(--accent) 7%, transparent); }
  .after-now { border-left: 2px solid var(--accent); }
  .edit { display: inline-flex; align-items: center; gap: 2px; }
  .edit input { width: 84px; height: 26px; text-align: right; border: 1px solid transparent; background: var(--paper); border-radius: var(--r-sm); padding: 0 6px; font: inherit; }
  .edit input:hover { border-color: var(--line); }
  .edit input:focus { border-color: var(--accent); outline: none; background: var(--surface); }
  .edit input.set { font-weight: 600; }
  .fill { width: 18px; height: 22px; padding: 0; border: 0; background: transparent; color: var(--muted); opacity: 0; transition: opacity 120ms ease; }
  td:hover .fill, .fill:focus { opacity: 1; }
  .pair small { color: var(--muted); font-size: 11px; }
  .starter { margin: 0 0 10px; }
  .starter-row .cname { color: var(--muted); font-style: italic; }
  .hint { color: var(--muted); font-size: 12px; margin-top: 8px; max-width: 760px; }
  @media (prefers-reduced-motion: reduce) { .chev, .fill { transition: none; } }
</style>
