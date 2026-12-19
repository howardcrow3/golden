<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  // One category up close, in a panel that slides in from the right: rename it, choose its
  // parent, set its budget and rollover, see a 12-month trend, its subcategories, the rules
  // that file into it and its latest lines, and hide or merge it.
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { MONEY, onDataChange } from "./dataChanges.svelte";
  import {
    budgetStatus, listAllTransactions, listSmartRules, mergeCategory, renameCategory, setBudget, setBudgetRollover,
    setCategoryHidden, setCategoryParent, type CategoryNode, type Invoke, type SmartRuleRow, type TxnRow,
  } from "./api";
  import { formatCents } from "./money";
  import { iconOf } from "./categoryTree";

  let {
    invoke,
    node,
    parent = null,
    parents = [],
    others = [],
    today,
    onclose,
    onchanged,
  }: {
    invoke?: Invoke;
    node: CategoryNode;
    /** The parent it sits under now, or null at the top level. */
    parent?: string | null;
    /** Top-level names it could move under (same kind, not itself). */
    parents?: string[];
    /** Every other category of its kind, for merging. */
    others?: string[];
    today: string;
    onclose: () => void;
    onchanged?: (name?: string) => void;
  } = $props();

  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const income = $derived(node.kind === "income");
  const names = $derived(new Set([node.name, ...node.children.map((c) => c.name)]));
  const ic = $derived(iconOf(node.name));

  let lines = $state<TxnRow[]>([]);
  let rules = $state<SmartRuleRow[]>([]);
  let rolls = $state(false);
  let name = $state("");
  let budget = $state("");
  let mergeInto = $state("");
  let confirmMerge = $state(false);
  let error = $state("");
  let note = $state("");

  $effect(() => {
    name = node.name;
    budget = node.budgetCents != null && !node.budgetFromChildren ? String(Math.round(node.budgetCents / 100)) : "";
    void load(node.name);
  });
  // Lines, rules and rollover follow changes made anywhere; the name and budget fields don't, so
  // nothing replaces what is being typed.
  $effect(() => onDataChange(MONEY, () => void load(node.name)));

  function monthsBack(n: number): string[] {
    const y = Number(today.slice(0, 4)), m = Number(today.slice(5, 7)) - 1;
    return Array.from({ length: n }, (_, i) => {
      const d = new Date(Date.UTC(y, m - (n - 1 - i), 1));
      return d.toISOString().slice(0, 7);
    });
  }
  const months = $derived(monthsBack(12));

  async function load(n: string) {
    try {
      const [all, rs, bs] = await Promise.all([
        listAllTransactions(`${months[0]}-01`, today, invoke),
        listSmartRules(invoke).catch(() => [] as SmartRuleRow[]),
        income ? Promise.resolve([]) : budgetStatus(today, "month", invoke).catch(() => []),
      ]);
      if (n !== node.name) return;
      lines = all;
      rules = rs;
      rolls = !!bs.find((b) => b.category === n)?.rolls;
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  /** What one line puts into this category (and its subcategories), sign turned so spending is positive. */
  function share(t: TxnRow): number {
    if (t.refunded) return 0;
    const raw = t.splits?.length ? t.splits.filter((s) => names.has(s.category)).reduce((a, s) => a + s.cents, 0) : t.category && names.has(t.category) ? t.amountCents : 0;
    return income ? raw : -raw;
  }
  const mine = $derived(lines.filter((t) => share(t) !== 0));
  const byMonth = $derived(months.map((m) => mine.filter((t) => t.day.startsWith(m)).reduce((a, t) => a + share(t), 0)));
  const peak = $derived(Math.max(1, ...byMonth, node.budgetCents ?? 0));
  const avg = $derived(Math.round(byMonth.slice(0, -1).reduce((a, b) => a + b, 0) / 11));
  const ytd = $derived(months.map((m, i) => (m.startsWith(today.slice(0, 4)) ? byMonth[i] : 0)).reduce((a, b) => a + b, 0));
  const recent = $derived([...mine].sort((a, b) => b.day.localeCompare(a.day)).slice(0, 8));
  const filing = $derived(rules.filter((r) => (r.then.category && names.has(r.then.category)) || r.then.split?.some((s) => names.has(s.category))));
  const kidCents = (c: CategoryNode) => c.cents;

  async function act(f: () => Promise<unknown>, done: string, renamed?: string) {
    try {
      await f();
      note = done;
      error = "";
      onchanged?.(renamed);
    } catch (e) {
      error = String(e);
    }
  }
  const saveName = () => {
    const n = name.trim();
    if (n && n !== node.name) act(() => renameCategory(node.name, n, invoke), `Renamed to ${n}`, n);
  };
  const saveBudget = () => {
    const d = Number(budget.replace(/[$,\s]/g, "") || "0");
    if (Number.isFinite(d) && d >= 0) act(() => setBudget(node.name, Math.round(d * 100), invoke), "Budget saved");
  };
  const toggleRoll = () => act(() => setBudgetRollover(node.name, !rolls, invoke).then(() => (rolls = !rolls)), rolls ? "Rollover off" : "Leftover now rolls into next month");
  const pickParent = (p: string) => act(() => setCategoryParent(node.name, p || null, invoke), p ? `Now inside ${p}` : "Now at the top level");
  const hide = () => act(() => setCategoryHidden(node.name, true, invoke).then(onclose), "Hidden");
  const merge = () => act(() => mergeCategory(node.name, mergeInto, true, invoke).then(onclose), `Merged into ${mergeInto}`);
  /** Lifts the panel to <body> so no transformed ancestor clips or offsets it. */
  function portal(el: HTMLElement) {
    document.body.appendChild(el);
    return { destroy: () => el.remove() };
  }
  const monthLabel = (m: string) => MONTHS[Number(m.slice(5, 7)) - 1];
  const dayLabel = (d: string) => `${MONTHS[Number(d.slice(5, 7)) - 1]} ${Number(d.slice(8, 10))}`;
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />
<div class="layer" use:portal>
<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="sheet" role="dialog" aria-modal="true" aria-labelledby="cat-dlg-name" data-testid="category-details">
  <header>
    <span class="lead" style={`--h:${ic.hue}`}><TbIcon name={ic.icon} weight="duotone" /></span>
    <div class="title">
      <input id="cat-dlg-name" class="name" aria-label="Category name" bind:value={name} onblur={saveName} onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()} />
      <span class="sub">
        <span class="pill" class:inc={income}>{income ? "Income" : "Spending"}</span>
        {#if node.children.length}<span>Parent of {node.children.length}</span>{:else if parent}<span>Inside {parent}</span>{:else}<span>Top level</span>{/if}
      </span>
    </div>
    <button type="button" class="x" aria-label="Close" onclick={onclose}><TbIcon name="x" size={16} /></button>
  </header>

  <section class="stats">
    <div><b class="num">{formatCents(byMonth[11] ?? 0, { whole: true })}</b><small>this month{node.budgetCents != null ? ` of ${formatCents(node.budgetCents, { whole: true })}` : ""}</small></div>
    <div><b class="num">{formatCents(avg, { whole: true })}</b><small>monthly average</small></div>
    <div><b class="num">{formatCents(ytd, { whole: true })}</b><small>so far this year</small></div>
  </section>

  <section class="card">
    <h3>Last 12 months</h3>
    <div class="chart" role="img" aria-label={`Monthly ${income ? "income" : "spending"} for ${node.name}`}>
      {#if node.budgetCents != null && !income}<span class="bline" style={`bottom:${(node.budgetCents / peak) * 100}%`}><small>budget</small></span>{/if}
      {#each months as m, i (m)}
        {@const v = byMonth[i]}
        <span class="col" title={`${monthLabel(m)}: ${formatCents(v, { whole: true })}`}>
          <i class:now={i === 11} class:over={!income && node.budgetCents != null && v > node.budgetCents} style={`height:${Math.max(2, (v / peak) * 100)}%`}></i>
          <small>{monthLabel(m)}</small>
        </span>
      {/each}
    </div>
  </section>

  <section class="card grid2">
    <label>
      <span class="lab">Parent</span>
      <select aria-label="Parent" value={parent ?? ""} disabled={node.children.length > 0} onchange={(e) => pickParent((e.currentTarget as HTMLSelectElement).value)}>
        <option value="">Top level</option>
        {#each parents as p (p)}<option value={p}>{p}</option>{/each}
      </select>
      {#if node.children.length}<small class="muted">A parent stays at the top level.</small>{/if}
    </label>
    {#if !income}
      <label>
        <span class="lab">Monthly budget</span>
        <span class="money"><span>$</span><input class="num" aria-label="Monthly budget" inputmode="decimal" placeholder={node.budgetFromChildren && node.budgetCents != null ? String(Math.round(node.budgetCents / 100)) : "None"} bind:value={budget} onblur={saveBudget} onkeydown={(e) => e.key === "Enter" && saveBudget()} /></span>
        {#if node.children.length}<small class="muted">Covers its subcategories too.</small>{/if}
      </label>
      <button type="button" class="switch" role="switch" aria-checked={rolls} onclick={toggleRoll}>
        <span class="knob"></span><span>Roll leftover into next month</span>
      </button>
    {/if}
  </section>

  {#if node.children.length}
    <section class="card">
      <h3>Subcategories</h3>
      {#each node.children as c (c.name)}
        {@const ci = iconOf(c.name)}
        <div class="li"><span class="lead sm" style={`--h:${ci.hue}`}><TbIcon name={ci.icon} weight="duotone" /></span><span>{c.name}</span><span class="num">{formatCents(kidCents(c), { whole: true })}</span></div>
      {/each}
    </section>
  {/if}

  <section class="card">
    <h3>Rules that file here <span class="muted">{filing.length}</span></h3>
    {#each filing as r (r.id)}
      <div class="li rule"><TbIcon name="lightning" weight="duotone" size={16} /><span>{r.summary || r.name}</span>{#if !r.enabled}<span class="muted">off</span>{/if}</div>
    {:else}
      <p class="muted">No rules yet. <TbGoLink to="Transactions">Recategorize a line</TbGoLink> and choose "remember" to make one.</p>
    {/each}
  </section>

  <section class="card">
    <h3>Recent</h3>
    {#each recent as t (t.id)}
      <div class="li txn"><small class="muted">{dayLabel(t.day)}</small><span>{t.payee}</span><span class="num">{formatCents(share(t))}</span></div>
    {:else}
      <p class="muted">Nothing in the last 12 months.</p>
    {/each}
  </section>

  <footer>
    {#if note}<span class="note" role="status">{note}</span>{/if}
    {#if error}<span class="err" role="alert">{error}</span>{/if}
    <div class="acts">
      <button type="button" class="ghost" onclick={hide}><TbIcon name="eye-slash" size={15} /> Hide</button>
      <select aria-label="Merge into" bind:value={mergeInto}>
        <option value="">Merge into…</option>
        {#each others as o (o)}<option value={o}>{o}</option>{/each}
      </select>
      {#if mergeInto}
        {#if confirmMerge}
          <button type="button" class="danger" onclick={merge}>Move all lines into {mergeInto}</button>
        {:else}
          <button type="button" class="ghost" onclick={() => (confirmMerge = true)}>Merge</button>
        {/if}
      {/if}
    </div>
  </footer>
</div>
</div>

<style>
  .layer { display: contents; }
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 60; animation: fade 0.18s ease; }
  .sheet { position: fixed; top: 12px; right: 12px; bottom: 12px; width: min(520px, calc(100vw - 24px)); z-index: 61; overflow-y: auto; display: grid; align-content: start; gap: 12px; padding: 18px; border-radius: 20px; background: var(--canvas); box-shadow: var(--sheen), var(--elev-3); animation: slide 0.22s cubic-bezier(0.2, 0.8, 0.2, 1); }
  @keyframes slide { from { transform: translateX(24px); opacity: 0; } }
  @keyframes fade { from { opacity: 0; } }
  header { display: grid; grid-template-columns: auto 1fr auto; gap: 12px; align-items: center; }
  .title { display: grid; gap: 4px; min-width: 0; }
  .name { font: inherit; font-size: 20px; font-weight: 700; color: var(--ink); border: 0; background: none; padding: 2px 6px; margin-left: -6px; border-radius: 8px; }
  .name:hover { background: var(--sunken); }
  .name:focus { outline: none; background: var(--sunken); box-shadow: var(--well); }
  .sub { display: flex; gap: 8px; align-items: center; font-size: 12px; color: var(--muted); }
  .pill { padding: 2px 8px; border-radius: 999px; font-weight: 600; background: color-mix(in srgb, var(--danger) 14%, transparent); color: var(--danger); }
  .pill.inc { background: color-mix(in srgb, var(--ok) 16%, transparent); color: var(--ok); }
  .x { appearance: none; border: 0; width: 32px; height: 32px; border-radius: 10px; display: grid; place-items: center; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); color: var(--body); cursor: pointer; }
  .lead { width: 48px; height: 48px; border-radius: 14px; display: grid; place-items: center; background: linear-gradient(160deg, hsl(var(--h) 60% 58%), hsl(var(--h) 55% 44%)); box-shadow: 0 6px 14px -6px hsl(var(--h) 50% 35% / 0.6); }
  .lead :global(.tb-icon) { width: 55%; height: 55%; color: #fff; --tb-icon-duo: #fff; }
  .lead.sm { width: 26px; height: 26px; border-radius: 8px; }
  .stats { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .stats div { display: grid; gap: 2px; padding: 12px 14px; border-radius: 14px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); }
  .stats b { font-size: 18px; color: var(--ink); }
  .stats small { font-size: 11.5px; color: var(--muted); }
  .card { padding: 14px 16px; border-radius: 16px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); display: grid; gap: 6px; }
  h3 { margin: 0 0 4px; font-size: 13px; font-weight: 600; color: var(--ink); text-transform: none; letter-spacing: 0; }
  .chart { position: relative; height: 130px; display: grid; grid-template-columns: repeat(12, 1fr); gap: 6px; align-items: end; padding-top: 6px; }
  .col { display: grid; grid-template-rows: 1fr auto; height: 100%; align-items: end; justify-items: center; gap: 4px; }
  .col i { width: 100%; max-width: 22px; border-radius: 6px 6px 3px 3px; background: color-mix(in srgb, var(--accent) 35%, var(--sunken)); }
  .col i.now { background: var(--accent); }
  .col i.over { background: color-mix(in srgb, var(--danger) 70%, var(--sunken)); }
  .col small { font-size: 10px; color: var(--muted); }
  .bline { position: absolute; left: 0; right: 0; border-top: 1.5px dashed color-mix(in srgb, var(--ink) 35%, transparent); margin-bottom: 18px; pointer-events: none; }
  .bline small { position: absolute; right: 0; top: -15px; font-size: 10px; color: var(--muted); }
  .grid2 { grid-template-columns: 1fr 1fr; gap: 12px; align-items: start; }
  label { display: grid; gap: 4px; }
  .lab { font-size: 11.5px; font-weight: 600; color: var(--muted); }
  select, .money { font: inherit; font-size: 13px; height: 36px; line-height: normal; padding: 0 10px; border-radius: 10px; border: 0; background: var(--sunken); box-shadow: var(--well); color: var(--ink); }
  .money { display: flex; gap: 4px; align-items: center; }
  .money input { border: 0; background: none; font: inherit; color: var(--ink); width: 100%; outline: none; }
  .switch { grid-column: 1 / -1; appearance: none; border: 0; background: none; padding: 0; display: flex; gap: 10px; align-items: center; font: inherit; font-size: 13px; color: var(--body); cursor: pointer; }
  .knob { width: 34px; height: 20px; border-radius: 999px; background: var(--sunken); box-shadow: var(--well); position: relative; transition: background 0.15s; }
  .knob::after { content: ""; position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 50%; background: var(--raised-2); box-shadow: var(--elev-1); transition: transform 0.15s; }
  .switch[aria-checked="true"] .knob { background: var(--accent); }
  .switch[aria-checked="true"] .knob::after { transform: translateX(14px); }
  .li { display: grid; grid-template-columns: auto 1fr auto; gap: 10px; align-items: center; font-size: 13px; color: var(--body); padding: 4px 0; }
  .li.rule { color: var(--body); }
  .li.rule :global(.tb-icon) { color: var(--accent); }
  .li.txn small { width: 44px; }
  .muted { color: var(--muted); font-size: 12px; font-weight: 400; }
  p.muted { margin: 0; }
  footer { display: grid; gap: 8px; padding-top: 4px; }
  .acts { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .ghost, .danger { appearance: none; border: 0; font: inherit; font-size: 13px; padding: 8px 12px; border-radius: 10px; cursor: pointer; display: inline-flex; gap: 6px; align-items: center; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); color: var(--body); }
  .danger { background: var(--danger); color: #fff; }
  .note { font-size: 12px; color: var(--ok); }
  .err { font-size: 12px; color: var(--danger); }
  .num { font-variant-numeric: tabular-nums; }
</style>
