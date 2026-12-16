<script lang="ts">
  import Logo from "./Logo.svelte";
  import { localToday } from "./localDate";
  import { getCancelMarks, getRecurring, setCancelMark, type Invoke, type Recurring } from "./api";
  import { formatCents } from "./money";

  let { invoke, today = localToday() }: { invoke?: Invoke; today?: Date } = $props();
  let rows = $state<Recurring[]>([]);

  const iso = (d: Date) => d.toISOString().slice(0, 10);

  $effect(() => {
    const from = new Date(today);
    from.setFullYear(from.getFullYear() - 1);
    getRecurring(iso(from), iso(today), invoke)
      .then((r) => (rows = r))
      .catch(() => (rows = []));
  });

  let marks = $state<string[]>([]);
  let error = $state("");
  $effect(() => {
    getCancelMarks(invoke)
      .then((m) => (marks = m))
      .catch(() => (marks = []));
  });
  async function mark(payee: string, on: boolean) {
    error = "";
    try {
      marks = await setCancelMark(payee, on, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  let cancelling = $derived(rows.filter((r) => r.typicalCents < 0 && marks.includes(r.payee)));
  let savings = $derived(cancelling.reduce((s, r) => s + -r.yearlyCents, 0));

  let out = $derived(rows.filter((r) => r.typicalCents < 0));
  let yearlyOut = $derived(out.reduce((s, r) => s + -r.yearlyCents, 0));
</script>

{#if rows.length}
  <section class="tb-section" data-testid="recurring">
    <h2>What repeats</h2>
    <p class="muted" data-testid="recurring-total">
      Regular payments add up to <b class="num">{formatCents(yearlyOut, { whole: true })}</b> a year, from the last 12 months of statements.
    </p>
    {#if cancelling.length}
      <p data-testid="recurring-savings">
        Cancelling {cancelling.length === 1 ? "the one you marked" : `the ${cancelling.length} you marked`} would save <b class="num">{formatCents(savings, { whole: true })}</b> a year.
      </p>
    {/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <table>
      <thead><tr><th>Who</th><th>How often</th><th class="r">Amount</th><th class="r">A year</th><th class="r">Next</th><th>To cancel</th></tr></thead>
      <tbody>
        {#each rows as r}
          <tr data-testid="recurring-row">
            <td><span class="who"><Logo name={r.payee} size={24} />{r.payee}</span></td>
            <td>{r.cadence}</td>
            <td class="r num" class:neg={r.typicalCents < 0}>{formatCents(r.typicalCents)}</td>
            <td class="r num">{formatCents(-r.yearlyCents, { whole: true })}</td>
            <td class="r">{r.nextExpected}</td>
            <td>
              {#if r.typicalCents < 0}
                <input type="checkbox" checked={marks.includes(r.payee)} aria-label={`Mark ${r.payee} to cancel`} onchange={(e) => mark(r.payee, e.currentTarget.checked)} />
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/if}

<style>
  .who { display: inline-flex; align-items: center; gap: 10px; }
  section { margin-top: 16px; }
  .muted { color: var(--muted); margin: 0 0 8px; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 6px 0; border-bottom: 1px solid var(--line); text-align: left; font-weight: normal; }
  th { color: var(--muted); font-size: 12px; }
  .r { text-align: right; }
  .err { color: var(--bad); }
  .neg { color: var(--bad); }
</style>
