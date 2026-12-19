<script lang="ts">
  import CategoryPick from "./CategoryPick.svelte";
  // The blank row at the top of Transactions: type a payee and an amount, press Enter, and the
  // line is added with a fresh blank row ready. One <td> per column so it lines up with the list.
  // Details (split, receipt, tags) come after: click the added row to open its sheet.
  import { addTransaction, type AccountRow, type Invoke, type TxnRow } from "./api";
  import { localToday } from "./localDate";
  import { canAdd, lastAccount, parseAmount, payeeSuggestions, rememberAccount, type PayeeSuggestion } from "./quickAdd";
  import { formatCents } from "./money";

  let {
    ids,
    invoke,
    rows = [],
    categories = [],
    accounts = [],
    onadded,
  }: {
    /** The list's column ids, in order: one cell each. */
    ids: string[];
    invoke?: Invoke;
    /** Lines already in the list, for payee suggestions. */
    rows?: TxnRow[];
    categories?: string[];
    accounts?: AccountRow[];
    onadded?: (id: number, payee: string) => void;
  } = $props();

  const today = () => localToday().toISOString().slice(0, 10);
  let day = $state(today());
  let payee = $state("");
  let amount = $state("");
  let category = $state("");
  let note = $state("");
  let account = $state<number | null>(null);
  let error = $state("");
  let busy = $state(false);
  let payeeEl = $state<HTMLInputElement | null>(null);

  // Default to the account used last, once accounts arrive.
  $effect(() => {
    const list = accounts.map((a) => a.id);
    if (account === null || !list.includes(account)) account = lastAccount(list);
  });

  let pick = $state(0);
  let showSugg = $state(false);
  const sugg = $derived(showSugg ? payeeSuggestions(rows, payee) : []);

  function choose(s: PayeeSuggestion) {
    payee = s.payee;
    if (!category.trim() && s.category) category = s.category;
    if (!amount.trim()) amount = (Math.abs(s.typicalCents) / 100).toFixed(2).replace(/\.00$/, "");
    if (!amount.startsWith("+") && s.typicalCents > 0) amount = `+${amount}`;
    showSugg = false;
  }

  function clear() {
    day = today();
    payee = "";
    amount = "";
    category = "";
    note = "";
    error = "";
    showSugg = false;
  }

  async function add() {
    error = "";
    if (account === null) return (error = "Add an account first, with Import at the top.");
    const cents = parseAmount(amount);
    if (!payee.trim()) return (error = "Type who it was paid to.");
    if (cents === null) return (error = "Type an amount, like 12.50 (+ for money in).");
    busy = true;
    try {
      const id = await addTransaction(account, day, cents, payee.trim(), category.trim() || null, note.trim(), invoke);
      rememberAccount(account);
      const p = payee.trim();
      clear();
      onadded?.(id, p);
      payeeEl?.focus();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (showSugg && sugg.length) showSugg = false;
      else clear();
      return;
    }
    if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      e.stopPropagation();
      if (showSugg && sugg[pick] && e.currentTarget === payeeEl) {
        choose(sugg[pick]);
        if (!canAdd({ payee, amount, account })) return;
      }
      void add();
    }
  }
  function payeeKey(e: KeyboardEvent) {
    if (showSugg && sugg.length && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      pick = (pick + (e.key === "ArrowDown" ? 1 : sugg.length - 1)) % sugg.length;
      return;
    }
    onKey(e);
  }

  // "N" anywhere on the screen (not while typing) starts a new line.
  $effect(() => {
    const go = (e: KeyboardEvent) => {
      if (e.key !== "n" || e.metaKey || e.ctrlKey || e.altKey) return;
      const t = e.target as HTMLElement | null;
      if (t?.closest("input,textarea,select,[contenteditable='true']")) return;
      e.preventDefault();
      payeeEl?.focus();
    };
    window.addEventListener("keydown", go);
    return () => window.removeEventListener("keydown", go);
  });
</script>

{#each ids as id (id)}
  {#if id === "day"}
    <td><input class="tb-list-new-in" type="date" bind:value={day} aria-label="Date of the new transaction" onkeydown={onKey} data-plain /></td>
  {:else if id === "payee"}
    <td class="bp">
      <span class="bpw">
        <span class="slot" aria-hidden="true">+</span>
        <input
          bind:this={payeeEl}
          class="tb-list-new-in"
          bind:value={payee}
          placeholder="New transaction: type a payee"
          aria-label="Payee of the new transaction"
          aria-autocomplete="list"
          aria-expanded={sugg.length > 0}
          autocomplete="off"
          data-plain
          data-testid="blank-payee"
          oninput={() => { showSugg = true; pick = 0; }}
          onblur={() => setTimeout(() => (showSugg = false), 120)}
          onkeydown={payeeKey} />
      </span>
      {#if sugg.length}
        <div class="sugg" role="listbox" aria-label="Payees you've used">
          {#each sugg as s, i (s.payee)}
            <button type="button" role="option" aria-selected={i === pick} class:on={i === pick} onmousedown={(e) => { e.preventDefault(); choose(s); }}>
              <span>{s.payee}</span><small>{s.category ? `${s.category} · ` : ""}usually {formatCents(Math.abs(s.typicalCents))}</small>
            </button>
          {/each}
        </div>
      {/if}
      {#if error}<span class="err" role="alert" data-testid="blank-error">{error}</span>{/if}
    </td>
  {:else if id === "account"}
    <td>
      <select class="tb-list-new-in" bind:value={account} aria-label="Account for the new transaction" onkeydown={onKey}>
        {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
      </select>
    </td>
  {:else if id === "amountCents"}
    <td class="tb-list-r"><input class="tb-list-new-in" bind:value={amount} inputmode="decimal" placeholder="0.00" aria-label="Amount of the new transaction (+ for money in)" onkeydown={onKey} data-plain data-testid="blank-amount" /></td>
  {:else if id === "category"}
    <td><CategoryPick variant="cell" value={category} amountCents={parseAmount(amount) ?? 0} names={categories} {invoke} placeholder="Category" label="Category of the new transaction" testid="new-txn-category" onpick={(v) => (category = v)} /></td>
  {:else if id === "note"}
    <td><input class="tb-list-new-in" bind:value={note} placeholder="Note" aria-label="Note for the new transaction" onkeydown={onKey} data-plain /></td>
  {:else}
    <td>{#if id === "split" && busy}<span class="muted">Adding…</span>{/if}</td>
  {/if}
{/each}

<style>
  .bp { position: relative; }
  .bpw { display: flex; align-items: center; gap: 8px; }
  .slot { flex: none; width: 22px; height: 22px; border-radius: 7px; display: grid; place-items: center; font-size: 13px; color: var(--muted); background: var(--sunken); box-shadow: var(--well); }
  .sugg { position: absolute; z-index: 20; top: calc(100% - 2px); left: 30px; width: min(340px, 90vw); display: grid; padding: 6px; border-radius: 14px; background: var(--raised-2, var(--surface)); box-shadow: var(--sheen), var(--elev-3); }
  .sugg button { all: unset; box-sizing: border-box; display: flex; justify-content: space-between; gap: 10px; padding: 8px 10px; border-radius: 10px; color: var(--ink); cursor: pointer; font-size: 13px; }
  .sugg button.on, .sugg button:hover { background: var(--accent-soft); }
  .sugg small { color: var(--muted); white-space: nowrap; }
  .err { display: block; font-size: 12px; color: var(--danger); margin-top: 4px; }
</style>
