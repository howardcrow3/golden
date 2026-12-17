<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { untrack } from "svelte";
  import {
    addEstimatedPayment,
    estimatedPayments,
    foundEstimatedPayments,
    removeEstimatedPayment,
    type EstPayment,
    type FoundPayment,
    type Invoke,
    type TaxKind,
  } from "./api";
  import { dollarsToCents } from "./splitMath";
  import { formatCents } from "./money";

  let { invoke, year, onchange }: { invoke?: Invoke; year: number; onchange?: () => void } = $props();
  let paid = $state<EstPayment[]>([]);
  let found = $state<FoundPayment[]>([]);
  let error = $state("");
  let day = $state("");
  let amount = $state("");
  let kind = $state<TaxKind>("federal");

  async function load() {
    try {
      const y = year;
      const [p, f] = await Promise.all([estimatedPayments(y, invoke), foundEstimatedPayments(y, invoke)]);
      if (y !== year) return;
      paid = p;
      found = f;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("tax", "transactions");
    void year;
    untrack(load);
  });

  async function act(f: () => Promise<unknown>) {
    error = "";
    try {
      await f();
      onchange?.();
      return true;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return false;
    }
  }

  async function add(e: Event) {
    e.preventDefault();
    const cents = dollarsToCents(amount);
    if (!day || cents === null || cents <= 0) {
      error = "Enter the date and an amount like 1500.00.";
      return;
    }
    if (await act(() => addEstimatedPayment(year, day, cents, kind, null, invoke))) {
      day = "";
      amount = "";
    }
  }
  const money = (c: number) => formatCents(c);
  const label = (k: TaxKind) => (k === "state" ? "State" : "Federal");
</script>

<div class="payments" data-testid="est-payments">
  <h4>Estimated payments made for {year}</h4>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if paid.length === 0}
    <p class="muted">None recorded yet.</p>
  {:else}
    <ul>
      {#each paid as p (p.id)}
        <li data-testid="est-payment">
          <span>{p.day}</span> <span>{label(p.kind)}</span> <span class="num">{money(p.cents)}</span>
          <button type="button" aria-label={`Remove ${label(p.kind)} payment on ${p.day}`} onclick={() => act(() => removeEstimatedPayment(p.id, invoke))}>Remove</button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if found.length > 0}
    <p class="muted">These look like tax payments in your statements. Counting one files it as Estimated tax, so it stays off Schedule C.</p>
    <ul>
      {#each found as f (f.txnId)}
        <li data-testid="found-payment">
          <span>{f.day}</span> <span>{f.payee}</span> <span class="num">{money(f.cents)}</span>
          <button type="button" aria-label={`Count ${f.payee} on ${f.day}`} onclick={() => act(() => addEstimatedPayment(year, f.day, f.cents, f.kind, f.txnId, invoke))}>Count it ({label(f.kind)})</button>
        </li>
      {/each}
    </ul>
  {/if}
  <form onsubmit={add} aria-label="Add a payment">
    <input type="date" aria-label="Payment date" bind:value={day} />
    <input aria-label="Amount paid" placeholder="1500.00" bind:value={amount} />
    <select aria-label="Paid to" bind:value={kind}>
      <option value="federal">IRS</option>
      <option value="state">State</option>
    </select>
    <button type="submit">Add payment</button>
  </form>
</div>

<style>
  .payments { margin-top: 10px; }
  ul { list-style: none; padding: 0; margin: 4px 0; }
  li { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin: 3px 0; }
  form { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 6px; }
  .num { font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
</style>
