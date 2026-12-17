<script lang="ts">
  // The mortgage form, in Add a debt (accountId null: an Add mortgage button) and on Loans for a
  // mortgage already there (it saves as you type). The basic part is what a fixed-rate mortgage
  // needs: how it started, the rate, what is owed, the payment split into principal and interest
  // and escrow, and the home. Advanced adds PMI, an adjustable rate, extra payments and the tax
  // deduction. Any three of owed, rate, payment and months left give the fourth, and the
  // original amount, first payment and term give the rest, so blanks are worked out.
  import { addMortgage, getMortgageDetails, getMortgageHomes, previewMortgage, readMortgageStatement, setMortgage, type Invoke, type MortgageSummary } from "./api";
  import { TERM_CHOICES, blankFields, fieldsFrom, monthName, parseFields, type MortgageFields } from "./mortgageFields";
  import { formatCents } from "./money";
  import { monthsText } from "./addTiles";

  let {
    invoke,
    accountId = null,
    owedCents = null,
    name = "",
    onadded,
  }: { invoke?: Invoke; accountId?: number | null; owedCents?: number | null; name?: string; onadded?: (message: string) => void } = $props();

  let f = $state<MortgageFields>(blankFields());
  let homes = $state<[number, string, number][]>([]);
  let summary = $state<MortgageSummary | null>(null);
  let advanced = $state(false);
  let error = $state("");
  let status = $state("");
  let busy = $state(false);
  let ready = $state(false);
  // svelte-ignore state_referenced_locally
  const editing = accountId != null;
  let fileInput = $state<HTMLInputElement | null>(null);
  let reading = $state(false);
  let filled = $state("");
  let fillNotes = $state<string[]>([]);

  /** Fill the form from a statement: the person checks the numbers; nothing is saved until then. */
  async function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = "";
    filled = "";
    fillNotes = [];
    reading = true;
    try {
      const fill = await readMortgageStatement(new Uint8Array(await file.arrayBuffer()), invoke);
      const next = fieldsFrom(fill.details, fill.owedCents, f.name.trim() || fill.name);
      next.home = f.home;
      next.homeValue = f.homeValue;
      if (!fill.details.homePriceCents) next.homePrice = f.homePrice;
      f = next;
      if (fill.details.arm || fill.details.pmiCents) advanced = true;
      filled = fill.found.join(", ");
      fillNotes = fill.notes;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      reading = false;
    }
  }

  // Load the homes, and the saved details when editing.
  $effect(() => {
    (async () => {
      try {
        homes = await getMortgageHomes(invoke);
        if (editing) {
          const d = await getMortgageDetails(accountId!, invoke);
          f = fieldsFrom(d, owedCents, name);
          advanced = d.pmiCents > 0 || d.arm != null || d.extraCents > 0 || d.skipDeduction || d.homePriceCents != null;
        } else if (homes.length === 1) {
          f.home = String(homes[0][0]);
        }
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
      ready = true;
    })();
  });

  let parsed = $derived(parseFields(f));
  let fieldError = $derived(new Map(parsed.errors.map((e) => [e.field, e.message])));

  // Work it out (and, when editing, save) a moment after typing stops.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  $effect(() => {
    const p = parsed;
    if (!ready) return;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      const mine = ++seq;
      if (p.errors.length) {
        status = "";
        return;
      }
      try {
        const s = editing
          ? await setMortgage(accountId!, p.details, p.owedCents, invoke)
          : await previewMortgage(p.details, p.owedCents, p.newHomeCents, invoke);
        if (mine !== seq) return;
        summary = s;
        error = "";
        if (editing) status = "Saved";
      } catch (e) {
        if (mine !== seq) return;
        error = e instanceof Error ? e.message : String(e);
        status = "";
      }
    }, editing ? 600 : 250);
    return () => clearTimeout(timer);
  });

  async function add() {
    error = "";
    if (parsed.errors.length) return void (error = parsed.errors[0].message);
    if (!f.name.trim()) return void (error = "Give it a name, such as the lender's name.");
    busy = true;
    try {
      await addMortgage({ name: f.name, owedCents: parsed.owedCents, details: parsed.details, newHomeCents: parsed.newHomeCents }, invoke);
      const owed = summary?.balanceCents ?? parsed.owedCents ?? 0;
      onadded?.(`${f.name.trim()} added: ${formatCents(owed, { whole: true })} owed. It now shows on Net worth and Loans.`);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const m = (c: number) => formatCents(c);
  const whole = (c: number) => formatCents(c, { whole: true });
  const worked = (what: string) => (summary?.complete && summary.workedOut.includes(what) ? "Worked out" : "");
</script>

<div class="mf" data-testid="mortgage-form">
  <div class="fields">
    <div class="upload">
      <button type="button" disabled={reading} onclick={() => fileInput?.click()} data-testid="m-upload">{reading ? "Reading…" : editing ? "Update from a statement" : "Upload mortgage statement"}</button>
      <span class="hint">A PDF, scan or photo of your latest statement. It's read on this computer; check what it fills in.</span>
      <input type="file" accept=".pdf,application/pdf,image/*" hidden bind:this={fileInput} onchange={onFile} data-testid="m-file" />
    </div>
    {#if filled}<p class="filled" data-testid="m-filled">Filled in from the statement: {filled}.</p>{/if}
    {#each fillNotes as n}<p class="note" data-testid="m-fill-note">{n}</p>{/each}
    {#if !editing}
      <p class="muted">Or fill in what you know. Any one of owed now, rate, payment and months left is worked out from the other three, and the amount, first payment and term fill in the rest. Your latest statement has most of these.</p>
      <label>Name <input bind:value={f.name} placeholder="Lender or address" data-plain data-testid="m-name" /></label>
    {/if}

    <section aria-labelledby="mf-loan">
      <h3 id="mf-loan">The loan</h3>
      <div class="pair">
        <label>Amount borrowed <input bind:value={f.original} inputmode="decimal" placeholder={worked("original") || "Dollars"} data-testid="m-original" /></label>
        <label>First payment <input type="month" bind:value={f.firstPayment} data-testid="m-first" /></label>
      </div>
      <div class="pair">
        <label>Term
          <select bind:value={f.termYears} data-testid="m-term">
            {#each TERM_CHOICES as t}<option value={t}>{t === "other" ? "Other" : `${t} years`}</option>{/each}
          </select>
        </label>
        {#if f.termYears === "other"}
          <label>Term in months <input bind:value={f.termMonths} inputmode="numeric" placeholder="Months" data-plain data-testid="m-term-months" /></label>
        {/if}
        <label>Interest rate % <input bind:value={f.rate} inputmode="decimal" placeholder={worked("rate") || "Percent"} data-plain data-testid="m-rate" /></label>
      </div>
      {#if fieldError.get("original") || fieldError.get("firstPayment") || fieldError.get("rate") || fieldError.get("termMonths")}
        <p class="err">{fieldError.get("original") ?? fieldError.get("firstPayment") ?? fieldError.get("rate") ?? fieldError.get("termMonths")}</p>
      {/if}
    </section>

    <section aria-labelledby="mf-now">
      <h3 id="mf-now">Now</h3>
      <div class="pair">
        <label>Owed now <input bind:value={f.owed} inputmode="decimal" placeholder={worked("balance") || "Dollars"} data-testid="m-owed" /></label>
        <label>Principal and interest a month <input bind:value={f.payment} inputmode="decimal" placeholder={worked("payment") || "Dollars"} data-testid="m-payment" /></label>
        {#if !f.firstPayment}
          <label>Months left <input bind:value={f.monthsLeft} inputmode="numeric" placeholder={worked("months left") || "Months"} data-plain data-testid="m-months" /></label>
        {/if}
      </div>
      {#if fieldError.get("owed") || fieldError.get("payment") || fieldError.get("monthsLeft")}
        <p class="err">{fieldError.get("owed") ?? fieldError.get("payment") ?? fieldError.get("monthsLeft")}</p>
      {/if}
    </section>

    <section aria-labelledby="mf-escrow">
      <h3 id="mf-escrow">Property tax and insurance</h3>
      <div class="pair">
        <label>Property tax a year <input bind:value={f.taxYear} inputmode="decimal" placeholder="Dollars" data-testid="m-tax" /></label>
        <label>Homeowners insurance a year <input bind:value={f.insuranceYear} inputmode="decimal" placeholder="Dollars" data-testid="m-insurance" /></label>
      </div>
      <label class="check"><input type="checkbox" bind:checked={f.escrowed} data-testid="m-escrowed" /> Paid with the mortgage (escrow)</label>
    </section>

    <section aria-labelledby="mf-home">
      <h3 id="mf-home">The home</h3>
      <div class="pair">
        <label>Home
          <select bind:value={f.home} data-testid="m-home">
            <option value="">Not linked</option>
            {#each homes as [id, n, v]}<option value={String(id)}>{n} ({whole(v)})</option>{/each}
            {#if !editing}<option value="new">Add a new home</option>{/if}
          </select>
        </label>
        {#if f.home === "new"}
          <label>Home's value now <input bind:value={f.homeValue} inputmode="decimal" placeholder="Dollars" data-testid="m-home-value" /></label>
        {/if}
      </div>
    </section>

    <div class="adv-row">
      <button type="button" class="switch" role="switch" aria-checked={advanced} aria-label="Advanced" onclick={() => (advanced = !advanced)} data-testid="m-advanced"><i></i></button>
      <span>Advanced: PMI, adjustable rate, extra payments, taxes</span>
    </div>

    {#if advanced}
      <section aria-labelledby="mf-pmi" data-testid="m-advanced-fields">
        <h3 id="mf-pmi">Mortgage insurance (PMI)</h3>
        <div class="pair">
          <label>PMI a month <input bind:value={f.pmi} inputmode="decimal" placeholder="Dollars" data-testid="m-pmi" /></label>
          <label>Price you paid for the home <input bind:value={f.homePrice} inputmode="decimal" placeholder="Dollars" data-testid="m-price" /></label>
          <label>Lender's PMI end date <input type="month" bind:value={f.pmiUntil} data-testid="m-pmi-until" /></label>
        </div>
        <p class="hint">PMI must stop once you owe 78% of the price you paid. A lender's date wins if you give one.</p>
      </section>

      <section aria-labelledby="mf-rate">
        <h3 id="mf-rate">Rate type</h3>
        <div class="tb-seg" role="radiogroup" aria-label="Rate type">
          <button type="button" aria-pressed={!f.adjustable} onclick={() => (f.adjustable = false)}>Fixed</button>
          <button type="button" aria-pressed={f.adjustable} onclick={() => (f.adjustable = true)} data-testid="m-arm">Adjustable</button>
        </div>
        {#if f.adjustable}
          <div class="pair">
            <label>Fixed for (years) <input bind:value={f.fixedYears} inputmode="numeric" data-plain data-testid="m-fixed-years" /></label>
            <label>Then resets every (months) <input bind:value={f.adjustEvery} inputmode="numeric" data-plain /></label>
            <label>Rate you expect after % <input bind:value={f.expectedRate} inputmode="decimal" placeholder="Percent" data-plain data-testid="m-expected" /></label>
          </div>
          <div class="pair">
            <label>Most the first change % <input bind:value={f.firstCap} inputmode="decimal" data-plain /></label>
            <label>Most each later change % <input bind:value={f.periodicCap} inputmode="decimal" data-plain /></label>
            <label>Highest rate allowed % <input bind:value={f.lifetimeCap} inputmode="decimal" placeholder="Percent" data-plain /></label>
          </div>
          <p class="hint">Your loan papers list the caps, often written like 2/1/5.</p>
        {/if}
      </section>

      <section aria-labelledby="mf-extra">
        <h3 id="mf-extra">Extra payments and taxes</h3>
        <div class="pair">
          <label>Extra principal a month <input bind:value={f.extra} inputmode="decimal" placeholder="Dollars" data-testid="m-extra" /></label>
        </div>
        <label class="check"><input type="checkbox" bind:checked={f.skipDeduction} /> Leave the interest out of my tax estimate (a rental, or I take the standard deduction)</label>
      </section>
    {/if}

    {#if !editing}
      <div class="btns"><button type="button" class="primary" disabled={busy} onclick={add} data-testid="m-add">Add mortgage</button></div>
    {/if}
    {#if error}<p class="err" role="alert" data-testid="m-error">{error}</p>{/if}
  </div>

  <aside class="sum" aria-live="polite" data-testid="m-summary">
    {#if editing && status}<span class="saved" data-testid="m-saved">{status}</span>{/if}
    {#if summary?.complete}
      <h3>Each month</h3>
      <div class="line"><span>Principal and interest</span><b class="num">{m(summary.paymentCents)}</b></div>
      {#if f.escrowed && summary.escrowCents}<div class="line"><span>Tax and insurance</span><b class="num">{m(summary.escrowCents)}</b></div>{/if}
      {#if summary.pmiCents}<div class="line"><span>PMI</span><b class="num">{m(summary.pmiCents)}</b></div>{/if}
      {#if summary.extraCents}<div class="line"><span>Extra principal</span><b class="num">{m(summary.extraCents)}</b></div>{/if}
      <div class="line total"><span>Total</span><b class="num" data-testid="m-total">{m(summary.totalPaymentCents)}</b></div>
      <h3>The loan</h3>
      <div class="line"><span>Owed now</span><b class="num">{whole(summary.balanceCents)}</b></div>
      <div class="line"><span>Rate</span><b class="num">{(summary.aprBp / 100).toFixed(summary.aprBp % 100 ? 2 : 1)}%</b></div>
      <div class="line"><span>Paid off</span><b data-testid="m-payoff">{monthName(summary.payoffMonth)}</b></div>
      <div class="line"><span>Time left</span><b>{monthsText(summary.monthsLeft)}</b></div>
      <div class="line"><span>Interest still to pay</span><b class="num">{whole(summary.interestLeftCents)}</b></div>
      {#if summary.monthsSaved}<p class="good">The extra saves {monthsText(summary.monthsSaved)} and {whole(summary.interestSavedCents)} of interest.</p>{/if}
      {#if summary.pmiEnds}<div class="line"><span>PMI ends after</span><b>{monthName(summary.pmiEnds)}</b></div>{/if}
      {#if summary.nextReset}
        <div class="line"><span>Rate resets</span><b>{monthName(summary.nextReset)}</b></div>
        {#if summary.paymentAfterResetCents}<div class="line"><span>Then about</span><b class="num">{m(summary.paymentAfterResetCents)}</b></div>{/if}
        {#if summary.worstPaymentCents}<div class="line"><span>At the caps, up to</span><b class="num">{m(summary.worstPaymentCents)}</b></div>{/if}
      {/if}
      {#if summary.homeValueCents}
        <h3>The home</h3>
        <div class="line"><span>Equity</span><b class="num" data-testid="m-equity">{whole(summary.equityCents ?? 0)}</b></div>
        <div class="line"><span>Owed against its value</span><b class="num">{Math.round((summary.ltvBp ?? 0) / 100)}%</b></div>
      {/if}
      <div class="line"><span>Interest next 12 months</span><b class="num">{whole(summary.yearInterestCents)}</b></div>
      {#if summary.yearDeductibleCents !== summary.yearInterestCents}<div class="line"><span>Of it deductible</span><b class="num">{whole(summary.yearDeductibleCents)}</b></div>{/if}
      {#if summary.workedOut.length}<p class="hint">Worked out for you: {summary.workedOut.join(", ")}.</p>{/if}
    {:else}
      <p class="hint">Give the rate and what you owe (or the amount borrowed and first payment), plus the payment or time left, and the payment, payoff date and interest show here.</p>
    {/if}
    {#each summary?.notes ?? [] as n}<p class="note" data-testid="m-note">{n}</p>{/each}
  </aside>
</div>

<style>
  .mf { display: grid; grid-template-columns: minmax(0, 1fr) 250px; gap: 18px; align-items: start; }
  .fields { display: grid; gap: 14px; }
  section { display: grid; gap: 8px; }
  h3 { margin: 0; font-size: 13px; font-weight: 650; color: var(--ink); text-transform: none; letter-spacing: 0; }
  label { display: grid; gap: 4px; font-size: 12.5px; color: var(--body); align-content: end; min-width: 0; }
  label input, label select { min-width: 0; width: 100%; box-sizing: border-box; }
  label.check input { width: auto; }
  label.check { display: flex; align-items: center; gap: 6px; }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px; }
  .muted { color: var(--muted); font-size: 13px; margin: 0; line-height: 1.45; }
  .hint { color: var(--muted); font-size: 12px; margin: 0; line-height: 1.4; }
  .err { color: var(--danger); margin: 0; font-size: 12.5px; }
  .btns { display: flex; gap: 8px; }
  .upload { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; padding: 12px; border-radius: 14px; background: var(--sunken); box-shadow: var(--well); }
  .upload button { flex: none; }
  .upload .hint { flex: 1; min-width: 200px; }
  .filled { margin: 0; font-size: 12.5px; color: var(--ok); }
  .adv-row { display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--body); padding: 4px 0; }
  .switch { padding: 0; flex: none; width: 38px; height: 22px; border-radius: 11px; border: 0; background: var(--control); position: relative; cursor: pointer; box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.2); }
  .switch[aria-checked="true"] { background: var(--accent); }
  .switch i { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: #fff; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); transition: transform 0.15s ease-out; }
  .switch[aria-checked="true"] i { transform: translateX(16px); }
  .tb-seg { display: inline-flex; justify-self: start; }
  .tb-seg > button { padding: 0 14px; }
  .sum { position: sticky; top: 64px; display: grid; gap: 6px; padding: 14px; border-radius: 16px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .sum h3 { margin-top: 6px; font-size: 12px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .sum h3:first-of-type { margin-top: 0; }
  .line { display: flex; justify-content: space-between; gap: 8px; font-size: 12.5px; color: var(--body); }
  .line b { color: var(--ink); font-weight: 600; text-align: right; }
  .line.total { border-top: 1px solid var(--line, color-mix(in srgb, var(--ink) 10%, transparent)); padding-top: 6px; font-size: 13.5px; }
  .line.total b { font-size: 15px; }
  .good { margin: 0; font-size: 12px; color: var(--ok); }
  .note { margin: 0; font-size: 12px; color: var(--warn, var(--ink)); background: color-mix(in srgb, var(--warn, var(--accent)) 12%, transparent); padding: 6px 8px; border-radius: 10px; }
  .saved { justify-self: end; font-size: 11.5px; color: var(--ok); }
  @media (max-width: 720px) { .mf { grid-template-columns: 1fr; } .sum { position: static; } }
</style>
