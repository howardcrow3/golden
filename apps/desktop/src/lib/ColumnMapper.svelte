<script lang="ts">
  import { csvPreview, importFileMapped, type ColumnPick, type CsvPreview, type ImportReport, type Invoke } from "./api";

  let { name, bytes, account, kind, invoke, ondone, oncancel }: {
    name: string; bytes: Uint8Array; account: string; kind: string; invoke?: Invoke;
    ondone?: (r: ImportReport) => void; oncancel?: () => void;
  } = $props();
  let preview = $state<CsvPreview | null>(null);
  let pick = $state<ColumnPick>({ date: null, description: null, amount: null, debit: null, credit: null });
  let split = $state(false);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    const b = bytes;
    (async () => {
      try {
        const p = await csvPreview(b, invoke);
        if (!p || !Array.isArray(p.headers)) return;
        preview = p;
        pick = { ...p.guess };
        split = p.guess.amount === null && (p.guess.debit !== null || p.guess.credit !== null);
      } catch (e) {
        error = String(e);
      }
    })();
  });

  const ROLES: { key: keyof ColumnPick; label: string; when: "always" | "one" | "split" }[] = [
    { key: "date", label: "Date", when: "always" },
    { key: "description", label: "Description", when: "always" },
    { key: "amount", label: "Amount (minus for money out)", when: "one" },
    { key: "debit", label: "Money out", when: "split" },
    { key: "credit", label: "Money in", when: "split" },
  ];

  async function go() {
    error = "";
    busy = true;
    const p: ColumnPick = split ? { ...pick, amount: null } : { ...pick, debit: null, credit: null };
    try {
      ondone?.(await importFileMapped(name, bytes, account, kind, p, invoke));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if preview}
  <section class="card" data-testid="column-mapper" aria-label="Match the columns">
    <h3>Which column is which in {name}?</h3>
    <p class="hint">Golden didn't recognise this file's headings. Pick the columns once and it imports like any other statement; importing it again still adds nothing twice.</p>
    <label class="check"><input type="checkbox" bind:checked={split} /> Money out and money in are in separate columns</label>
    <div class="picks">
      {#each ROLES.filter((r) => r.when === "always" || (r.when === "split") === split) as r}
        <label>{r.label}
          <select value={pick[r.key] ?? ""} onchange={(e) => { const v = e.currentTarget.value; pick[r.key] = v === "" ? null : Number(v); }} aria-label={`Column for ${r.label}`}>
            <option value="">None</option>
            {#each preview.headers as h, i}<option value={i}>{h || `Column ${i + 1}`}</option>{/each}
          </select>
        </label>
      {/each}
    </div>
    <table>
      <thead><tr>{#each preview.headers as h}<th>{h}</th>{/each}</tr></thead>
      <tbody>{#each preview.rows as row}<tr>{#each row as c}<td>{c}</td>{/each}</tr>{/each}</tbody>
    </table>
    <button type="button" onclick={go} disabled={busy}>Import with these columns</button>
    <button type="button" class="link" onclick={() => oncancel?.()}>Cancel</button>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </section>
{:else if error}
  <p class="err" role="alert">{error}</p>
{/if}

<style>
  .picks { display: flex; gap: 12px; flex-wrap: wrap; margin: 8px 0; }
  .picks label { display: flex; flex-direction: column; font-size: 12px; color: var(--muted); }
  table { font-size: 12px; border-collapse: collapse; margin: 8px 0; display: block; overflow-x: auto; }
  th, td { border: 1px solid var(--line); padding: 2px 6px; white-space: nowrap; }
  .hint { color: var(--muted); font-size: 13px; }
  .err { color: var(--bad); }
</style>
