<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { goTo } from "./goTo";
  import { MONEY, track } from "./dataChanges.svelte";
  import { categoryParents } from "./api";
  import CategoryPick from "./CategoryPick.svelte";
  import { loadParents } from "./categoryTree";
  import { untrack } from "svelte";
  import { localToday } from "./localDate";
  import { businessEnabled, setBusinessEnabled, categoryChoices, deleteTransactions, deleteView, saveView, savedViews, type SavedView, restoreTransaction, exportHouseholdWorkbook, householdStatus, setTxnPrivate, exportTransactions, exportTransactionsXlsx, listAccounts, listTransactions, ownerChoices, setTxnOwner, saveSplit, setCategory, setHidden, setNoteTags, setSplits, setTxnSide, undoCategory, type CategoryUndo, type Invoke, type OwnerChoice, type Side, type SideFilter, type TxnRow, type AccountRow } from "./api";
  import CategorySuggest from "./CategorySuggest.svelte";
  import Rules from "./Rules.svelte";
  import CategoryEditor from "./CategoryEditor.svelte";
  import RecentlyDeleted from "./RecentlyDeleted.svelte";
  import TxnBlankRow from "./TxnBlankRow.svelte";
  import TransactionSheet from "./TransactionSheet.svelte";
  import TxnHistory from "./TxnHistory.svelte";
  import Logo from "./Logo.svelte";
  import MerchantMerge from "./MerchantMerge.svelte";
  import SideSuggest from "./SideSuggest.svelte";
  import SideSwitch from "./SideSwitch.svelte";
  import MoreMenu from "./MoreMenu.svelte";
  import { loadSideView, saveSideView } from "./sideView";
  import { formatCents } from "./money";
  import { splitLeftCents, splitToParts, type SplitDraft } from "./splitMath";
  import { accountGroups, filterByAccounts, filterBySide, filterTxns, groupByCategory, sumTxns } from "./txnFilter";
  import TbList from "../turtlebox/TbList.svelte";
  import TbStatTiles from "../turtlebox/TbStatTiles.svelte";
  import { dayHeading, dayTotal, rangeText, txnTiles } from "./txnTiles";
  import { takeAccountFilter } from "./txnPrefilter";
  import type { Column, Key } from "../turtlebox/tb-list";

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
  // "Have a business?" under the toolbar until the person turns the split on or says no.
  const BIZ_HINT_KEY = "golden.businessHintDismissed";
  let bizHintDismissed = $state(readBizHint());
  let bizChecked = $state(false);
  function readBizHint(): boolean {
    try {
      return localStorage.getItem(BIZ_HINT_KEY) === "1";
    } catch {
      return false;
    }
  }
  function dismissBizHint() {
    bizHintDismissed = true;
    try {
      localStorage.setItem(BIZ_HINT_KEY, "1");
    } catch {
      // shown again next time
    }
  }
  async function turnOnBusiness() {
    try {
      await setBusinessEnabled(true, invoke);
      note = "Business is on: pick a business category (Office expense, Supplies, Advertising…) or a line's Side, and it counts as Business.";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  let sideFilter = $state<SideFilter>(loadSideView());
  /** Account groups (Kids, Rental…) and the one shown; "" shows every account. */
  let groups = $state<Map<string, string[]>>(new Map());
  let accounts = $state<AccountRow[]>([]);
  /** The account filter: "" every account, "g:<group>" one group, "a:<account>" one account. */
  let accountFilter = $state(takeAccountFilter());
  let accountNames = $derived([...new Set([...accounts.map((a) => a.name), ...rows.map((r) => r.account)])].filter(Boolean).sort((a, b) => a.localeCompare(b)));
  let inView = $derived(
    filterByAccounts(
      business ? filterBySide(rows, sideFilter) : rows,
      accountFilter.startsWith("g:") ? (groups.get(accountFilter.slice(2)) ?? []) : accountFilter.startsWith("a:") ? [accountFilter.slice(2)] : null,
    ),
  );
  let inViewIds = $derived(new Set(inView.map((r) => r.id)));
  let parents = $state<Record<string, string>>({});
  $effect(() => {
    track("categories");
    loadParents(() => categoryParents(invoke)).then((p) => (parents = p));
  });
  let shown = $derived(filterTxns(inView, query, parents));
  let totals = $derived(sumTxns(shown));
  /** Lines still waiting for a category; with the filter on, every listed line is one. */
  let todoCount = $derived(onlyTodo ? rows.length : rows.filter((r) => !r.category).length);
  let tiles = $derived(loaded ? txnTiles(shown, todoCount, onlyTodo ? undefined : () => (onlyTodo = true)) : []);
  let view = $state<"list" | "board">("list");
  let showRules = $state(false);
  let showCategories = $state(false);
  let showDeleted = $state(false);
  // The side sheet: a new transaction (row null) or one clicked in the list.
  let sheet = $state<{ row: TxnRow | null; n: number } | null>(null);
  let sheets = 0;
  const openSheet = (row: TxnRow | null) => (sheet = { row, n: ++sheets });
  // A line just added from the blank row flashes for a moment, with Undo in the status line.
  let justAdded = $state<number | null>(null);
  let justTimer: ReturnType<typeof setTimeout> | undefined;
  function added(id: number, payee: string) {
    justAdded = id;
    clearTimeout(justTimer);
    justTimer = setTimeout(() => (justAdded = null), 1800);
    lastDeleted = null;
    addedRow = { id, payee };
    note = `Added ${payee}.`;
    void load();
  }
  let addedRow = $state<{ id: number; payee: string } | null>(null);
  async function undoAdd() {
    if (!addedRow) return;
    try {
      await deleteTransactions([addedRow.id], invoke);
      note = `Removed ${addedRow.payee}.`;
      addedRow = null;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const go = (page: string) => goTo(page);
  const focusBlank = () => document.querySelector<HTMLInputElement>("[data-testid='blank-payee']")?.focus();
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

  let inHousehold = $state(false);
  $effect(() => {
    track("settings");
    householdStatus(invoke)
      .then((s) => (inHousehold = !!s?.folder))
      .catch(() => (inHousehold = false));
  });

  async function togglePrivate(row: TxnRow) {
    note = "";
    try {
      await setTxnPrivate(row.id, !row.private, invoke);
      note = row.private ? "Shared with your partner again." : "Kept private: your partner sees only its date, amount and account.";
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
      if (mine === loads) {
        business = biz;
        bizChecked = true;
      }
      // Mine, yours and ours only matters with two or more people in the household.
      const who = await ownerChoices(invoke).catch(() => [] as OwnerChoice[]);
      if (mine === loads) owners = who;
      const accts = await listAccounts(invoke).catch(() => []);
      if (mine === loads) {
        accounts = Array.isArray(accts) ? accts : [];
        groups = accountGroups(accounts);
      }
    } catch (e) {
      if (mine !== loads) return;
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track(...MONEY, "household", "settings");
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

  // Bulk select lives in the shared list (checkboxes, shift-click ranges, x, Cmd+A); the bar files the whole selection.
  let selected = $state<Set<Key>>(new Set());
  let bulkCategory = $state("");

  async function applyBulk() {
    const v = bulkCategory.trim();
    if (!v || selected.size === 0) return;
    note = "";
    error = "";
    try {
      const ids = [...selected] as number[];
      const done = [];
      for (const id of ids) done.push((await setCategory(id, v, remember, invoke)).undo);
      offerUndo(done, `Filed ${ids.length} ${ids.length === 1 ? "line" : "lines"} under ${v}.`);
      selected = new Set();
      bulkCategory = "";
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
      const ids = [...selected] as number[];
      for (const id of ids) await setTxnSide(id, side, false, invoke);
      note = `Moved ${ids.length} ${ids.length === 1 ? "line" : "lines"} to ${side === "business" ? "Business" : "Personal"}.`;
      selected = new Set();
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
      const moved = r.movedToBusiness ? " and moved to Business" : "";
      offerUndo([r.undo], r.alsoUpdated > 0 ? `Filed under ${r.category}${moved}, and ${r.alsoUpdated} more from the same merchant.` : `Filed under ${r.category}${moved}.`);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const label = (r: TxnRow) => `${r.payee} on ${r.day}`;
  const columns = $derived<Column<TxnRow>[]>([
    { id: "day", label: "Date", kind: "date", width: "92px" },
    { id: "payee", label: "Payee", value: (r) => r.merchant ?? r.payee, cell: payeeCell, nowrap: false },
    { id: "account", label: "Account" },
    { id: "amountCents", label: "Amount", align: "right", format: (c: number) => formatCents(c), cell: amountCell },
    { id: "category", label: "Category", cell: categoryCell },
    { id: "note", label: "Note and tags", sortable: false, cell: extrasCell },
    { id: "split", label: "Split", sortable: false, cell: splitCell },
    ...(couple ? [{ id: "owner", label: "Whose", value: (r: TxnRow) => ownerName(r.owner), cell: ownerCell }] : []),
    ...(business ? [{ id: "side", label: "Side", cell: sideCell }] : []),
  ]);
  function clearFilters() {
    query = "";
    accountFilter = "";
    sideFilter = "all";
    saveSideView(sideFilter);
  }
</script>

{#snippet payeeCell(r: TxnRow)}
  <span class="payee"><Logo name={r.merchant ?? r.payee} size={22} /> <span title={r.merchant ? `Bank text: ${r.payee}` : undefined}>{r.merchant ?? r.payee}</span>{#if r.byHand} <span class="badge" data-testid="by-hand-tag" title="Entered by hand. When the statement or bank line arrives it takes this one over, keeping your category and note.">Entered by hand</span>{/if}{#if r.private} <span class="badge" data-testid="private-tag" title="Your partner sees only its date, amount and account.">Private</span>{/if}{#if r.hidden} <span class="badge" data-testid="hidden-tag" title="Left out of spending, income and budgets. Still in the balance.">Hidden</span>{/if}{#if r.refunded} <span class="badge" title="This purchase and its refund cancel out, so neither counts in spending or income.">Refunded</span>{/if}{#if r.partialRefund} <span class="badge" title="Money back for part of an earlier purchase from this shop. It lowers spending instead of counting as income.">Part refund</span>{/if}{#if business && r.side === "business"} <span class="badge biz" data-testid="business-tag">Business</span>{/if}</span>
{/snippet}
{#snippet blankRow(ids: string[])}
  <TxnBlankRow {ids} {invoke} {rows} categories={choices} {accounts} onadded={added} />
{/snippet}
{#snippet amountCell(r: TxnRow)}<span class="num" class:neg={r.amountCents < 0}>{formatCents(r.amountCents)}</span>{/snippet}
{#snippet categoryCell(r: TxnRow)}
  <CategoryPick variant="cell" value={r.category} amountCents={r.amountCents} names={choices} {invoke} label={`Category for ${label(r)}`} testid="txn-category" onpick={(v) => change(r, v)} />
{/snippet}
{#snippet extrasCell(r: TxnRow)}
  <span class="extras">
    <input class="tb-list-edit" value={r.note ?? ""} placeholder="Note" aria-label={`Note for ${label(r)}`} data-plain onchange={(e) => saveExtras(r, e.currentTarget.value, (r.tags ?? []).join(","))} />
    <input class="tb-list-edit" value={(r.tags ?? []).join(", ")} placeholder="tags" aria-label={`Tags for ${label(r)}`} data-plain onchange={(e) => saveExtras(r, r.note ?? "", e.currentTarget.value)} />
  </span>
{/snippet}
{#snippet splitCell(r: TxnRow)}
  <button type="button" class="link" aria-label={`Split ${label(r)}`} onclick={() => (splitting === r.id ? (splitting = null) : openSplit(r))}>{(r.splits ?? []).length ? `${r.splits.length} ways` : "Split"}</button>
{/snippet}
{#snippet ownerCell(r: TxnRow)}
  <select class="tb-list-edit" aria-label={`Whose is ${label(r)}`} value={r.ownerByHand ? r.owner : ""} onchange={(e) => moveOwner(r, e.currentTarget.value)}>
    <option value="">{r.ownerByHand ? "As its account" : `As its account (${ownerName(r.owner)})`}</option>
    {#each owners as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
  </select>
{/snippet}
{#snippet sideCell(r: TxnRow)}
  <select class="tb-list-edit" aria-label={`Side for ${label(r)}`} value={r.sideByHand ? r.side : ""} onchange={(e) => moveSide(r, e.currentTarget.value as Side | "")}>
    <option value="">{r.sideByHand ? "As its account" : `As its account (${r.side === "business" ? "Business" : "Personal"})`}</option>
    <option value="personal">Personal</option>
    <option value="business">Business</option>
  </select>
{/snippet}
{#snippet actions(r: TxnRow)}
  <span class="tb-list-hover rowacts">
    <button type="button" class="link" aria-label={`${r.hidden ? "Count" : "Hide"} ${label(r)}`} title={r.hidden ? "Count it in spending and income again" : "Leave it out of spending, income and budgets"} onclick={() => toggleHidden(r)}>{r.hidden ? "Count" : "Hide"}</button>
    {#if inHousehold}<button type="button" class="link" aria-label={`${r.private ? "Share" : "Keep private"} ${label(r)}`} title={r.private ? "Let your partner see who, what and why again" : "Your partner sees only the date, amount and account"} onclick={() => togglePrivate(r)}>{r.private ? "Share" : "Keep private"}</button>{/if}
    <button type="button" class="link" aria-label={`History of ${label(r)}`} onclick={() => (historyOf = r)}>History</button>
    <button type="button" class="link" aria-label={`Delete ${label(r)}`} onclick={() => remove(r)}>Delete</button>
  </span>
{/snippet}
{#snippet splitEditor(r: TxnRow)}
  <div data-testid="split-editor">
    {#each drafts as p, i}
      <div class="part">
        <CategoryPick value={p.category} amountCents={r.amountCents} names={choices} {invoke} placeholder="Category" label={`Part ${i + 1} category`} testid="split-category" onpick={(v) => (p.category = v)} />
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
      <button type="button" onclick={() => saveSplitFor(r)}>Apply split</button>
      {#if (r.splits ?? []).length}<button type="button" onclick={() => clearSplit(r)}>Remove split</button>{/if}
      <button type="button" onclick={() => (splitting = null)}>Cancel</button>
    </div>
    {#if splitError}<p class="err" role="alert">{splitError}</p>{/if}
  </div>
{/snippet}

<header class="head">
  <div>
    <h1>Transactions</h1>
    <p class="sub" data-testid="txn-range">{rangeText(fromDay, toDay, rows.length)}</p>
  </div>
  <div class="acts">
    <MoreMenu label="Import">
      <button type="button" role="menuitem" onclick={() => go("Documents")} data-testid="import-statement">Import a statement</button>
      <button type="button" role="menuitem" onclick={() => go("Documents")}>Scan a receipt or bill</button>
      <button type="button" role="menuitem" onclick={() => go("Banks")}>Connect a bank</button>
    </MoreMenu>
    <button type="button" class="primary" onclick={() => openSheet(null)} data-testid="add-transaction">+ Add a transaction</button>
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
      <button type="button" role="menuitem" onclick={() => { viewName = currentView; naming = true; }}>Keep this view…</button>
      {#if currentView}<button type="button" role="menuitem" onclick={removeView}>Delete the view "{currentView}"</button>{/if}
      <hr />
      <button type="button" role="menuitemcheckbox" aria-checked={remember} onclick={() => (remember = !remember)} title="When you change a category, also change other lines from the same merchant, now and later"><span class="tick" aria-hidden="true">{remember ? "✓" : ""}</span>Remember this merchant for next time</button>
    </MoreMenu>
  </div>
</header>

<TbStatTiles {tiles} label="Transactions at a glance" testid="txn-tiles" />

<div class="toolbar">
  <input class="search" type="search" bind:value={query} placeholder="Search payee, category or note  (-word leaves out)" aria-label="Search transactions" />
  <span class="dates">
    <input type="date" bind:value={fromDay} aria-label="From date" />
    <span class="muted" aria-hidden="true">to</span>
    <input type="date" bind:value={toDay} aria-label="To date" />
  </span>
  {#if accountNames.length > 1 || groups.size > 0}
    <select aria-label="Account" bind:value={accountFilter} title="Show one account's lines, or one group's">
      <option value="">All accounts</option>
      {#if groups.size > 0}
        <optgroup label="Groups">
          {#each [...groups.keys()] as g}<option value={`g:${g}`}>{g}</option>{/each}
        </optgroup>
        <optgroup label="Accounts">
          {#each accountNames as a}<option value={`a:${a}`}>{a}</option>{/each}
        </optgroup>
      {:else}
        {#each accountNames as a}<option value={`a:${a}`}>{a}</option>{/each}
      {/if}
    </select>
  {/if}
  {#if views.length > 0}
    <select aria-label="Saved views" value={currentView} onchange={(e) => { const v = views.find((x) => x.name === e.currentTarget.value); if (v) applyView(v); else currentView = ""; }}>
      <option value="">Saved views</option>
      {#each views as v}<option value={v.name}>{v.name}</option>{/each}
    </select>
  {/if}
  <button type="button" class="chip" aria-pressed={onlyTodo} onclick={() => (onlyTodo = !onlyTodo)} title="Show only lines that still need a category">Needs a category{#if loaded}<span class="count" data-testid="todo-count">{todoCount}</span>{/if}</button>
  {#if business}<SideSwitch bind:value={sideFilter} onchange={saveSideView} /><TbGoLink to="Settings > Business">Business accounts</TbGoLink>{/if}
  <span class="grow"></span>
  <div class="tb-seg" role="group" aria-label="View">
    <button type="button" aria-pressed={view === "list"} onclick={() => (view = "list")}>List</button>
    <button type="button" aria-pressed={view === "board"} onclick={() => (view = "board")}>By category</button>
  </div>
</div>
{#if naming}
  <div class="naming">
    <label>Name this view <input bind:value={viewName} aria-label="View name" data-plain /></label>
    <button type="button" class="primary" disabled={!viewName.trim()} onclick={saveCurrentView}>Keep view</button>
    <button type="button" class="link" onclick={() => (naming = false)}>Cancel</button>
  </div>
{/if}

{#if sheet}{#key sheet.n}<TransactionSheet {invoke} row={sheet.row} {accounts} categories={choices} onclose={() => (sheet = null)} onadded={() => void load()} ondelete={(r) => void remove(r)} />{/key}{/if}
{#if showCategories}<CategoryEditor {invoke} onchange={load} />{/if}
{#if historyOf}{#key historyOf.id}<TxnHistory {invoke} id={historyOf.id} label={`${historyOf.merchant ?? historyOf.payee} on ${historyOf.day}`} onchange={load} onclose={() => (historyOf = null)} />{/key}{/if}
{#if showMerchants}<MerchantMerge {invoke} onchange={load} />{/if}
{#if showDeleted}{#key lastDeleted}<RecentlyDeleted {invoke} onchange={load} />{/key}{/if}
{#if showRules}<Rules {invoke} categories={choices} {business} onchange={load} />{/if}
{#if onlyTodo && rows.length > 0}<CategorySuggest {invoke} ondone={load} />{/if}
{#if business}<SideSuggest {invoke} ondone={load} />{/if}

{#if bizChecked && !business && !bizHintDismissed}
  <p class="muted biz-hint" data-testid="business-hint">Have a business? <button type="button" class="link" onclick={turnOnBusiness} data-testid="business-on">Keep business money apart</button> to get business categories (Office expense, Supplies, Advertising…), a Personal or Business side on every line and account, and a Schedule C summary. <button type="button" class="link" onclick={dismissBizHint}>Not now</button></p>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if note}<p role="status">{note}{#if undos.length > 0 && note === undoNote} <button type="button" class="link" onclick={undoLast}>Undo</button>{/if}{#if lastDeleted && note.startsWith("Deleted ")} <button type="button" class="link" onclick={undoDelete}>Undo</button>{/if}{#if addedRow && note === `Added ${addedRow.payee}.`} <button type="button" class="link" onclick={undoAdd} data-testid="undo-add">Undo</button>{/if}</p>{/if}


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
  <TbList
    rows={rows}
    {columns}
    key={(r) => r.id}
    label="Transactions"
    noun={{ one: "line", many: "lines" }}
    search={false}
    bind:query
    match={(r, q) => filterTxns([r], q, parents).length > 0}
    group={{ by: (r) => r.day, label: (d) => dayHeading(d, iso(today)), total: (_d, rs) => dayTotal(rs), totalColumn: "amountCents", sortBy: "day" }}
    filter={(r) => inViewIds.has(r.id)}
    onclearfilters={clearFilters}
    selectable
    bind:selected
    expanded={splitting}
    rowLabel={label}
    rowClass={(r) => [r.hidden ? "is-hidden" : "", r.id === justAdded ? "tb-list-just" : ""].join(" ").trim()}
    onopen={(r) => openSheet(r)}
    newRow={view === "list" ? blankRow : undefined}
    maxHeight="calc(100vh - 230px)"
    {actions}
    expand={splitEditor}>
    {#snippet bulk()}
      <span class="bulk" data-testid="bulk-bar">
        <span class="bulk-cat"><CategoryPick value={bulkCategory} names={choices} {invoke} placeholder="Category for all…" label="Category for selected" testid="bulk-category" onpick={(v) => (bulkCategory = v)} /></span>
        <button type="button" onclick={applyBulk} disabled={!bulkCategory.trim()}>File under this</button>
        {#if business}
          <button type="button" onclick={() => moveSelected("business")}>Move to Business</button>
          <button type="button" onclick={() => moveSelected("personal")}>Move to Personal</button>
        {/if}
      </span>
    {/snippet}
    {#snippet empty()}
      <div class="empty" data-testid="empty">
        {#if onlyTodo}
          <b>Everything in these dates has a category.</b>
          <button type="button" class="link" onclick={() => (onlyTodo = false)}>Show all transactions</button>
        {:else}
          <b>No transactions in these dates.</b>
          <span><TbGoLink to="Documents">Import a statement</TbGoLink>, <TbGoLink to="Banks">connect a bank</TbGoLink>, or <TbGoLink to="add-by-hand" onclick={focusBlank}>type one into the blank row above</TbGoLink>.</span>
        {/if}
      </div>
    {/snippet}
  </TbList>
  {/if}
{/if}

<style>
  .badge { font-size: 11px; color: var(--muted); background: color-mix(in srgb, var(--ink) 6%, transparent); border-radius: 999px; padding: 1px 8px; margin-left: 6px; white-space: nowrap; }
  .badge.biz { color: color-mix(in srgb, var(--s1) 80%, var(--ink)); background: color-mix(in srgb, var(--s1) 14%, transparent); }
  .head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; margin-bottom: 18px; }
  .head h1 { margin: 0 0 4px; }
  .sub { margin: 0; color: var(--muted); }
  .acts { display: flex; gap: 8px; align-items: center; }
  .toolbar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 12px; }
  .toolbar .search { flex: 1 1 260px; min-width: 200px; max-width: 420px; }
  .dates { display: inline-flex; gap: 6px; align-items: center; }
  .grow { flex: 1; }
  .chip { display: inline-flex; align-items: center; gap: 6px; border-radius: var(--r-pill); }
  .chip[aria-pressed="true"] { background: color-mix(in srgb, var(--accent) 18%, var(--raised)); color: var(--ink); }
  .count { font-size: 11px; min-width: 18px; height: 16px; padding: 0 5px; border-radius: var(--r-pill); background: var(--hover); color: var(--body); display: inline-grid; place-items: center; }
  .link { border: 0; background: none; height: auto; padding: 0; color: var(--muted); font-size: 12px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .link:hover { color: var(--ink); }
  .empty .link { font-size: inherit; color: var(--ink); justify-self: center; }
  .tick { width: 12px; display: inline-block; color: var(--ink); }
  .naming { display: flex; gap: 8px; align-items: center; margin-bottom: 8px; }
  .naming label { display: flex; gap: 6px; align-items: center; }
  .summary { margin: 0 0 8px; font-size: 12.5px; }
  .empty { display: grid; gap: 6px; justify-items: center; text-align: center; color: var(--muted); }
  .empty b { color: var(--ink); font-weight: 600; }
  .neg { color: var(--bad); }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
  .part { display: flex; gap: 8px; align-items: center; margin: 4px 0; }
  .part input:not([type="checkbox"]) { max-width: 200px; min-width: 100px; }
  .part :global(.tb-cpick) { max-width: 220px; }
  .extras { display: flex; gap: 4px; min-width: 220px; }
  .extras input { min-width: 0; }
  .payee :global(.tb-logo) { vertical-align: middle; margin-right: 4px; }
  .payee { display: block; max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .num { white-space: nowrap; }
  .rowacts { display: inline-flex; gap: 10px; }
  :global(.tb-list-row.is-hidden td) { color: var(--muted); }
  .bulk { display: inline-flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .bulk-cat { display: inline-block; width: 220px; }
  .tb-seg { margin: 0 0 10px; }
  .board { display: flex; gap: 12px; overflow-x: auto; align-items: flex-start; padding-bottom: 8px; }
  .lane { flex: 0 0 240px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px; display: grid; gap: 6px; }
  .lane header { display: flex; justify-content: space-between; gap: 8px; font-size: 12.5px; }
  .tile { display: grid; grid-template-columns: 1fr auto; gap: 0 8px; padding: 6px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); font-size: 12.5px; }
  .tile small { grid-column: 1 / -1; }
</style>
