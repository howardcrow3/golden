<script lang="ts">
  import GoLink from "./GoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { addTransaction, listAccounts, type AccountRow, type Invoke } from "./api";
  import { localToday } from "./localDate";

  let {
    invoke,
    categories = [],
    onadded,
    onclose,
  }: { invoke?: Invoke; categories?: string[]; onadded?: () => void; onclose?: () => void } = $props();

  let accounts = $state<AccountRow[]>([]);
  let account = $state<number | null>(null);
  let day = $state(localToday().toISOString().slice(0, 10));
  let payee = $state("");
  let amount = $state("");
  let direction = $state<"out" | "in">("out");
  let category = $state("");
  let note = $state("");
  let error = $state("");
  let noAccount = $state(false);
  let done = $state("");

  $effect(() => {
    track("accounts");
    listAccounts(invoke)
      .then((a) => {
        accounts = a ?? [];
        if (account === null && accounts.length) account = accounts[0].id;
      })
      .catch(() => (accounts = []));
  });

  /** "12.50", "$1,234" → cents; null when it isn't an amount. */
  function toCents(s: string): number | null {
    const t = s.replace(/[$,\s]/g, "");
    if (!/^\d+(\.\d{1,2})?$/.test(t)) return null;
    return Math.round(parseFloat(t) * 100);
  }

  async function save() {
    error = "";
    done = "";
    const cents = toCents(amount);
    noAccount = account === null;
    if (account === null) return;
    if (!cents) return (error = "Enter an amount, like 12.50.");
    try {
      await addTransaction(account, day, direction === "out" ? -cents : cents, payee, category.trim() || null, note, invoke);
      done = `Added ${payee.trim()}. When the statement or bank line for it arrives, it takes this one over, so it's counted once.`;
      payee = "";
      amount = "";
      note = "";
      onadded?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<section class="add" aria-label="Add a transaction">
  <h3>Add a transaction</h3>
  <p class="hint">For cash, or a payment your bank hasn't shown yet. When the same payment comes in from a statement, a scan or a linked bank, it replaces this entry and keeps your category and note.</p>
  <div class="row">
    <label>Account
      <select bind:value={account} aria-label="Account for the new transaction">
        {#each accounts as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
      </select>
    </label>
    <label>Date <input type="date" bind:value={day} aria-label="Date of the new transaction" /></label>
    <label>Paid to or received from <input bind:value={payee} aria-label="Payee of the new transaction" /></label>
    <label>Amount <input bind:value={amount} inputmode="decimal" aria-label="Amount of the new transaction" placeholder="0.00" /></label>
    <label>Money
      <select bind:value={direction} aria-label="Money out or in">
        <option value="out">out (spent)</option>
        <option value="in">in (received)</option>
      </select>
    </label>
    <label>Category
      <input bind:value={category} list="add-txn-categories" aria-label="Category of the new transaction" placeholder="optional" />
      <datalist id="add-txn-categories">{#each categories as c}<option value={c}></option>{/each}</datalist>
    </label>
    <label>Note <input bind:value={note} aria-label="Note for the new transaction" /></label>
  </div>
  <button type="button" onclick={save}>Add</button>
  <button type="button" class="link" onclick={() => onclose?.()}>Close</button>
  {#if done}<p class="ok" role="status">{done}</p>{/if}
  {#if noAccount}<p class="err" role="alert" data-testid="add-needs-account">Add an account first: <GoLink to="Documents">import a statement</GoLink>, <GoLink to="Banks">link a bank</GoLink> or <GoLink to="Add account">add one by hand</GoLink>.</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  .add { border: 1px solid var(--line); border-radius: 8px; padding: 12px; margin: 8px 0; }
  h3 { margin: 0 0 4px; }
  .hint { color: var(--muted); font-size: 13px; }
  .row { display: flex; gap: 10px; flex-wrap: wrap; margin: 8px 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .err { color: var(--danger); }
</style>
