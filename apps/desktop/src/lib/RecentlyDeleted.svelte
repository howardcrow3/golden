<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { recentlyDeleted, restoreTransaction, type Invoke, type TrashedTxn } from "./api";
  import { formatCents } from "./money";

  /** Lines deleted in the last 30 days, each with Restore. */
  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let rows = $state<TrashedTxn[] | null>(null);
  let error = $state("");

  async function load() {
    try {
      const got = await recentlyDeleted(invoke);
      rows = Array.isArray(got) ? got : [];
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    track("transactions");
    load();
  });

  async function restore(r: TrashedTxn) {
    error = "";
    try {
      await restoreTransaction(r.id, invoke);
      await load();
      onchange?.();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="card" data-testid="recently-deleted">
  <h3>Recently deleted</h3>
  <p class="muted">Deleted lines stay here for 30 days. While they're here, importing the same statement or syncing the bank won't add them back.</p>
  {#if rows && rows.length === 0}<p class="muted">Nothing deleted in the last 30 days.</p>{/if}
  {#if rows && rows.length}
    <table>
      <thead><tr><th>Date</th><th>Payee</th><th>Account</th><th class="num">Amount</th><th>Deleted</th><th></th></tr></thead>
      <tbody>
        {#each rows as r (r.id)}
          <tr>
            <td>{r.day}</td><td>{r.payee}</td><td>{r.account}</td><td class="num">{formatCents(r.cents)}</td><td>{r.deletedAt}</td>
            <td><button type="button" class="link" aria-label={`Restore ${r.payee} on ${r.day}`} onclick={() => restore(r)}>Restore</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .muted { color: var(--muted); font-size: 12.5px; }
  .num { text-align: right; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .error { color: var(--danger, #b00020); }
  table { width: 100%; font-size: 13px; }
</style>
