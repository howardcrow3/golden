<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { planFromBooks, useBooksBusiness, useBooksSpending, type Invoke, type PlanFromBooks } from "./api";
  import { formatCents } from "./money";

  let { invoke, onused }: { invoke?: Invoke; onused?: () => void } = $props();
  let books = $state<PlanFromBooks | null>(null);
  let error = $state("");
  let done = $state("");

  async function load() {
    try {
      books = await planFromBooks(invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("transactions", "household", "tax");
    load();
  });

  const money = (c: number) => formatCents(c, { whole: true });
  // Within 5% of the plan counts as already matching, so it isn't offered.
  const differs = (a: number | null, b: number | null) => a !== null && (b === null || Math.abs(a - b) > Math.max(Math.abs(b) * 0.05, 10_000));

  async function use(what: "spending" | "business") {
    error = "";
    done = "";
    try {
      const cents = what === "spending" ? await useBooksSpending(invoke) : await useBooksBusiness(invoke);
      done = what === "spending" ? `Plan spending is now ${money(cents)} a year.` : `Business income in the plan is now ${money(cents)} a year.`;
      await load();
      onused?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let showSpending = $derived(books ? differs(books.spendingCents, books.planSpendingCents) : false);
  let showBusiness = $derived(books ? books.business && differs(books.businessProfitCents, books.planBusinessCents) : false);
</script>

{#if books && (showSpending || showBusiness || done || error)}
  <section class="card" aria-label="Plan from your statements" data-testid="plan-from-books">
    <h3>Plan from your statements</h3>
    <p class="muted">From {books.monthsWithData} {books.monthsWithData === 1 ? "month" : "months"} of lines between {books.from} and {books.to}, stretched to a year.</p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if done}<p data-testid="plan-from-books-done">{done}</p>{/if}
    {#if showSpending && books.spendingCents !== null}
      <p data-testid="books-spending">
        {books.business ? "Personal spending" : "Spending"} is about <b>{money(books.spendingCents)}</b> a year; the plan uses {money(books.planSpendingCents)}.
        <button type="button" onclick={() => use("spending")}>Use {money(books.spendingCents)}</button>
      </p>
      {#if books.business}<p class="muted">Business costs are left out here, because they already come off the business profit.</p>{/if}
    {/if}
    {#if showBusiness && books.businessProfitCents !== null}
      <p data-testid="books-business">
        Business profit is about <b>{money(books.businessProfitCents)}</b> a year; the plan {books.planBusinessCents === null ? "has no business income" : `uses ${money(books.planBusinessCents)}`}.
        <button type="button" onclick={() => use("business")}>Use {money(Math.max(0, books.businessProfitCents))}</button>
      </p>
    {/if}
  </section>
{/if}

<style>
  .card { margin: 12px 0; }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
  button { margin-left: 8px; }
</style>
