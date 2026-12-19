<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import {
    quarterlyEstimate,
    setPriorYearTax,
    scheduleC,
    scheduleCLines,
    setScheduleCLine,
    type Invoke,
    type LineChoice,
    type QuarterlyEstimate,
    type ScheduleC,
    type TaxOnProfit,
  } from "./api";
  import { formatCents } from "./money";
  import { dollarsToCents } from "./splitMath";
  import { untrack } from "svelte";
  import EstPayments from "./EstPayments.svelte";
  import { Autosave } from "./autosave.svelte";

  let { invoke, year: startYear }: { invoke?: Invoke; year?: number } = $props();
  const thisYear = new Date().getFullYear();
  let year = $state(untrack(() => startYear) ?? thisYear);
  let sc = $state<ScheduleC | null>(null);
  let est = $state<QuarterlyEstimate | null>(null);
  let choices = $state<LineChoice[]>([]);
  let error = $state("");
  let basis = $state<"transactions" | "plan">(readBasis());

  function readBasis(): "transactions" | "plan" {
    try {
      return localStorage.getItem("golden.taxBasis") === "plan" ? "plan" : "transactions";
    } catch {
      return "transactions";
    }
  }
  function pick(b: "transactions" | "plan") {
    basis = b;
    try {
      localStorage.setItem("golden.taxBasis", b);
    } catch {
      /* per-viewer convenience only */
    }
  }

  async function load() {
    error = "";
    try {
      const want = year;
      const [s, q, c] = await Promise.all([scheduleC(want, invoke), quarterlyEstimate(invoke), choices.length ? choices : scheduleCLines(invoke)]);
      if (want !== year) return;
      sc = s;
      est = q;
      choices = c;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("tax", "transactions", "household");
    void year;
    untrack(load);
  });

  let priorTax = $state("");
  let priorAgi = $state("");
  let priorShown = false;
  $effect(() => {
    // Fill the form once from what is saved.
    if (est && !priorShown) {
      priorShown = true;
      if (est.priorYear) {
        priorTax = (est.priorYear.totalTaxCents / 100).toFixed(2);
        priorAgi = (est.priorYear.agiCents / 100).toFixed(2);
      }
    }
  });
  // Last year's return saves as you type, once both figures are in (no Save button).
  const priorSave = new Autosave(async () => {
    if (!priorTax.trim() || !priorAgi.trim()) return false;
    await savePrior();
  });
  async function savePrior(e?: Event) {
    e?.preventDefault();
    const t = dollarsToCents(priorTax.replace(/,/g, ""));
    const a = dollarsToCents(priorAgi.replace(/,/g, ""));
    if (t === null || a === null) {
      error = "Enter last year's total tax and AGI, like 18500.00.";
      return;
    }
    error = "";
    try {
      await setPriorYearTax({ totalTaxCents: t, agiCents: a }, invoke);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
  async function clearPrior() {
    error = "";
    try {
      await setPriorYearTax(null, invoke);
      priorTax = "";
      priorAgi = "";
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function move(category: string, line: string) {
    error = "";
    try {
      await setScheduleCLine(category, line, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let chosen = $derived<TaxOnProfit | null>(est ? (basis === "plan" && est.fromPlan ? est.fromPlan : est.fromTransactions) : null);
  const money = (c: number) => formatCents(c, { whole: true });
  function due(day: string): string {
    const [y, m, d] = day.split("-").map(Number);
    return new Date(y, m - 1, d).toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
  }
</script>

<section class="card" aria-label="Business taxes" data-testid="business-tax">
  <div class="head">
    <h2>Business taxes</h2>
    <label>
      <span class="sr">Tax year</span>
      <select aria-label="Tax year" bind:value={year}>
        <option value={thisYear}>{thisYear}</option>
        <option value={thisYear - 1}>{thisYear - 1}</option>
      </select>
    </label>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}

  {#if est && chosen}
    <div class="estimate" data-testid="quarterly-estimate">
      <h3>Quarterly estimated tax</h3>
      <p class="due" data-testid="next-payment">
        {#if chosen.nextFederalCents + chosen.nextStateCents === 0}
          Payment {est.nextPayment} of 4 is due {due(est.nextDue)}, and what you've paid already covers it.
        {:else}
          Payment {est.nextPayment} of 4 is due {due(est.nextDue)}: about <b>{money(chosen.nextFederalCents + chosen.nextStateCents)}</b>
          ({money(chosen.nextFederalCents)} to the IRS, {money(chosen.nextStateCents)} to your state).
        {/if}
      </p>
      <div class="basis" role="radiogroup" aria-label="Business profit to use">
        <label>
          <input type="radio" name="basis" checked={basis === "transactions" || !est.fromPlan} onchange={() => pick("transactions")} />
          From your business lines: {money(est.fromTransactions.profitCents)} a year
          <span class="muted">({money(est.profitSoFarCents)} so far, over {est.daysCounted} days)</span>
        </label>
        {#if est.fromPlan}
          <label>
            <input type="radio" name="basis" checked={basis === "plan"} onchange={() => pick("plan")} />
            From your plan: {money(est.fromPlan.profitCents)} a year
          </label>
        {/if}
      </div>
      <table>
        <tbody>
          <tr><td>Self-employment tax</td><td class="num">{money(chosen.seTaxCents)}</td></tr>
          <tr><td>Federal income tax on the profit</td><td class="num">{money(chosen.federalCents)}</td></tr>
          <tr><td>State income tax on the profit</td><td class="num">{money(chosen.stateCents)}</td></tr>
          <tr class="total"><td>For the year</td><td class="num" data-testid="estimate-total">{money(chosen.totalCents)}</td></tr>
          {#if est.paidFederalCents + est.paidStateCents > 0}
            <tr><td>Paid so far</td><td class="num">{money(est.paidFederalCents + est.paidStateCents)}</td></tr>
            <tr class="total"><td>Left to pay</td><td class="num" data-testid="estimate-left">{money(chosen.leftCents)}</td></tr>
          {/if}
        </tbody>
      </table>
      <p class="muted" data-testid="federal-basis">
        {#if est.withheldFederalCents === null}
          The IRS part is the tax the business adds on top of {money(est.wagesCents)} of wages in your plan, assuming paychecks cover the rest. Read a paystub for each job to count withholding.
        {:else if chosen.under1000}
          Withholding of {money(est.withheldFederalCents)} leaves under $1,000 owed, so no estimated payment to the IRS is needed.
        {:else if chosen.safeHarborUsed}
          The IRS part uses the safe harbor: {est.safeHarborRate}% of last year's tax, less {money(est.withheldFederalCents)} withheld from pay, which is less than 90% of this year's {money(chosen.householdFederalCents)}.
        {:else}
          The IRS part is 90% of this year's federal tax of {money(chosen.householdFederalCents)}, less {money(est.withheldFederalCents)} withheld from pay{est.priorYear ? ", which is less than the safe harbor from last year's tax" : ""}.
        {/if}
        An estimate, not tax advice{est.stateIsEstimate ? ", and your state's schedule is approximate" : ""}.
      </p>
      <form class="prior" oninput={() => priorSave.schedule()} onsubmit={(e) => { e.preventDefault(); void priorSave.flush(); }} aria-label="Last year's federal return">
        <span>Last year's return:</span>
        <input aria-label="Last year's total tax" placeholder="Total tax (line 24)" bind:value={priorTax} />
        <input aria-label="Last year's AGI" placeholder="AGI (line 11)" bind:value={priorAgi} />
        <span class="muted" data-testid="prior-save-state">{priorSave.state === "saving" ? "Saving…" : priorSave.state === "saved" ? "Saved" : ""}</span>
        {#if est.priorYear}<button type="button" onclick={clearPrior}>Forget</button>{/if}
      </form>
      <EstPayments {invoke} year={est.year} onchange={load} />
    </div>
  {/if}

  {#if sc}
    <h3>Schedule C, {sc.year}</h3>
    {#if sc.grossReceiptsCents === 0 && sc.lines.length === 0}
      <p class="muted" data-testid="schedule-c-empty">No business lines this year yet. Put an account or a line on the <TbGoLink to="Settings > Business">Business side</TbGoLink> to see them here.</p>
    {:else}
      <table data-testid="schedule-c">
        <tbody>
          <tr><td>Line 1</td><td>Gross receipts</td><td class="num">{money(sc.grossReceiptsCents)}</td></tr>
          {#each sc.lines as l (l.line)}
            <tr class="line" data-testid="schedule-c-line">
              <td>Line {l.line}</td>
              <td>{l.label}{l.deductibleCents !== l.cents ? ` (half of ${money(l.cents)})` : ""}</td>
              <td class="num">{money(l.deductibleCents)}</td>
            </tr>
            {#each l.categories as c (c.category)}
              <tr class="cat">
                <td></td>
                <td>
                  {c.category} <span class="muted">{money(c.cents)}</span>
                  <select aria-label={`Schedule C line for ${c.category}`} value={l.line} onchange={(e) => move(c.category, (e.currentTarget as HTMLSelectElement).value)}>
                    {#each choices as o (o.line)}<option value={o.line}>{o.line} {o.label}</option>{/each}
                  </select>
                </td>
                <td></td>
              </tr>
            {/each}
          {/each}
          <tr><td>Line 28</td><td>Total expenses</td><td class="num">{money(sc.expensesCents)}</td></tr>
          <tr class="total"><td>Line 31</td><td>Net profit</td><td class="num" data-testid="net-profit">{money(sc.netProfitCents)}</td></tr>
        </tbody>
      </table>
      <p class="muted">Only Business lines count. Owner draws are transfers, and a split line counts only its business parts.</p>
    {/if}
  {/if}
</section>

<style>
  .card { margin: 12px 0; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  table { width: 100%; border-collapse: collapse; margin: 6px 0; }
  td { padding: 3px 6px; vertical-align: middle; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .total td { font-weight: 600; border-top: 1px solid var(--line); }
  .cat td { font-size: 0.92em; }
  .cat select { margin-left: 6px; }
  .basis { display: flex; flex-direction: column; gap: 4px; margin: 6px 0; }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
  .prior { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; margin: 6px 0; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
</style>
