<script lang="ts">
  // The lines behind one setup item: each one's date, account, the description as the statement
  // printed it, the amount, and the statement in Documents it came from (opens on a click).
  import { vaultOpen, type Invoke, type LineSource } from "../api";
  import { formatCents } from "../money";
  import type { Snippet } from "svelte";

  let { load, invoke, label, children }: { load: () => Promise<LineSource[]>; invoke?: Invoke; label: string; children?: Snippet } = $props();
  let lines = $state<LineSource[] | null>(null);
  let error = $state("");

  $effect(() => {
    lines = null;
    error = "";
    load()
      .then((r) => (lines = Array.isArray(r) ? r : []))
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });
  async function open(id: number) {
    error = "";
    try {
      await vaultOpen(id, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const kind = (k: string) => (k ? k.charAt(0).toUpperCase() + k.slice(1) : "");
  let accounts = $derived(lines ? [...new Set(lines.map((l) => l.account))] : []);
</script>

<div class="lines" role="region" aria-label={label}>
  {#if children}<div class="acts">{@render children()}</div>{/if}
  {#if lines === null && !error}
    <p class="note">Loading the lines…</p>
  {:else if lines && lines.length === 0}
    <p class="note">No lines found for this item.</p>
  {:else if lines}
    <p class="note">{lines.length} {lines.length === 1 ? "line" : "lines"} in {accounts.join(", ")}.</p>
    <table>
      <thead><tr><th>Date</th><th>Account</th><th>As printed</th><th class="r">Amount</th><th>Statement</th></tr></thead>
      <tbody>
        {#each lines as l (l.id)}
          <tr>
            <td class="day">{l.day}</td>
            <td>{l.account}{#if l.accountKind}<span class="kind">{kind(l.accountKind)}</span>{/if}</td>
            <td class="raw">{l.payee}{#if l.memo}<span class="memo">{l.memo}</span>{/if}</td>
            <td class="r amt">{formatCents(l.cents)}</td>
            <td>
              {#if l.statement}
                <button type="button" class="doc" title={`Open ${l.statement.name}`} onclick={() => open(l.statement!.id)}>{l.statement.name}</button>
              {:else}
                <span class="none">Not in Documents</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>

<style>
  .lines { display: grid; gap: 8px; padding: 4px 2px; }
  .acts { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .note { margin: 0; font-size: 12.5px; color: var(--muted); }
  table { width: 100%; border-collapse: collapse; font-size: 12.5px; }
  th { text-align: left; font-weight: 600; color: var(--muted); padding: 4px 8px; border-bottom: 1px solid var(--line); }
  td { padding: 5px 8px; border-bottom: 1px solid var(--line); vertical-align: top; color: var(--ink); }
  tr:last-child td { border-bottom: 0; }
  .r { text-align: right; }
  .day, .amt { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .raw { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }
  .memo, .kind { display: block; color: var(--muted); font-size: 11.5px; font-family: inherit; }
  .doc { all: unset; cursor: pointer; color: var(--accent-ink, var(--accent)); text-decoration: underline; text-underline-offset: 2px; align-self: center; word-break: break-word; }
  .doc:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .none { color: var(--muted); }
  .err { margin: 0; color: var(--danger); }
</style>
