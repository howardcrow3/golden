<script lang="ts">
  import { untrack } from "svelte";
  import { localToday } from "./localDate";
  import { businessEnabled, categoryChoices, deleteTransactions, deleteView, saveView, savedViews, type SavedView, restoreTransaction, exportHouseholdWorkbook, exportTransactions, exportTransactionsXlsx, listAccounts, listTransactions, ownerChoices, setTxnOwner, saveSplit, setCategory, setHidden, setNoteTags, setSplits, setTxnSide, undoCategory, type CategoryUndo, type Invoke, type OwnerChoice, type Side, type SideFilter, type TxnRow } from "./api";
  import CategorySuggest from "./CategorySuggest.svelte";
  import Rules from "./Rules.svelte";
  import CategoryEditor from "./CategoryEditor.svelte";
  import RecentlyDeleted from "./RecentlyDeleted.svelte";
  import AddTransaction from "./AddTransaction.svelte";
  import TxnHistory from "./TxnHistory.svelte";
  import MerchantMerge from "./MerchantMerge.svelte";
  import SideSuggest from "./SideSuggest.svelte";
  import SideSwitch from "./SideSwitch.svelte";
  import MoreMenu from "./MoreMenu.svelte";
  import { loadSideView, saveSideView } from "./sideView";
  import { formatCents } from "./money";
  import { splitLeftCents, splitToParts, type SplitDraft } from "./splitMath";
  import { accountGroups, filterByAccounts, filterBySide, filterTxns, groupByCategory, sumTxns } from "./txnFilter";

  let { invoke, today = localToday(), search = "", openView = "" }: { invoke?: Invoke; today?: Date; search?: string; openView?: string } = $props();
  let rows = $state<TxnRow[]>([]);
  let choices = $state<string[]>([]);
  let onlyTodo = $state(false);
  let remember = $state(true);
  let error = $state("");
  let note = $state("");
  let loaded = $state(false);
  // The palette opens this page with a payee to search for (the page is rebuilt for each one).
  let query = $state(untrack(() => search));
  let business = $state(false);
  let sideFilter = $state<SideFilter>(loadSideView());
  /** Account groups (Kids, Rental…) and the one shown; "" shows every account. */
  let groups = $state<Map<string, string[]>>(new Map());
  let groupFilter = $state("");
  let shown = $derived(filterTxns(filterByAccounts(business ? filterBySide(rows, sideFilter) : rows, groupFilter ? (groups.get(groupFilter) ?? []) : null), query));
  let totals = $derived(sumTxns(shown));
  /** Lines still waiting for a category; with the filter on, every listed line is one. */
  let todoCount = $derived(onlyTodo ? rows.length : rows.filter((r) => !r.category).length);
  let view = $state<"list" | "board">("list");
  let showRules = $state(false);
  let showCategories = $state(false);
  let showDeleted = $state(false);
  let showAdd = $state(false);
  let showMerchants = $state(false);
  /** The line whose history is open. */
  let historyOf = $state<TxnRow | null>(null);
  // The last category change, so the status line can offer Undo.
  let undos = $state<CategoryUndo[]>([]);
  let undoNote = $state("");

  function offerUndo(list: (CategoryUndo | undefined)[], text: string) {
    undos = list.filter((u): u is CategoryUndo => !!u);
    undoNote = text;
    note = text;
  }

  async function undoLast() {
    const list = undos;
    undos = [];
    error = "";
    try {
      for (const u of [...list].reverse()) await undoCategory(u, invoke);
      note = "Undone.";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  // The last line deleted, so the status line can offer Undo.
  let lastDeleted = $state<TxnRow | null>(null);
  async function remove(row: TxnRow) {
    note = "";
    error = "";
    try {
      await deleteTransactions([row.id], invoke);
      lastDeleted = row;
      note = `Deleted ${row.payee}. It's in Recently deleted for 30 days.`;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function undoDelete() {
    if (!lastDeleted) return;
    try {
      await restoreTransaction(lastDeleted.id, invoke);
      note = `Restored ${lastDeleted.payee}.`;
      lastDeleted = null;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function toggleHidden(row: TxnRow) {
    note = "";
    try {
      await setHidden(row.id, !row.hidden, invoke);
      note = row.hidden ? "Counted again." : "Hidden from spending, income and budgets. It still counts in the account balance.";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let lanes = $derived(groupByCategory(shown));

  const iso = (d: Date) => d.toISOString().slice(0, 10);
  function lastYear(): string {
    const from = new Date(today);
    from.setUTCFullYear(from.getUTCFullYear() - 1);
    return iso(from);
  }
  // Defaults to the last twelve months; both ends can be changed.
  // svelte-ignore state_referenced_locally
  let fromDay = $state(lastYear());
  // svelte-ignore state_referenced_locally
  let toDay = $state(iso(today));
  const DAY = /^\d{4}-\d{2}-\d{2}$/;
  function range(): [string, string] {
    if (!DAY.test(fromDay) || !DAY.test(toDay)) throw new Error("Pick a start and end date.");
    if (fromDay > toDay) throw new Error("The start date must be on or before the end date.");
    return [fromDay, toDay];
  }

  // Each load gets a number, so an older load that finishes late can't overwrite a newer one.
  let loads = 0;
  async function load() {
    const mine = ++loads;
    try {
      const [from, to] = range();
      const got = await listTransactions(from, to, onlyTodo, invoke);
      if (mine !== loads) return;
      rows = got;
      const cats = await categoryChoices(invoke);
      if (mine !== loads) return;
      choices = cats;
      loaded = true;
      error = "";
      // The business split is optional; if the setting can't be read, show the plain list.
      const biz = await businessEnabled(invoke).catch(() => false);
      if (mine === loads) business = biz;
      // Mine, yours and ours only matters with two or more people in the household.
      const who = await ownerChoices(invoke).catch(() => [] as OwnerChoice[]);
      if (mine === loads) owners = who;
      const accts = await listAccounts(invoke).catch(() => []);
      if (mine === loads) groups = accountGroups(Array.isArray(accts) ? accts : []);
    } catch (e) {
      if (mine !== loads) return;
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    onlyTodo; // reload when the filter or dates change
    fromDay;
    toDay;
    load();
  });

  // Saved views: this search with its filters and dates, under a name.
  let views = $state<SavedView[]>([]);
  let currentView = $state("");
  let naming = $state(false);
  let viewName = $state("");
  function applyView(v: SavedView) {
    currentView = v.name;
    query = v.query;
    onlyTodo = v.onlyUncategorized;
    if (v.side === "personal" || v.side === "business" || v.side === "all") sideFilter = v.side as SideFilter;
    if (v.days) {
      const from = new Date(today);
      from.setUTCDate(from.getUTCDate() - v.days);
      fromDay = iso(from);
      toDay = iso(today);
    } else if (v.from && v.to) {
      fromDay = v.from;
      toDay = v.to;
    }
  }
  $effect(() => {
    savedViews(invoke)
      .then((got) => {
        views = Array.isArray(got) ? got : [];
        const want = untrack(() => openView);
        const v = want && views.find((x) => x.name === want);
        if (v) applyView(v);
      })
      .catch(() => (views = []));
  });
  async function saveCurrentView() {
    error = "";
    try {
      const name = viewName.trim();
      const rolling = toDay === iso(today);
      const days = Math.round((Date.parse(toDay) - Date.parse(fromDay)) / 86_400_000);
      views = await saveView(
        { name, query, onlyUncategorized: onlyTodo, side: sideFilter, ...(rolling ? { days } : { from: fromDay, to: toDay }) },
        invoke,
      );
      currentView = name;
      naming = false;
      note = rolling ? `Saved "${name}": the last ${days} days, kept up to date.` : `Saved "${name}" for ${fromDay} to ${toDay}.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function removeView() {
    if (!currentView) return;
    try {
      views = await deleteView(currentView, invoke);
      note = `Deleted the view "${currentView}".`;
      currentView = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function exportCsv(kind: "csv" | "xlsx" = "csv") {
    note = "";
    try {
      const [from, to] = range();
      // With the Side filter on Business, the file holds only business money, for the accountant.
      const side = business && sideFilter !== "all" ? sideFilter : undefined;
      const path = kind === "xlsx" ? await exportTransactionsXlsx(from, to, invoke, side) : await exportTransactions(from, to, invoke, side);
      note = `Exported to ${path}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let saving = $state(false);
  async function workbook() {
    note = "";
    saving = true;
    try {
      const [from, to] = range();
      const path = await exportHouseholdWorkbook(from, to, invoke);
      if (path) note = `Household workbook saved to ${path}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  // Bulk select: checkbox per row, shift-click for a range, then file the whole selection under one category.
  let selected = $state<Set<number>>(new Set());
  let lastIdx = $state<number | null>(null);
  let bulkCategory = $state("");
  let allShown = $derived(shown.length > 0 && shown.every((r) => selected.has(r.id)));

  function toggle(i: number, on: boolean, range: boolean) {
    const next = new Set(selected);
    const [a, b] = range && lastIdx !== null ? [Math.min(lastIdx, i), Math.max(lastIdx, i)] : [i, i];
    for (let k = a; k <= b; k++) (on ? next.add(shown[k].id) : next.delete(shown[k].id));
    selected = next;
    lastIdx = i;
  }
  function toggleAll(on: boolean) {
    selected = on ? new Set(shown.map((r) => r.id)) : new Set();
    lastIdx = null;
  }
  async function applyBulk() {
    const v = bulkCategory.trim();
    if (!v || selected.size === 0) return;
    note = "";
    error = "";
    try {
      const ids = [...selected];
      const done = [];
      for (const id of ids) done.push((await setCategory(id, v, remember, invoke)).undo);
      offerUndo(done, `Filed ${ids.length} ${ids.length === 1 ? "line" : "lines"} under ${v}.`);
      selected = new Set();
      bulkCategory = "";
      lastIdx = null;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let owners = $state<OwnerChoice[]>([]);
  let couple = $derived(owners.length > 2);
  const ownerName = (id: string | undefined) => owners.find((o) => o.id === id)?.label ?? "Joint";

  // Whose line: "" follows the account's owner again.
  async function moveOwner(row: TxnRow, value: string) {
    note = "";
    error = "";
    try {
      await setTxnOwner(row.id, value || null, invoke);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  // Personal or business: "" follows the account's side again.
  async function moveSide(row: TxnRow, value: Side | "") {
    note = "";
    error = "";
    try {
      const also = await setTxnSide(row.id, value, remember && value !== "", invoke);
      if (value) note = `Moved to ${value === "business" ? "Business" : "Personal"}${also > 0 ? `, and ${also} more from the same merchant` : ""}.`;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function moveSelected(side: Side) {
    if (selected.size === 0) return;
    note = "";
    error = "";
    try {
      const ids = [...selected];
      for (const id of ids) await setTxnSide(id, side, false, invoke);
      note = `Moved ${ids.length} ${ids.length === 1 ? "line" : "lines"} to ${side === "business" ? "Business" : "Personal"}.`;
      selected = new Set();
      lastIdx = null;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  // Split editor: one line at a time.
  let splitting = $state<number | null>(null);
  let drafts = $state<SplitDraft[]>([]);
  let splitError = $state("");
  let rememberSplit = $state(false);
  function openSplit(r: TxnRow) {
    splitting = r.id;
    splitError = "";
    drafts = r.splits.length
      ? r.splits.map((p) => ({ category: p.category, amount: (Math.abs(p.cents) / 100).toFixed(2), side: p.side ?? "" }))
      : [{ category: r.category ?? "", amount: (Math.abs(r.amountCents) / 100).toFixed(2), side: "" }, { category: "", amount: "", side: "" }];
  }
  async function saveSplitFor(r: TxnRow) {
    const res = splitToParts(r.amountCents, drafts);
    if (!res.ok) {
      splitError = res.error;
      return;
    }
    try {
      const also = rememberSplit ? await saveSplit(r.id, res.parts, true, invoke) : (await setSplits(r.id, res.parts, invoke), 0);
      if (rememberSplit) note = `Saved. New lines from ${r.payee} will be split the same way${also > 0 ? `, and ${also} more were split now` : ""}.`;
      splitting = null;
      rememberSplit = false;
      await load();
    } catch (e) {
      splitError = e instanceof Error ? e.message : String(e);
    }
  }
  async function clearSplit(r: TxnRow) {
    try {
      await setSplits(r.id, [], invoke);
      splitting = null;
      await load();
    } catch (e) {
      splitError = e instanceof Error ? e.message : String(e);
    }
  }

  async function saveExtras(row: TxnRow, noteText: string, tagText: string) {
    const tags = tagText.split(",").map((t) => t.trim().toLowerCase()).filter(Boolean);
    if (noteText.trim() === row.note && tags.join(",") === row.tags.join(",")) return;
    error = "";
    try {
      await setNoteTags(row.id, noteText, tagText, invoke);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function change(row: TxnRow, value: string) {
    const v = value.trim();
    if (!v || v === row.category) return;
    note = "";
    try {
      const r = await setCategory(row.id, v, remember, invoke);
      offerUndo([r.undo], r.alsoUpdated > 0 ? `Filed under ${r.category}, and ${r.alsoUpdated} more from the same merchant.` : `Filed under ${r.category}.`);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<header class="head">
  <h1>Transactions</h1>
  <div class="acts">
    <button type="button" class="primary" aria-pressed={showAdd} onclick={() => (showAdd = !showAdd)}>Add a transaction</button>
    <MoreMenu>
      <div class="grp">Export these dates</div>
      <button type="button" role="menuitem" onclick={() => exportCsv()}>Export CSV</button>
      <button type="button" role="menuitem" onclick={() => exportCsv("xlsx")}>Export Excel</button>
      <button type="button" role="menuitem" onclick={workbook} disabled={saving} title="Everything in one formatted Excel file: accounts, transactions, mine/yours/ours, budgets, plan and scenarios. Saved only where you choose.">{saving ? "Saving workbook…" : "Household workbook"}</button>
      <hr />
      <div class="grp">Organize</div>
      <button type="button" role="menuitem" onclick={() => (showRules = !showRules)}>{showRules ? "Close rules" : "Rules"}</button>
      <button type="button" role="menuitem" onclick={() => (showCategories = !showCategories)}>{showCategories ? "Close categories" : "Categories"}</button>
      <button type="button" role="menuitem" onclick={() => (showMerchants = !showMerchants)}>{showMerchants ? "Close look-alike merchants" : "Look-alike merchants"}</button>
      <button type="button" role="menuitem" onclick={() => (showDeleted = !showDeleted)}>{showDeleted ? "Close recently deleted" : "Recently deleted"}</button>
      <hr />
      <button type="button" role="menuitem" onclick={() => { viewName = currentView; naming = true; }}>Save this view…</button>
      {#if currentView}<button type="button" role="menuitem" onclick={removeView}>Delete the view "{currentView}"</button>{/if}
      <hr />
      <button type="button" role="menuitemcheckbox" aria-checked={remember} onclick={() => (remember = !remember)} title="When you change a category, also change other lines from the same merchant, now and later"><span class="tick" aria-hidden="true">{remember ? "✓" : ""}</span>Remember this merchant for next time</button>
    </MoreMenu>
  </div>
</header>

<div class="toolbar">
  <input class="search" type="search" bind:value={query} placeholder="Search payee, category or note  (-word leaves out)" aria-label="Search transactions" />
  <span class="dates">
    <input type="date" bind:value={fromDay} aria-label="From date" />
    <span class="muted" aria-hidden="true">to</span>
    <input type="date" bind:value={toDay} aria-label="To date" />
  </span>
  {#if groups.size > 0}
    <select aria-label="Account group" bind:value={groupFilter}>
      <option value="">All accounts</option>
      {#each [...groups.keys()] as g}<option value={g}>{g}</option>{/each}
    </select>
  {/if}
  {#if views.length > 0}
    <select aria-label="Saved views" value={currentView} onchange={(e) => { const v = views.find((x) => x.name === e.currentTarget.value); if (v) applyView(v); else currentView = ""; }}>
      <option value="">Saved views</option>
      {#each views as v}<option value={v.name}>{v.name}</option>{/each}
    </select>
  {/if}
  <button type="button" class="chip" aria-pressed={onlyTodo} onclick={() => (onlyTodo = !onlyTodo)} title="Show only lines that still need a category">Needs a category{#if loaded}<span class="count" data-testid="todo-count">{todoCount}</span>{/if}</button>
  {#if business}<SideSwitch bind:value={sideFilter} onchange={saveSideView} />{/if}
  <span class="grow"></span>
  <div class="tb-seg" role="group" aria-label="View">
    <button type="button" aria-pressed={view === "list"} onclick={() => (view = "list")}>List</button>
    <button type="button" aria-pressed={view === "board"} onclick={() => (view = "board")}>By category</button>
  </div>
</div>
{#if naming}
  <div class="naming">
    <label>Name this view <input bind:value={viewName} aria-label="View name" data-plain /></label>
    <button type="button" class="primary" disabled={!viewName.trim()} onclick={saveCurrentView}>Save</button>
    <button type="button" class="link" onclick={() => (naming = false)}>Cancel</button>
  </div>
{/if}

{#if showAdd}<AddTransaction {invoke} categories={choices} onadded={load} onclose={() => (showAdd = false)} />{/if}
{#if showCategories}<CategoryEditor {invoke} onchange={load} />{/if}
{#if historyOf}{#key historyOf.id}<TxnHistory {invoke} id={historyOf.id} label={`${historyOf.merchant ?? historyOf.payee} on ${historyOf.day}`} onchange={load} onclose={() => (historyOf = null)} />{/key}{/if}
{#if showMerchants}<MerchantMerge {invoke} onchange={load} />{/if}
{#if showDeleted}{#key lastDeleted}<RecentlyDeleted {invoke} onchange={load} />{/key}{/if}
{#if showRules}<Rules {invoke} categories={choices} {business} onchange={load} />{/if}
{#if onlyTodo && rows.length > 0}<CategorySuggest {invoke} ondone={load} />{/if}
{#if business}<SideSuggest {invoke} ondone={load} />{/if}

{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if note}<p role="status">{note}{#if undos.length > 0 && note === undoNote} <button type="button" class="link" onclick={undoLast}>Undo</button>{/if}{#if lastDeleted && note.startsWith("Deleted ")} <button type="button" class="link" onclick={undoDelete}>Undo</button>{/if}</p>{/if}

<datalist id="categories">{#each choices as c}<option value={c}></option>{/each}</datalist>

{#if rows.length > 0}
  <p class="muted summary" data-testid="shown">{shown.length} of {rows.length} lines · in {formatCents(totals.inCents)} · out {formatCents(totals.outCents)}</p>
{/if}
{#if loaded || rows.length > 0}
  {#if view === "board" && shown.length > 0}
    <div class="board" data-testid="board">
      {#each lanes as lane (lane.category ?? "")}
        <section class="lane" aria-label={lane.category ?? "Needs a category"}>
          <header><b>{lane.category ?? "Needs a category"}</b><span class="muted">{lane.rows.length} · {formatCents(lane.totalCents)}</span></header>
          {#each lane.rows as r (r.id)}
            <div class="tile"><span>{r.payee}</span><span class="num" class:neg={r.amountCents < 0}>{formatCents(r.amountCents)}</span><small class="muted">{r.day}</small></div>
          {/each}
        </section>
      {/each}
    </div>
  {:else}
  {#if selected.size > 0}
    <div class="bulk" role="group" aria-label="Selected transactions" data-testid="bulk-bar">
      <b>{selected.size} selected</b>
      <input list="categories" bind:value={bulkCategory} placeholder="Category for all…" aria-label="Category for selected" data-plain />
      <button type="button" onclick={applyBulk} disabled={!bulkCategory.trim()}>File under this</button>
      {#if business}
        <button type="button" onclick={() => moveSelected("business")}>Move to Business</button>
        <button type="button" onclick={() => moveSelected("personal")}>Move to Personal</button>
      {/if}
      <button type="button" onclick={() => toggleAll(false)}>Clear</button>
    </div>
  {/if}
  <table class="card">
    <thead><tr><th class="sel"><input type="checkbox" aria-label="Select all shown" checked={allShown} onchange={(e) => toggleAll(e.currentTarget.checked)} /></th><th>Date</th><th>Payee</th><th>Account</th><th class="r">Amount</th><th>Category</th><th>Note and tags</th><th>Split</th>{#if couple}<th>Whose</th>{/if}{#if business}<th>Side</th>{/if}</tr></thead>
    <tbody>
      {#if shown.length === 0}
        <tr class="empty-row"><td colspan={8 + (business ? 1 : 0) + (couple ? 1 : 0)}>
          <div class="empty" data-testid="empty">
            {#if rows.length > 0}
              <b>Nothing matches that search.</b>
              <button type="button" class="link" onclick={() => { query = ""; groupFilter = ""; sideFilter = "all"; }}>Clear the search</button>
            {:else if onlyTodo}
              <b>Everything in these dates has a category.</b>
              <button type="button" class="link" onclick={() => (onlyTodo = false)}>Show all transactions</button>
            {:else}
              <b>No transactions in these dates.</b>
              <span>Import a statement, connect a bank, or <button type="button" class="link" onclick={() => (showAdd = true)}>add one by hand</button>.</span>
            {/if}
          </div>
        </td></tr>
      {/if}
      {#each shown as r, i (r.id)}
        <tr class:sel={selected.has(r.id)}>
          <td class="sel"><input type="checkbox" aria-label={`Select ${r.payee} on ${r.day}`} checked={selected.has(r.id)} onclick={(e) => toggle(i, e.currentTarget.checked, e.shiftKey)} /></td>
          <td class="num">{r.day}</td>
          <td><span title={r.merchant ? `Bank text: ${r.payee}` : undefined}>{r.merchant ?? r.payee}</span>{#if r.byHand} <span class="badge" data-testid="by-hand-tag" title="Entered by hand. When the statement or bank line arrives it takes this one over, keeping your category and note.">Entered by hand</span>{/if}{#if r.hidden} <span class="badge" data-testid="hidden-tag" title="Left out of spending, income and budgets. Still in the balance.">Hidden</span>{/if} <button type="button" class="link" aria-label={`${r.hidden ? "Count" : "Hide"} ${r.payee} on ${r.day}`} onclick={() => toggleHidden(r)}>{r.hidden ? "Count" : "Hide"}</button> <button type="button" class="link" aria-label={`Delete ${r.payee} on ${r.day}`} onclick={() => remove(r)}>Delete</button> <button type="button" class="link" aria-label={`History of ${r.payee} on ${r.day}`} onclick={() => (historyOf = r)}>History</button>{#if r.refunded} <span class="badge" title="This purchase and its refund cancel out, so neither counts in spending or income.">Refunded</span>{/if}{#if r.partialRefund} <span class="badge" title="Money back for part of an earlier purchase from this shop. It lowers spending instead of counting as income.">Part refund</span>{/if}{#if business && r.side === "business"} <span class="badge biz" data-testid="business-tag">Business</span>{/if}</td>
          <td class="muted">{r.account}</td>
          <td class="r num" class:neg={r.amountCents < 0}>{formatCents(r.amountCents)}</td>
          <td>
            <input list="categories" value={r.category ?? ""} placeholder="Choose…" aria-label={`Category for ${r.payee} on ${r.day}`} data-plain onchange={(e) => change(r, e.currentTarget.value)} />
          </td>
          <td class="extras">
            <input value={r.note ?? ""} placeholder="Note" aria-label={`Note for ${r.payee} on ${r.day}`} data-plain onchange={(e) => saveExtras(r, e.currentTarget.value, (r.tags ?? []).join(","))} />
            <input value={(r.tags ?? []).join(", ")} placeholder="tags, comma separated" aria-label={`Tags for ${r.payee} on ${r.day}`} data-plain onchange={(e) => saveExtras(r, r.note ?? "", e.currentTarget.value)} />
          </td>
          <td>
            <button type="button" aria-label={`Split ${r.payee} on ${r.day}`} onclick={() => openSplit(r)}>{(r.splits ?? []).length ? `Split ${r.splits.length} ways` : "Split"}</button>
          </td>
          {#if couple}
            <td>
              <select aria-label={`Whose is ${r.payee} on ${r.day}`} value={r.ownerByHand ? r.owner : ""} onchange={(e) => moveOwner(r, e.currentTarget.value)}>
                <option value="">{r.ownerByHand ? "As its account" : `As its account (${ownerName(r.owner)})`}</option>
                {#each owners as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
              </select>
            </td>
          {/if}
          {#if business}
            <td>
              <select aria-label={`Side for ${r.payee} on ${r.day}`} value={r.sideByHand ? r.side : ""} onchange={(e) => moveSide(r, e.currentTarget.value as Side | "")}>
                <option value="">{r.sideByHand ? "As its account" : `As its account (${r.side === "business" ? "Business" : "Personal"})`}</option>
                <option value="personal">Personal</option>
                <option value="business">Business</option>
              </select>
            </td>
          {/if}
        </tr>
        {#if splitting === r.id}
          <tr data-testid="split-editor">
            <td></td>
            <td colspan={7 + (business ? 1 : 0) + (couple ? 1 : 0)}>
              {#each drafts as p, i}
                <div class="part">
                  <input list="categories" bind:value={p.category} placeholder="Category" aria-label={`Part ${i + 1} category`} data-plain />
                  <input bind:value={p.amount} placeholder="0.00" inputmode="decimal" aria-label={`Part ${i + 1} amount`} />
                  {#if business}
                    <select bind:value={p.side} aria-label={`Part ${i + 1} side`}>
                      <option value="">As the line</option>
                      <option value="personal">Personal</option>
                      <option value="business">Business</option>
                    </select>
                  {/if}
                </div>
              {/each}
              <div class="part">
                <button type="button" onclick={() => (drafts = [...drafts, { category: "", amount: "", side: "" }])}>Add a part</button>
                <span class="muted" data-testid="split-left">{formatCents(splitLeftCents(r.amountCents, drafts))} left</span>
                <label class="check"><input type="checkbox" bind:checked={rememberSplit} /> Split {r.payee} this way from now on</label>
                <button type="button" onclick={() => saveSplitFor(r)}>Save split</button>
                {#if (r.splits ?? []).length}<button type="button" onclick={() => clearSplit(r)}>Remove split</button>{/if}
                <button type="button" onclick={() => (splitting = null)}>Cancel</button>
              </div>
              {#if splitError}<p class="err" role="alert">{splitError}</p>{/if}
            </td>
          </tr>
        {/if}
      {/each}
    </tbody>
  </table>
  {/if}
{/if}

<style>
  .badge { font-size: 11px; color: var(--muted); border: 1px solid var(--border, currentColor); border-radius: var(--r-sm); padding: 1px 6px; margin-left: 6px; white-space: nowrap; }
  .badge.biz { color: var(--accent); border-color: var(--accent); }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 14px; }
  .head h1 { margin: 0; }
  .acts { display: flex; gap: 8px; align-items: center; }
  .toolbar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 8px; }
  .toolbar .search { flex: 1 1 260px; min-width: 200px; max-width: 380px; }
  .dates { display: inline-flex; gap: 6px; align-items: center; }
  .grow { flex: 1; }
  .chip { display: inline-flex; align-items: center; gap: 6px; border-radius: var(--r-pill); }
  .chip[aria-pressed="true"] { background: var(--accent-soft); border-color: var(--accent); color: var(--ink); }
  .count { font-size: 11px; min-width: 18px; height: 16px; padding: 0 5px; border-radius: var(--r-pill); background: var(--hover); color: var(--body); display: inline-grid; place-items: center; }
  .link { border: 0; background: none; height: auto; padding: 0; color: var(--muted); font-size: 12px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .link:hover { color: var(--ink); }
  .empty .link { font-size: inherit; color: var(--ink); justify-self: center; }
  .primary { background: var(--ink); color: var(--on-ink); border-color: var(--ink); }
  .primary:hover:not(:disabled), .primary[aria-pressed="true"] { background: var(--ink); color: var(--on-ink); opacity: .88; }
  td.num { white-space: nowrap; }
  .tick { width: 12px; display: inline-block; color: var(--ink); }
  .naming { display: flex; gap: 8px; align-items: center; margin-bottom: 8px; }
  .naming label { display: flex; gap: 6px; align-items: center; }
  .summary { margin: 0 0 8px; font-size: 12.5px; }
  .empty-row td { border-bottom: 0; }
  .empty { display: grid; gap: 6px; justify-items: center; text-align: center; padding: 36px 12px; color: var(--muted); }
  .empty b { color: var(--ink); font-weight: 600; }
  table { width: 100%; border-collapse: collapse; padding: 0; }
  th, td { padding: 8px 10px; border-bottom: 1px solid var(--line); text-align: left; font-weight: normal; }
  th { color: var(--muted); font-size: 12px; }
  .r { text-align: right; }
  .neg { color: var(--bad); }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
  td input:not([type="checkbox"]) { width: 100%; min-width: 150px; }
  .part { display: flex; gap: 8px; align-items: center; margin: 4px 0; }
  .part input:not([type="checkbox"]) { max-width: 200px; min-width: 100px; }
  .extras { display: flex; flex-direction: column; gap: 4px; }
  .sel { width: 28px; padding-right: 0; }
  tr.sel td { background: var(--accent-soft); }
  .bulk { display: flex; gap: 8px; align-items: center; margin: 0 0 8px; padding: 6px 10px; background: var(--accent-soft); border: 1px solid var(--accent); border-radius: var(--r-sm); font-size: 12.5px; color: var(--ink); }
  .bulk input { width: 220px; }
  .tb-seg { margin: 0 0 10px; }
  .board { display: flex; gap: 12px; overflow-x: auto; align-items: flex-start; padding-bottom: 8px; }
  .lane { flex: 0 0 240px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px; display: grid; gap: 6px; }
  .lane header { display: flex; justify-content: space-between; gap: 8px; font-size: 12.5px; }
  .tile { display: grid; grid-template-columns: 1fr auto; gap: 0 8px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); font-size: 12.5px; }
  .tile small { grid-column: 1 / -1; }
</style>
