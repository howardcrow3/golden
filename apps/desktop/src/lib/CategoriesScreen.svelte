<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  // Categories: income and spending as parent > subcategory groups. Each row shows what came in
  // or went out, a budget bar (red when over) and its budget. Parents add up their
  // subcategories, each dollar once. Drag a row's handle to reorder it, or drop it on a parent
  // to make it a subcategory; type in a blank row to add one.
  import { untrack } from "svelte";
  import PeriodBar from "./PeriodBar.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import CategoryDetails from "./CategoryDetails.svelte";
  import { addCategory, categoryOverview, moveCategory, setBudget, type CategoryNode, type CategoryOverview, type Invoke, type SideFilter } from "./api";
  import { formatCents } from "./money";
  import { applyDrop, barOf, dropAt, flatOrder, iconOf, keyMove, periodLabel, shiftDay, type Drop, type TreeNode } from "./categoryTree";
  import { convertBudget, type Grain } from "./grain";

  type Kind = "income" | "expense";
  let { invoke, today = new Date().toISOString().slice(0, 10), onopen }: { invoke?: Invoke; today?: string; onopen?: (name: string) => void } = $props();
  let grain = $state<Grain>("month");
  let side = $state<SideFilter>("all");
  let business = $state(false);
  let day = $state(untrack(() => today));
  let data = $state<CategoryOverview | null>(null);
  let error = $state("");
  const FOLD_KEY = "golden.categories.closed";
  let closed = $state<Record<string, boolean>>(readClosed());
  let editing = $state("");
  let draft = $state("");
  let adding = $state<Record<string, string>>({});
  // Drag and drop
  let dragging = $state("");
  let dragKind = $state<Kind>("expense");
  let drop = $state<Drop | null>(null);
  let dropOver = $state<{ name: string; where: "before" | "after" | "into"; label: string } | null>(null);
  let dy = $state(0);
  let startY = 0;
  let px = $state(0);
  /** The category whose details panel is open. */
  let open = $state("");
  let py = $state(0);

  function readClosed(): Record<string, boolean> {
    try {
      return { excluded: true, ...JSON.parse(localStorage.getItem(FOLD_KEY) ?? "{}") };
    } catch {
      return { excluded: true };
    }
  }
  function toggle(k: string) {
    closed = { ...closed, [k]: !closed[k] };
    try { localStorage.setItem(FOLD_KEY, JSON.stringify(closed)); } catch { /* ignore */ }
  }

  async function load() {
    try {
      data = await categoryOverview(day, grain, invoke, side);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    track(...MONEY);
    void day; void grain; void side;
    load();
  });

  let ratio = $derived(data && data.budgetCents > 0 ? data.spentCents / data.budgetCents : 0);
  const R = 52;
  const C = 2 * Math.PI * R;
  let over = $derived(data ? data.spentCents - data.budgetCents : 0);
  let overNames = $derived(data ? data.expense.flatMap((n) => [n, ...n.children]).filter((n) => n.budgetCents != null && n.cents > n.budgetCents).map((n) => n.name) : []);

  const treeOf = (nodes: CategoryNode[]): TreeNode[] => nodes.map((n) => ({ name: n.name, children: n.children.map((c) => c.name) }));
  const nodesOf = (k: Kind) => (data ? (k === "income" ? data.income : data.expense) : []);

  function startEdit(n: CategoryNode) {
    if (n.kind !== "expense") return;
    editing = n.name;
    draft = n.budgetCents != null && !n.budgetFromChildren ? (n.budgetCents / 100).toFixed(0) : "";
  }
  async function saveBudget(name: string) {
    if (editing !== name) return;
    const dollars = Number(draft.replace(/[$,\s]/g, "") || "0");
    editing = "";
    if (!Number.isFinite(dollars) || dollars < 0) return;
    // Budgets are kept monthly; what's typed is for the period shown.
    await setBudget(name, convertBudget(Math.round(dollars * 100), grain, "month"), invoke, side).catch((e) => (error = String(e)));
    await load();
  }

  async function add(key: string, kind: Kind, parent: string | null, el: HTMLInputElement) {
    const name = (adding[key] ?? "").trim();
    if (!name) return;
    try {
      await addCategory(name, kind, parent, invoke);
      adding = { ...adding, [key]: "" };
      await load();
      el.focus();
    } catch (e) {
      error = String(e);
    }
  }

  async function commit(kind: Kind, name: string, d: Drop) {
    const next = applyDrop(treeOf(nodesOf(kind)), name, d);
    try {
      await moveCategory(name, d.parent, flatOrder(next), invoke);
    } catch (e) {
      error = String(e);
    }
    await load();
  }

  function grab(e: PointerEvent, kind: Kind, name: string) {
    if (e.button !== 0) return;
    e.preventDefault();
    dragging = name;
    dragKind = kind;
    startY = e.clientY;
    dy = 0;
    px = e.clientX;
    py = e.clientY;
  }
  function moveDrag(e: PointerEvent) {
    if (!dragging) return;
    dy = e.clientY - startY;
    px = e.clientX;
    py = e.clientY;
    const hit = document.elementsFromPoint?.(e.clientX, e.clientY).find((el) => el instanceof HTMLElement && !!el.dataset.row && el.dataset.row !== dragging) as HTMLElement | undefined;
    if (!hit || hit.dataset.kind !== dragKind) {
      drop = null;
      dropOver = null;
      return;
    }
    const r = hit.getBoundingClientRect();
    const f = (e.clientY - r.top) / Math.max(1, r.height);
    const name = hit.dataset.row!;
    drop = dropAt(treeOf(nodesOf(dragKind)), dragging, name, f);
    const where = drop?.parent === name ? "into" : f <= 0.5 ? "before" : "after";
    const label = !drop ? "" : where === "into" ? `into ${name}` : drop.parent ? `into ${drop.parent}, ${where} ${name}` : hit.classList.contains("parent") || hit.classList.contains("kid") ? "out to top level" : `${where} ${name}`;
    dropOver = drop ? { name, where, label } : null;
  }
  async function endDrag() {
    if (!dragging) return;
    const name = dragging, kind = dragKind, d = drop;
    dragging = "";
    drop = null;
    dropOver = null;
    dy = 0;
    if (d) await commit(kind, name, d);
  }
  function onGripKey(e: KeyboardEvent, kind: Kind, name: string) {
    const k = e.key === "ArrowUp" ? "up" : e.key === "ArrowDown" ? "down" : e.key === "ArrowRight" ? "in" : e.key === "ArrowLeft" ? "out" : null;
    if (!k) return;
    e.preventDefault();
    const d = keyMove(treeOf(nodesOf(kind)), name, k);
    if (d) commit(kind, name, d);
  }
  const hint = (name: string) => (dropOver?.name === name ? dropOver.where : "");
