<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { transactionHistory, undoHistory, type HistoryEntry, type Invoke } from "./api";

  /** One line's history, newest first, with Undo on changes that can still be put back. */
  let { invoke, id, label, onchange, onclose }: { invoke?: Invoke; id: number; label: string; onchange?: () => void; onclose: () => void } = $props();
  let rows = $state<HistoryEntry[] | null>(null);
  let error = $state("");

  async function load() {
    try {
      const got = await transactionHistory(id, invoke);
      rows = Array.isArray(got) ? got : [];
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    track("transactions");
    load();
  });

  async function undo(e: HistoryEntry) {
    error = "";
    try {
      await undoHistory(e.id, invoke);
      await load();
      onchange?.();
    } catch (err) {
      error = String(err);
    }
  }
</script>

<section class="card history" data-testid="txn-history">
  <h3>History of {label}</h3>
  {#if rows}
    <ol>
      {#each rows as e (e.id)}
        <li>
          <span class="at">{e.at}</span> {e.what} <span class="who">· {e.who}</span>
          {#if e.canUndo} <button type="button" class="link" aria-label={`Undo: ${e.what}`} onclick={() => undo(e)}>Undo</button>{/if}
        </li>
      {/each}
    </ol>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <button type="button" class="link" onclick={onclose}>Close</button>
</section>

<style>
  .history ol { list-style: none; padding: 0; margin: 6px 0; font-size: 13px; }
  .history li { padding: 3px 0; }
  .at, .who { color: var(--muted); font-size: 12px; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .error { color: var(--danger, #b00020); }
</style>
