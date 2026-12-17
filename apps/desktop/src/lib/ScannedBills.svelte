<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import Logo from "./Logo.svelte";
  import { linkBill, matchBills, renameBiller, unlinkBill, type Invoke, type ScannedBill } from "./api";
  import { formatCents } from "./money";

  let { invoke, version = 0 }: { invoke?: Invoke; version?: number } = $props();
  let bills = $state<ScannedBill[]>([]);
  let auto = $state(0);
  let error = $state("");
  let fixing = $state<number | null>(null);
  let draft = $state("");
  let note = $state("");

  async function load() {
    try {
      const r = await matchBills(invoke);
      bills = r?.bills ?? [];
      auto = r?.autoLinked ?? 0;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("transactions", "documents");
    version;
    load();
  });

  async function act(fn: () => Promise<unknown>) {
    error = "";
    try {
      await fn();
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const label: Record<string, string> = {
    paid: "Paid",
    suggested: "Needs a look",
    due: "Due",
    overdue: "Overdue",
  };
</script>

{#if bills.length > 0}
  <section class="bills" aria-label="Bills">
    <h3>Bills</h3>
    <p class="hint">
      Bills you scanned or downloaded. A bill is matched to the payment that settled it and never adds spending of its own, so the payment is counted once whichever arrives first.
    </p>
    {#if note}<p class="ok" role="status">{note}</p>{/if}
    {#if auto > 0}<p class="ok" role="status">Matched {auto} {auto === 1 ? "bill" : "bills"} to payments.</p>{/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <ul>
      {#each bills as b (b.documentId)}
        <li data-testid="bill-row">
          <Logo name={b.biller || b.name} size={24} /><strong>{b.biller || b.name}</strong>
          <span class="meta">
            {b.service ? `${b.service} · ` : ""}{b.amountDueCents !== null ? formatCents(b.amountDueCents) : "no amount found"}{b.dueDate ? ` · due ${b.dueDate}` : ""}
          </span>
          <span class="badge {b.status}">{label[b.status] ?? b.status}</span>
          {#if b.kind === "Bill"}
            {#if fixing === b.documentId}
              <span class="fix">
                <!-- Saves on Enter or when the field is left; Escape keeps the old name. -->
                <input bind:value={draft} aria-label="Company name"
                  onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); else if (e.key === "Escape") fixing = null; }}
                  onblur={() => { if (fixing !== b.documentId || !draft.trim()) return void (fixing = null); act(async () => {
                    const n = await renameBiller(b.documentId, draft, invoke);
                    note = `Renamed ${n} ${n === 1 ? "bill" : "bills"}. Later bills from ${draft.trim()} will be named this way too.`;
                    fixing = null;
                  }); }} />
              </span>
            {:else}
              <button type="button" class="link" aria-label={`Fix the name ${b.biller || b.name}`} onclick={() => { fixing = b.documentId; draft = b.biller; note = ""; }}>Fix name</button>
            {/if}
          {/if}
          {#if b.status === "paid" && b.paid}
            <p class="hint">Paid by {b.paid.payee} on {b.paid.day} ({formatCents(b.paid.cents)}).</p>
            <button type="button" onclick={() => act(() => unlinkBill(b.documentId, invoke))}>Not this payment</button>
          {:else if b.status === "suggested"}
            <p class="hint">{b.kind === "Credit card statement" ? "Which payment was for this statement?" : "More than one payment could be this bill. Pick the right one:"}</p>
            {#each b.candidates as c (c.id)}
              <div class="cand">
                {c.payee} · {c.day} · {formatCents(c.cents)}
                <button type="button" onclick={() => act(() => linkBill(b.documentId, c.id, invoke))}>This one</button>
              </div>
            {/each}
          {:else if b.status === "overdue"}
            <p class="hint">No payment found yet, and the due date has passed.</p>
          {:else}
            <p class="hint">No payment yet. It will match when the payment shows up.</p>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .bills { margin-top: 16px; }
  .hint { color: var(--muted); font-size: 13px; }
  ul { list-style: none; padding: 0; }
  li { padding: 8px 0; border-bottom: 1px solid var(--line); }
  li > :global(.tb-logo) { margin-right: 8px; }
  .meta { color: var(--muted); font-size: 12px; margin-left: 8px; }
  .badge { font-size: 11px; padding: 1px 6px; border-radius: 8px; border: 1px solid var(--line); margin-left: 6px; }
  .badge.overdue { color: var(--danger); }
  .cand { font-size: 13px; margin: 4px 0; }
  .link { background: none; border: 0; color: var(--accent); cursor: pointer; }
  .err { color: var(--danger); }
</style>