</script>

<svelte:window onpointermove={moveDrag} onpointerup={endDrag} onpointercancel={endDrag} />

{#if open && data}
  {@const all = [...data.income, ...data.expense]}
  {@const top = all.find((t) => t.name === open)}
  {@const host = all.find((t) => t.children.some((c) => c.name === open))}
  {@const node = top ?? host?.children.find((c) => c.name === open)}
  {#if node}
    {@const same = node.kind === "income" ? data.income : data.expense}
    <CategoryDetails {invoke} {node} {today} parent={host?.name ?? null}
      parents={same.filter((t) => t.name !== node.name).map((t) => t.name)}
      others={same.flatMap((t) => [t, ...t.children]).map((t) => t.name).filter((x) => x !== node.name && !node.children.some((c) => c.name === x))}
      onclose={() => (open = "")}
      onchanged={(renamed) => { if (renamed) open = renamed; load(); }} />
  {/if}
{/if}

{#if dragging && dy !== 0}
  {@const gi = iconOf(dragging)}
  <div class="drag-ghost" style={`left:${px + 330}px; top:${py}px`} aria-hidden="true">
    <span class="lead sm" style={`--h:${gi.hue}`}><TbIcon name={gi.icon} weight="duotone" /></span>
    <b>{dragging}</b>
    {#if dropOver}<small>{dropOver.label}</small>{/if}
  </div>
{/if}

<header class="top">
  <div>
    <h1>Categories</h1>
    <p class="sub">Drag a handle to reorder, or drop a category on another to make it a subcategory. Parents add up everything inside them, once.</p>
  </div>
  <div class="tools">
    <span class="step" role="group" aria-label="Period">
      <button type="button" class="ghost sq" aria-label="Earlier" onclick={() => (day = shiftDay(day, grain, -1))}><TbIcon name="caret-left" size={14} /></button>
      <b class="when">{data ? periodLabel(data.period) : ""}</b>
      <button type="button" class="ghost sq" aria-label="Later" onclick={() => (day = shiftDay(day, grain, 1))}><TbIcon name="caret-right" size={14} /></button>
    </span>
    <PeriodBar bind:grain bind:side bind:business {invoke} />
  </div>
</header>
{#if error}<p class="tb-error" role="alert">{error}</p>{/if}

{#if data}
  <section class="summary" aria-label="Spent and budget">
    <article class="panel ring-card">
      <div class="fig r"><b class="num">{formatCents(data.spentCents, { whole: true })}</b><span>spent in {periodLabel(data.period)}</span></div>
      <svg viewBox="0 0 128 128" class="ring" role="img" aria-label={data.budgetCents > 0 ? `${Math.round(ratio * 100)}% of budget spent` : "No budget set"}>
        <circle cx="64" cy="64" r={R} class="tr" />
        {#if data.budgetCents > 0}
          <circle cx="64" cy="64" r={R} class="ok" stroke-dasharray={`${Math.min(1, ratio) * C} ${C}`} transform="rotate(-90 64 64)" />
          {#if ratio > 1}<circle cx="64" cy="64" r={R} class="bad" stroke-dasharray={`${Math.min(1, ratio - 1) * C} ${C}`} transform="rotate(-90 64 64)" />{/if}
          <text x="64" y="62" text-anchor="middle" class="pct">{Math.round(ratio * 100)}%</text>
          <text x="64" y="80" text-anchor="middle" class="cap">of budget</text>
        {:else}
          <text x="64" y="70" text-anchor="middle" class="cap">No budget</text>
        {/if}
      </svg>
      <div class="fig"><b class="num">{data.budgetCents > 0 ? formatCents(data.budgetCents, { whole: true }) : "None yet"}</b><span>{data.budgetCents > 0 ? "total budget" : "type one on any row"}</span></div>
    </article>
    {#if data.budgetCents > 0}
      <article class="tile inverse">
        <span class="tb-icon-tile"><TbIcon name={over > 0 ? "warning-circle" : "check-circle"} weight="duotone" /></span>
        <b class="v num">{formatCents(Math.abs(over), { whole: true })} {over > 0 ? "over" : "left"}</b>
        <span class="l">{over > 0 ? "Over budget" : "Under budget"}</span>
        <span class="n">{overNames.length ? `${overNames.slice(0, 2).join(" and ")}${overNames.length > 2 ? ` and ${overNames.length - 2} more` : ""} past budget` : "Every category is within budget"}</span>
      </article>
    {/if}
    <article class="tile">
      <span class="tb-icon-tile" style="--tone: var(--ok)"><TbIcon name="briefcase" weight="duotone" /></span>
      <b class="v num">{formatCents(data.incomeCents, { whole: true })}</b>
      <span class="l">Income</span>
      <span class="n">{data.income.filter((n) => n.cents > 0).map((n) => n.name).slice(0, 3).join(", ") || "Nothing in yet"}</span>
    </article>
  </section>

  {#snippet bar(n: CategoryNode, thin: boolean)}
    {@const b = barOf(n)}
    <span class="track" class:thin class:none={!b && n.kind !== "expense"} aria-hidden="true">{#if b}<i class:over={b.over && n.kind === "expense"} style={`width:${b.fill * 100}%`}></i>{/if}</span>
  {/snippet}

  {#snippet row(n: CategoryNode, kind: Kind, child: boolean, movable: boolean)}
    {@const ic = iconOf(n.name)}
    {@const isParent = !child && n.children.length > 0}
    {@const b = barOf(n)}
    <div class="row" class:kid={child} class:parent={isParent} class:dragging={dragging === n.name} class:drop-before={hint(n.name) === "before"} class:drop-after={hint(n.name) === "after"} class:drop-into={hint(n.name) === "into"}
      data-row={n.name} data-kind={kind}>
      {#if movable}
        <button type="button" class="grip" aria-label={`Move ${n.name}`} title="Drag to move. Arrow keys move it too." onpointerdown={(e) => grab(e, kind, n.name)} onkeydown={(e) => onGripKey(e, kind, n.name)}><TbIcon name="dots-six-vertical" size={15} /></button>
      {:else}<span></span>{/if}
      {#if isParent}
        <button type="button" class="caret" aria-expanded={!closed[`p:${n.name}`]} aria-label={`${closed[`p:${n.name}`] ? "Show" : "Hide"} ${n.name} subcategories`} onclick={() => toggle(`p:${n.name}`)}><TbIcon name={closed[`p:${n.name}`] ? "caret-right" : "caret-down"} size={13} /></button>
      {:else}<span></span>{/if}
      <span class="lead" class:sm={child} style={`--h:${ic.hue}`}><TbIcon name={ic.icon} weight="duotone" /></span>
      <span class="name">
        <button type="button" class="nm" onclick={() => (onopen ? onopen(n.name) : (open = n.name))}>{n.name}</button>
        {#if isParent}<small class="chip" class:over={!!b?.over && kind === "expense"}>{n.children.length}</small>{/if}
        {#if hint(n.name) === "into"}<small class="into-tag">Drop to put {dragging} inside</small>{/if}
      </span>
      <span class="num amt" class:bad={kind === "expense" && !!b?.over}>{formatCents(n.cents, { whole: true })}</span>
      {@render bar(n, child)}
      {#if editing === n.name}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="budget-in num" aria-label={`Budget for ${n.name}`} bind:value={draft} autofocus onkeydown={(e) => { if (e.key === "Enter") saveBudget(n.name); if (e.key === "Escape") editing = ""; }} onblur={() => saveBudget(n.name)} />
      {:else}
        <button type="button" class="num budget" class:derived={n.budgetFromChildren} class:unset={n.budgetCents == null} disabled={kind !== "expense"} title={n.budgetFromChildren ? "The sum of its subcategories' budgets. Type one to cover them all." : kind === "expense" ? "Set a budget" : ""} aria-label={`Budget for ${n.name}`} onclick={() => startEdit(n)}>{n.budgetCents != null ? formatCents(n.budgetCents, { whole: true }) : kind === "expense" ? "Set" : ""}</button>
      {/if}
    </div>
  {/snippet}

  {#snippet blank(key: string, kind: Kind, parent: string | null, label: string)}
    <label class="row blank" class:kid={!!parent}>
      <span></span><span></span>
      <span class="plus" aria-hidden="true"><TbIcon name="plus" size={18} /></span>
      <input class="new" placeholder={label} aria-label={label} value={adding[key] ?? ""}
        oninput={(e) => (adding = { ...adding, [key]: (e.currentTarget as HTMLInputElement).value })}
        onkeydown={(e) => { if (e.key === "Enter") add(key, kind, parent, e.currentTarget as HTMLInputElement); if (e.key === "Escape") adding = { ...adding, [key]: "" }; }} />
    </label>
  {/snippet}

  {#snippet section(key: Kind, title: string, nodes: CategoryNode[], note: string)}
    <button type="button" class="sect open" aria-expanded={!closed[key]} onclick={() => toggle(key)}>
      <TbIcon name={closed[key] ? "caret-right" : "caret-down"} size={13} /><b>{title}</b><span class="muted">{note}</span>
    </button>
    {#if !closed[key]}
      <section class="groups" aria-label={`${title} categories`}>
        {#each nodes.filter((n) => n.children.length > 0) as p (p.name)}
          <article class="panel group">
            {@render row(p, key, false, true)}
            {#if !closed[`p:${p.name}`]}
              <div class="kids">
                {#each p.children as c (c.name)}{@render row(c, key, true, true)}{/each}
                {@render blank(`${key}:${p.name}`, key, p.name, `Add a subcategory to ${p.name}`)}
              </div>
            {/if}
          </article>
        {/each}
        <article class="panel group loose">
          {#each nodes.filter((n) => n.children.length === 0) as n (n.name)}{@render row(n, key, false, true)}{/each}
          {@render blank(key, key, null, key === "income" ? "Add an income category" : "Add a category")}
        </article>
      </section>
    {/if}
  {/snippet}

  {@render section("income", "Income", data.income, `${formatCents(data.incomeCents, { whole: true })} earned`)}
  {@render section("expense", "Spending", data.expense, data.budgetCents > 0 ? `${formatCents(data.spentCents, { whole: true })} of ${formatCents(data.budgetCents, { whole: true })}` : `${formatCents(data.spentCents, { whole: true })} spent`)}

  <button type="button" class="sect" aria-expanded={!closed.excluded} onclick={() => toggle("excluded")}>
    <TbIcon name={closed.excluded ? "caret-right" : "caret-down"} size={13} /><b>Excluded</b><span class="muted">{data.excluded.map((n) => n.name).join(", ")} · not counted in budgets or totals</span>
  </button>
  {#if !closed.excluded}
    <section class="groups" aria-label="Excluded categories">
      <article class="panel group loose">{#each data.excluded as n (n.name)}{@render row(n, n.kind === "income" ? "income" : "expense", false, false)}{/each}</article>
    </section>
  {/if}
{/if}

<style>
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 18px; }
  .top h1 { margin: 0; }
  .sub { color: var(--muted); margin: 4px 0 0; max-width: 560px; font-size: 13px; }
  .tools { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .tools :global(.bar) { margin: 0; }
  .step { display: inline-flex; align-items: center; gap: 10px; }
  .when { min-width: 120px; text-align: center; color: var(--ink); font-size: 14px; }
  .ghost { appearance: none; border: 0; display: inline-grid; place-items: center; height: 34px; border-radius: 12px; color: var(--ink); background: var(--raised); box-shadow: var(--sheen), var(--elev-1); cursor: pointer; }
  .ghost.sq { width: 34px; }
  .panel { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); }
  .summary { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: 16px; margin-bottom: 8px; }
  .ring-card { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 26px; padding: 20px 24px; }
  .fig { display: grid; gap: 3px; } .fig.r { text-align: right; }
  .fig b { font-size: 26px; color: var(--ink); letter-spacing: -0.02em; font-weight: 600; } .fig span { color: var(--muted); font-size: 12.5px; }
  .ring { width: 120px; height: 120px; }
  .ring circle { fill: none; stroke-width: 14; }
  .ring .tr { stroke: var(--sunken); } .ring .ok { stroke: var(--ok); transition: stroke-dasharray 0.5s ease; } .ring .bad { stroke: var(--danger); stroke-linecap: round; }
  .ring .pct { fill: var(--ink); font: 600 20px var(--sans); } .ring .cap { fill: var(--muted); font: 500 10.5px var(--sans); }
  .tile { display: grid; gap: 4px; align-content: start; padding: 18px; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .tile .v { font-size: 24px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; }
  .tile .l { font-size: 13px; color: var(--body); font-weight: 500; } .tile .n { font-size: 12px; color: var(--muted); }
  .tile.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); box-shadow: var(--elev-2); }
  .tile.inverse .v, .tile.inverse .l { color: var(--on-inverse); } .tile.inverse .n { color: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse)); }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .sect { appearance: none; border: 0; font: inherit; width: 100%; text-align: left; cursor: pointer; display: flex; align-items: center; gap: 10px; margin-top: 16px; padding: 14px 20px; border-radius: 16px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); color: var(--muted); }
  .sect b { color: var(--ink); font-size: 14px; }
  .sect.open { background: none; box-shadow: none; padding: 6px 12px; margin: 18px 0 8px; }
  .sect.open b { font-size: 16px; }
  .muted { color: var(--muted); font-size: 12.5px; }
  .groups { display: grid; gap: 12px; }
  .group { padding: 8px 12px; }
  .row { display: grid; grid-template-columns: 22px 18px 36px minmax(160px, 1.3fr) 90px minmax(120px, 2fr) 86px; gap: 12px; align-items: center; padding: 7px 8px; border-radius: 12px; position: relative; transition: background 0.15s, box-shadow 0.15s; }
  .row:hover { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .row.kid > :first-child { grid-column: 2; grid-row: 1; } .row.kid > :nth-child(2) { grid-column: 1; grid-row: 1; }
  .name { display: flex; align-items: center; gap: 8px; min-width: 0; color: var(--body); font-size: 13px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row.parent .name { color: var(--ink); font-size: 14px; font-weight: 650; }
  .row:not(.kid):not(.parent) .name { color: var(--ink); font-weight: 550; }
  .nm { appearance: none; border: 0; background: none; padding: 0; font: inherit; color: inherit; cursor: pointer; text-align: left; }
  .nm:hover { text-decoration: underline; text-underline-offset: 3px; }
  .chip { font-size: 11px; font-weight: 600; padding: 1px 7px; border-radius: 999px; background: var(--ok-soft); color: var(--ok); }
  .chip.over { background: color-mix(in srgb, var(--danger) 16%, transparent); color: var(--danger); }
  .grip, .caret { appearance: none; border: 0; background: none; padding: 0; color: var(--control); display: grid; place-items: center; cursor: grab; }
  .grip { opacity: 0.5; touch-action: none; } .row:hover .grip, .grip:focus-visible { opacity: 1; }
  .caret { cursor: pointer; color: var(--muted); }
  .lead { width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; color: #fff;
    background: linear-gradient(155deg, hsl(var(--h, 40) 55% 62%), hsl(var(--h, 40) 48% 42%)); box-shadow: inset 0 1px 0 rgba(255,255,255,.35), 0 1px 2px rgba(0,0,0,.16), 0 3px 8px -3px hsl(var(--h, 40) 50% 30% / .45); }
  .lead :global(.tb-icon) { width: 55%; height: 55%; --tb-icon-duo: #fff; filter: drop-shadow(0 1px 1px rgba(0,0,0,.2)); }
  .lead.sm { width: 28px; height: 28px; border-radius: 9px; justify-self: center; }
  .amt, .budget { text-align: right; font-size: 13px; }
  .amt { color: var(--ink); font-weight: 500; } .amt.bad { color: var(--danger); }
  .row.parent .amt, .row.parent .budget { font-weight: 700; font-size: 14px; color: var(--ink); }
  .row.parent .amt.bad { color: var(--danger); }
  .budget { appearance: none; border: 0; background: none; font: inherit; color: var(--body); cursor: pointer; padding: 0; line-height: 1.3; align-self: center; }
  .track.none { visibility: hidden; }
  .budget:disabled { cursor: default; } .budget.unset { color: var(--muted); } .budget.derived { font-style: italic; }
  .budget-in { width: 80px; justify-self: end; text-align: right; }
  .track { height: 8px; border-radius: 4px; background: var(--sunken); box-shadow: var(--well); overflow: hidden; } .track.thin { height: 6px; }
  .track i { display: block; height: 100%; border-radius: 4px; background: linear-gradient(90deg, color-mix(in srgb, var(--ok) 75%, #fff), var(--ok)); transition: width 0.4s ease; }
  .track i.over { background: linear-gradient(90deg, color-mix(in srgb, var(--danger) 75%, #fff), var(--danger)); }
  .kids { display: grid; gap: 2px; margin: 2px 0 2px; }
  .row.blank { cursor: text; color: var(--accent); }
  .row.blank:hover { background: color-mix(in srgb, var(--accent) 6%, transparent); box-shadow: none; }
  .plus { display: grid; place-items: center; color: var(--accent); }
  .new { grid-column: 4 / -1; border: 0; background: none; font: inherit; font-size: 13.5px; color: var(--ink); padding: 6px 0; outline: none; }
  .new::placeholder { color: var(--accent); opacity: 0.9; }
  .row.blank:focus-within { background: var(--sunken); box-shadow: var(--well); }
  .row.dragging { opacity: 0.45; background: var(--sunken); box-shadow: var(--well); outline: 1.5px dashed color-mix(in srgb, var(--accent) 55%, transparent); outline-offset: -1.5px; cursor: grabbing; }
  .drag-ghost { position: fixed; z-index: 50; pointer-events: none; transform: translateY(-50%) rotate(-1.5deg); display: flex; align-items: center; gap: 8px; padding: 6px 12px 6px 6px; border-radius: 12px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-3); color: var(--ink); font-size: 13px; white-space: nowrap; }
  .drag-ghost small { color: var(--accent); font-weight: 600; font-size: 11px; }
  .row.dragging .grip { color: var(--accent); opacity: 1; }
  .row.drop-before::before, .row.drop-after::after { content: ""; position: absolute; left: 52px; right: 8px; height: 3px; border-radius: 2px; background: var(--accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 25%, transparent); }
  .row.drop-before::before { top: -2px; } .row.drop-after::after { bottom: -2px; }
  .into-tag { font-size: 11px; font-weight: 600; padding: 2px 8px; border-radius: 999px; background: var(--accent); color: var(--on-accent); }
  .row.drop-into { box-shadow: inset 0 0 0 2px var(--accent), var(--elev-1); background: color-mix(in srgb, var(--accent) 10%, var(--raised-2)); }
  @media (max-width: 900px) { .summary { grid-template-columns: 1fr; } }
</style>
