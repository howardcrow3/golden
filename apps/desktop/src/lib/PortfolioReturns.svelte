<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { untrack } from "svelte";
  import { removePortfolioYear, setPortfolioYear, suggestedAdded, yearlyReturns, type Invoke, type ReturnsReport } from "./api";
  import { formatCents, formatPercent, parseDollars } from "./money";

  let { invoke, today = new Date() }: { invoke?: Invoke; today?: Date } = $props();
  let report = $state<ReturnsReport | null>(null);
  let error = $state("");
  let year = $state(untrack(() => String(today.getFullYear() - 1)));
  let start = $state("");
  let end = $state("");
  let added = $state("");

  $effect(() => {
    track("accounts", "transactions");
    yearlyReturns(invoke).then((r) => (report = r && Array.isArray(r.years) ? r : null)).catch(() => (report = null));
  });

  /** Whether the year before is entered, so its end can be this year's start. */
  let carries = $derived(!!report?.years.some((y) => y.year === Number(year) - 1));

  async function fillAdded() {
    error = "";
    try {
      added = (Number(await suggestedAdded(Number(year), invoke)) / 100).toFixed(2);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function save() {
    error = "";
    const e = parseDollars(end);
    const a = added.trim() === "" ? 0 : parseDollars(added);
    const s = start.trim() === "" ? null : parseDollars(start);
    if (e === null || a === null || (start.trim() !== "" && s === null)) {
      error = "Enter amounts as numbers, like 125000.";
      return;
    }
    if (s === null && !carries) {
      error = `Enter what it was worth on January 1, ${year}.`;
      return;
    }
    try {
      report = await setPortfolioYear({ year: Number(year), startCents: s, endCents: e, addedCents: a }, invoke);
      year = String(Number(year) + 1);
      start = "";
      end = "";
      added = "";
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void save();
    } else if (e.key === "Escape") {
      start = end = added = "";
      error = "";
    }
  }

  /** Loads a year into the top row so it can be corrected; Enter saves over it. */
  function edit(y: ReturnsReport["years"][number]) {
    year = String(y.year);
    start = y.startCents === 0 && y.returnRate === null ? "" : (y.startCents / 100).toFixed(2);
    added = (y.addedCents / 100).toFixed(2);
    end = (y.endCents / 100).toFixed(2);
    error = "";
  }

  async function remove(y: number) {
    try {
      report = await removePortfolioYear(y, invoke);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  const pct = (r: number | null) => (r === null ? "—" : formatPercent(r));
</script>

{#if report}
  <div class="returns" data-testid="portfolio-returns">
    <h3>Your yearly return beside the S&amp;P 500</h3>
    <p class="hint">Enter each year's ending value from your year-end statements. Money you added is taken out first, so a deposit isn't counted as growth.</p>
    <table>
      <thead><tr><th>Year</th><th>Start</th><th>Added</th><th>End</th><th>You</th><th>S&amp;P 500</th><th></th></tr></thead>
      <tbody>
        <tr class="blank" data-testid="returns-blank" onkeydown={onKey}>
          <td><input aria-label="Return year" bind:value={year} inputmode="numeric" size="5" /></td>
          <td><input aria-label="Start value" bind:value={start} inputmode="decimal" placeholder={carries ? "Year before's end" : "Jan 1 value"} /></td>
          <td><input aria-label="Money added" bind:value={added} inputmode="decimal" placeholder="0" /></td>
          <td><input aria-label="End value" bind:value={end} inputmode="decimal" placeholder="Dec 31 value" /></td>
          <td colspan="3"><button type="button" class="link" onclick={fillAdded}>Fill added from transfers</button></td>
        </tr>
        {#each report.years as y}
          <tr data-testid="return-row" class="pick" title="Click to change this year" onclick={() => edit(y)}>
            <td>{y.year}</td>
            <td class="num">{y.returnRate === null && y.startCents === 0 ? "—" : formatCents(y.startCents, { whole: true })}</td>
            <td class="num">{formatCents(y.addedCents, { whole: true })}</td>
            <td class="num">{formatCents(y.endCents, { whole: true })}</td>
            <td class="num" class:neg={(y.returnRate ?? 0) < 0}>{pct(y.returnRate)}</td>
            <td class="num" class:neg={(y.sp500Rate ?? 0) < 0} title={y.sp500Rate === null ? `The bundled S&P 500 figures run through ${report.dataThrough}.` : "Total return with dividends"}>{pct(y.sp500Rate)}</td>
            <td><button class="link" aria-label={`Remove ${y.year}`} onclick={(e) => { e.stopPropagation(); remove(y.year); }}>Remove</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="hint">Type a year into the top row and press Enter to add it. Click a year to change it.</p>
    {#if report.yoursTotal !== null && report.sp500Total !== null}
      <p data-testid="returns-total">Over the years with both figures you grew {formatPercent(report.yoursTotal)} and the S&amp;P 500 grew {formatPercent(report.sp500Total)}{report.yoursTotal >= report.sp500Total ? "." : ". A mix with bonds or cash usually trails an all-stock index in good years and falls less in bad ones."}</p>
    {/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .returns { margin-top: 16px; border-top: 1px solid var(--line); padding-top: 12px; }
  h3 { margin: 0 0 4px; font-size: 15px; }
  .hint { color: var(--muted); font-size: 13px; margin: 0 0 8px; }
  .blank input { width: 100%; min-width: 0; box-sizing: border-box; border: none; border-bottom: 1px solid var(--accent, #d4a853); background: transparent; color: inherit; font: inherit; padding: 2px 0; }
  .blank input:focus { outline: none; border-bottom-width: 2px; }
  .blank td { padding-bottom: 6px; }
  .pick { cursor: pointer; }
  .pick:hover { background: var(--raised-2, rgba(127,127,127,.08)); }
  table { border-collapse: collapse; margin: 8px 0; font-size: 14px; }
  th, td { text-align: left; padding: 3px 12px 3px 0; }
  .neg { color: var(--bad); }
  .err { color: var(--danger); }
  .link { background: none; border: none; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; }
</style>
