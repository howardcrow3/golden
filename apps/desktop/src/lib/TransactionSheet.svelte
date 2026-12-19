<script lang="ts">
  import CategoryPick from "./CategoryPick.svelte";
  // One transaction in the side sheet: a new one from "+ Add a transaction", or any row clicked in
  // the list. Everything autosaves. A new one is a draft until it has a payee, an amount and an
  // account. Amount, date, payee and account can be changed on lines entered by hand; lines from a
  // bank or a statement keep the bank's values and only their category, note and tags change.
  import { untrack } from "svelte";
  import TbSheet from "../turtlebox/TbSheet.svelte";
  import { Autosave } from "./autosave.svelte";
  import {
    addTransaction, setCategory, setNoteTags, updateManualTransaction,
    type AccountRow, type Invoke, type TxnRow,
  } from "./api";
  import { lastAccount, parseAmount, rememberAccount } from "./quickAdd";
  import { formatCents } from "./money";
  import { localToday } from "./localDate";

  let {
    invoke,
    row = null,
    accounts = [],
    categories = [],
    onclose,
    onadded,
    ondelete,
  }: {
    invoke?: Invoke;
    /** The line to show, or null for a new one. */
    row?: TxnRow | null;
    accounts?: AccountRow[];
    categories?: string[];
    onclose: () => void;
    onadded?: (id: number) => void;
    ondelete?: (row: TxnRow) => void;
  } = $props();

  // Snapshot the row once: the sheet keeps its own fields while the list reloads behind it.
  const start = untrack(() => row);
  let id = $state<number | null>(start?.id ?? null);
  const editableCore = !start || !!start.byHand;

  let dir = $state<"out" | "in">(start && start.amountCents > 0 ? "in" : "out");
  let amount = $state(start ? (Math.abs(start.amountCents) / 100).toFixed(2) : "");
  let day = $state(start?.day ?? localToday().toISOString().slice(0, 10));
  let payee = $state(start ? (start.merchant ?? start.payee) : "");
  let account = $state<number | null>(start ? untrack(() => accounts.find((a) => a.name === start.account)?.id ?? null) : null);
  let category = $state(start?.category ?? "");
  let note = $state(start?.note ?? "");
  let tags = $state((start?.tags ?? []).join(", "));
  let more = $state(false);

  $effect(() => {
    if (account === null && accounts.length && editableCore) account = lastAccount(accounts.map((a) => a.id));
  });

  const cents = $derived.by(() => {
    const c = parseAmount(amount.replace(/^[+-]/, ""));
    return c === null ? null : dir === "out" ? -Math.abs(c) : Math.abs(c);
  });

  type Snap = { core: string; category: string; extras: string };
  const snap = (): Snap => ({
    core: JSON.stringify([account, day, cents, payee.trim()]),
    category: category.trim(),
    extras: JSON.stringify([note.trim(), tags.trim()]),
  });
  let saved: Snap = start ? snap() : { core: "", category: "", extras: "" };

  async function save(): Promise<boolean> {
    const now = snap();
    if (id === null) {
      if (!payee.trim() || cents === null || account === null) return false;
      id = await addTransaction(account, day, cents, payee.trim(), category.trim() || null, note.trim(), invoke);
      rememberAccount(account);
      if (tags.trim()) await setNoteTags(id, note.trim(), tags.trim(), invoke);
      saved = now;
      onadded?.(id);
      return true;
    }
    if (editableCore && now.core !== saved.core) {
      if (!payee.trim()) throw new Error("Say who it was paid to or received from.");
      if (cents === null) throw new Error("Enter an amount, like 12.50.");
      if (account === null) throw new Error("Choose an account.");
      await updateManualTransaction(id, account, day, cents, payee.trim(), invoke);
      saved = { ...saved, core: now.core };
    }
    if (now.category && now.category !== saved.category) {
      await setCategory(id, now.category, false, invoke);
      saved = { ...saved, category: now.category };
    }
    if (now.extras !== saved.extras) {
      await setNoteTags(id, note.trim(), tags.trim(), invoke);
      saved = { ...saved, extras: now.extras };
    }
    return true;
  }
  const saver = new Autosave(save, { draft: !start });

  async function close() {
    if (saver.pending) await saver.flush();
    onclose();
  }

  const title = $derived(payee.trim() || (id === null ? "New transaction" : "Transaction"));
  const sub = $derived(
    [accounts.find((a) => a.id === account)?.name ?? start?.account, day && new Date(`${day}T12:00:00`).toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" })]
      .filter(Boolean)
      .join(" · "),
  );
</script>

<TbSheet {title} {sub} icon="arrows-left-right" saveState={saver.state} error={saver.error} onretry={() => saver.flush()} onclose={close} testid="txn-sheet">
  {#if editableCore}
    <div class="tb-seg seg" role="group" aria-label="Money out or in">
      <button type="button" aria-pressed={dir === "out"} onclick={() => { dir = "out"; saver.schedule(true); }}>Spent</button>
      <button type="button" aria-pressed={dir === "in"} onclick={() => { dir = "in"; saver.schedule(true); }}>Received</button>
    </div>
    <div class="two">
      <label>Amount <input bind:value={amount} inputmode="decimal" placeholder="0.00" oninput={() => saver.schedule()} data-testid="sheet-amount" /></label>
      <label>Date <input type="date" bind:value={day} onchange={() => saver.schedule(true)} /></label>
    </div>
    <label>{dir === "out" ? "Paid to" : "Received from"} <input bind:value={payee} oninput={() => saver.schedule()} data-testid="sheet-payee" /></label>
    <div class="two">
      <label>Account
        <select bind:value={account} onchange={() => saver.schedule(true)}>
          {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
        </select>
      </label>
      <div class="field"><span>Category</span><CategoryPick value={category} amountCents={dir === "in" ? 1 : -1} names={categories} {invoke} label="Category" testid="sheet-category" onpick={(v) => { category = v; saver.schedule(true); }} /></div>
    </div>
  {:else}
    <div class="fixed" data-testid="sheet-bank-values">
      <span class="amt" class:neg={(start?.amountCents ?? 0) < 0}>{formatCents(start?.amountCents ?? 0)}</span>
      <small>From your bank or statement, so the amount, date and payee stay as the bank has them.</small>
    </div>
    <div class="field"><span>Category</span><CategoryPick value={category} amountCents={start?.amountCents ?? 0} names={categories} {invoke} label="Category" testid="sheet-category" onpick={(v) => { category = v; saver.schedule(true); }} /></div>
  {/if}
  <label>Note <input bind:value={note} oninput={() => saver.schedule()} data-testid="sheet-note" /></label>
  <button type="button" class="more" aria-expanded={more} onclick={() => (more = !more)}>
    <span>Tags{start?.memo ? ", bank text" : ""}</span><span>{more ? "Hide" : "Show"}</span>
  </button>
  {#if more}
    <label>Tags <input bind:value={tags} placeholder="trip, gift" oninput={() => saver.schedule()} /></label>
    {#if start?.memo}<p class="muted small">Bank text: {start.payee} {start.memo}</p>{/if}
  {/if}
  {#if !editableCore || id !== null}<p class="muted small">Split, receipt and business or personal stay in the list row's menu for now.</p>{/if}

  {#snippet footer()}
    {#if id !== null && start && ondelete}
      <button type="button" class="link danger" onclick={() => { ondelete(start); onclose(); }} data-testid="sheet-delete">Delete transaction</button>
    {:else}<span></span>{/if}
    <span>Esc to close</span>
  {/snippet}
</TbSheet>

<style>
  label, .field { display: grid; gap: 4px; font-size: 12px; color: var(--muted); font-weight: 500; }
  .two { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
  .seg { display: flex; }
  .seg button { flex: 1; }
  .fixed { display: grid; gap: 4px; padding: 12px; border-radius: 14px; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); }
  .amt { font-size: 24px; font-weight: 600; color: var(--ink); font-variant-numeric: tabular-nums; }
  .fixed small { color: var(--muted); font-size: 12px; }
  .more { all: unset; display: flex; justify-content: space-between; font-size: 13px; color: var(--muted); padding: 6px 2px; border-top: 1px solid color-mix(in srgb, var(--ink) 8%, transparent); cursor: pointer; }
  .small { font-size: 12px; margin: 0; }
  .danger { color: var(--danger); }
</style>
