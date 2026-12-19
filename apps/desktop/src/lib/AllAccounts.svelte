<script lang="ts">
  // All accounts: every account Golden found, where its balance comes from, what each needs,
  // and the statements that brought in nothing, so the person can check them and fix them.
  import { track } from "./dataChanges.svelte";
  import { accountsReview, rereadStatements, vaultOpen, type AccountsReview, type Invoke, type ReviewAccount } from "./api";
  import { formatCents } from "./money";
  import { goTo } from "./goTo";
  import { showAccountLines } from "./txnPrefilter";
  import { kindName, needsFirst, paymentsLine } from "./allAccounts";

  let { invoke }: { invoke?: Invoke } = $props();

  let review = $state<AccountsReview | null>(null);
  let error = $state("");
  let busy = $state(false);
  let note = $state("");

  $effect(() => {
    track("accounts", "transactions", "documents");
    accountsReview(invoke)
      .then((r) => {
        review = r;
        error = "";
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  let rows = $derived(review ? needsFirst(review.accounts) : []);
  let needing = $derived(rows.filter((r) => r.needs).length);

  async function reread() {
    busy = true;
    note = "";
    try {
      const r = await rereadStatements(invoke);
      const made = r.accountsCreated ? `${r.accountsCreated} ${r.accountsCreated === 1 ? "account" : "accounts"} added, ` : "";
      note = `Read ${r.statements} ${r.statements === 1 ? "statement" : "statements"} again: ${made}${r.valuesSet} values set, ${r.linesAdded} new lines.`;
      review = await accountsReview(invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function lines(a: ReviewAccount) {
    showAccountLines(a.name);
    goTo("Transactions");
  }

  function open(id: number) {
    vaultOpen(id, invoke).catch((e) => (error = e instanceof Error ? e.message : String(e)));
  }
</script>

<div class="aa">
  <div class="head">
    <div>
      <h1>All accounts</h1>
      <p class="muted">Every account Golden found, where its balance comes from, and any statement that brought in nothing.</p>
    </div>
    <button type="button" class="primary" disabled={busy} onclick={reread} title="Read every statement Golden holds again and bring in what it shows. Nothing is counted twice.">
      {busy ? "Reading…" : "Read statements again"}
    </button>
  </div>

  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p class="note" role="status">{note}</p>{/if}

  {#if review}
    <div class="sums">
      <div><span class="muted">Accounts</span><b class="num">{rows.length}</b></div>
      <div><span class="muted">What you own</span><b class="num">{formatCents(review.assetsCents, { whole: true })}</b></div>
      <div><span class="muted">What you owe</span><b class="num">{formatCents(review.debtsCents, { whole: true })}</b></div>
      <div><span class="muted">Need a look</span><b class="num" class:warn={needing > 0}>{needing}</b></div>
    </div>

    {#if rows.length === 0}
      <p class="empty">No accounts yet. Add statements on <button type="button" class="link" onclick={() => goTo("Documents")}>Documents</button>, or <button type="button" class="link" onclick={() => goTo("Add account")}>add an account</button>.</p>
    {:else}
      <table class="list" data-testid="all-accounts">
        <thead>
          <tr>
            <th>Account</th>
            <th>Institution</th>
            <th>Type</th>
            <th>Last 4</th>
            <th>Whose</th>
            <th class="r">Balance</th>
            <th>As of</th>
            <th>From</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as a (a.id)}
            <tr class:needs={!!a.needs}>
              <td>
                <button type="button" class="link name" onclick={() => lines(a)} title="See its lines on Transactions">{a.name}</button>
                {#if a.needs}<div class="need" data-testid="needs">{a.needs}</div>{/if}
                {#if a.payments}<div class="muted" data-testid="payments">{paymentsLine(a.payments)}</div>{/if}
              </td>
              <td>{a.institution ?? "—"}</td>
              <td>{kindName(a)}</td>
              <td class="num">{a.last4 ?? "—"}</td>
              <td>{a.owner}</td>
              <td class="r num" class:neg={a.balanceCents < 0}>{a.payments && a.balanceCents === 0 ? "Unknown" : formatCents(a.balanceCents)}</td>
              <td class="num">{a.asOf ?? "—"}</td>
              <td>
                {#if a.source}
                  <button type="button" class="link" onclick={() => open(a.source!.documentId)} title="Open this statement">{a.source.name}</button>
                  {#if a.statements > 1}<span class="muted"> and {a.statements - 1} older</span>{/if}
                {:else}
                  <span class="muted">No statement</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if review.unread.length}
      <h2>Statements that brought in nothing <span class="muted">({review.unread.length})</span></h2>
      {#if review.missingAccounts > 0}
        <p class="muted">{review.missingAccounts} of them show accounts Golden doesn't have yet. Read statements again to bring them in.</p>
      {/if}
      <ul class="unread" data-testid="unread">
        {#each review.unread as u (u.documentId)}
          <li>
            <button type="button" class="link" onclick={() => open(u.documentId)}>{u.name}</button>
            <span class="muted">added {u.added}</span>
            <div>{u.reason}</div>
          </li>
        {/each}
      </ul>
    {/if}
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</div>

<style>
  .aa { display: grid; gap: 16px; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  h1 { margin: 0; }
  h2 { margin: 12px 0 0; font-size: 1.05rem; }
  .sums { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
  .sums > div { background: var(--surface, #fff); border-radius: 12px; padding: 12px 14px; box-shadow: var(--elev-1); display: grid; gap: 4px; }
  .sums b { font-size: 1.3rem; }
  .warn { color: var(--warn, #b26a00); }
  table.list { width: 100%; border-collapse: collapse; background: var(--surface, #fff); border-radius: 12px; overflow: hidden; box-shadow: var(--elev-1); }
  th, td { text-align: left; padding: 9px 12px; vertical-align: top; border-bottom: 1px solid var(--line, rgb(0 0 0 / 6%)); }
  th { font-weight: 600; font-size: 0.85rem; color: var(--muted); }
  .r { text-align: right; }
  .neg { color: var(--danger, #b3261e); }
  tr.needs td:first-child { box-shadow: inset 3px 0 0 var(--warn, #b26a00); }
  .need { font-size: 0.85rem; color: var(--warn, #b26a00); margin-top: 2px; max-width: 42ch; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); cursor: pointer; text-align: left; font: inherit; text-decoration: underline; text-underline-offset: 2px; }
  .name { font-weight: 600; }
  .muted { color: var(--muted); }
  .unread { list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; }
  .unread li { background: var(--surface, #fff); border-radius: 10px; padding: 10px 12px; box-shadow: var(--elev-1); }
  .err { color: var(--danger, #b3261e); }
  .note { color: var(--ok, #2e7d32); }
  .empty { color: var(--muted); }
</style>
