<script lang="ts">
  import { getHousehold, saveHousehold, studentLoanCandidates, studentLoansView, type Household, type Invoke, type LoanCandidate, type LoanView, type StudentLoanRow } from "./api";
  import { formatCents } from "./money";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { centsOrUndefined, cheapest, DEFAULT_RATE_BP, endsText, intOrUndefined, isIncomeDriven, newLoan, planLabel, PLANS, rateOrUndefined } from "./loanPlans";
  import { Autosave } from "./autosave.svelte";

  /**
   * Student loans in the plan: what is owed, the repayment plan, PSLF, and a side-by-side of every
   * plan. Saves to the household of the plan being viewed, like the other plan forms.
   */
  let { invoke }: { invoke?: Invoke } = $props();

  interface LoanForm {
    id?: string;
    account?: string;
    name: string;
    person: number;
    balance: string;
    rate: string;
    plan: string;
    payment: string;
    monthsLeft: string;
    repayFrom: string;
    extra: string;
    pslf: boolean;
    pslfDone: string;
    pslfUntil: string;
    idrDone: string;
    inSpending: boolean;
  }

  let household = $state<Household | null>(null);
  let loans = $state<LoanForm[]>([]);
  let candidates = $state<LoanCandidate[]>([]);
  let views = $state<LoanView[]>([]);
  let error = $state("");
  let saving = $state(false);
  let dirty = $state(false);
  let savedNote = $state("");

  const money = (c: number | undefined) => (c == null ? "" : formatCents(c, { whole: c % 100 === 0 }).replace("$", ""));

  function toForm(r: StudentLoanRow): LoanForm {
    return {
      ...(r.id ? { id: r.id } : {}),
      ...(r.account ? { account: r.account } : {}),
      name: r.name,
      person: r.person ?? 0,
      balance: money(r.balanceCents),
      rate: r.rateBp == null ? "" : String(r.rateBp / 100),
      plan: r.plan,
      payment: money(r.paymentCents),
      monthsLeft: r.monthsLeft?.toString() ?? "",
      repayFrom: r.repayFrom?.toString() ?? "",
      extra: r.extraCents ? money(r.extraCents) : "",
      pslf: r.pslf ?? false,
      pslfDone: r.pslfDone ? String(r.pslfDone) : "",
      pslfUntil: r.pslfUntil?.toString() ?? "",
      idrDone: r.idrDone ? String(r.idrDone) : "",
      inSpending: r.inSpending ?? false,
    };
  }

  function fromForm(l: LoanForm): StudentLoanRow {
    const name = l.name.trim() || "Student loans";
    const balance = centsOrUndefined(l.balance, `${name} balance`);
    if (balance === undefined) throw new Error(`${name}: enter what you owe.`);
    const row: StudentLoanRow = { name, person: Number(l.person) || 0, balanceCents: balance, plan: l.plan };
    if (l.id) row.id = l.id;
    if (l.account) row.account = l.account;
    const rate = rateOrUndefined(l.rate);
    if (rate !== undefined) row.rateBp = rate;
    const payment = centsOrUndefined(l.payment, `${name} monthly payment`);
    if (payment) row.paymentCents = payment;
    const months = intOrUndefined(l.monthsLeft, `${name} months left`, 1, 600);
    if (months) row.monthsLeft = months;
    const from = intOrUndefined(l.repayFrom, `${name} repayment starts`, 1950, 2100);
    if (from) row.repayFrom = from;
    const extra = centsOrUndefined(l.extra, `${name} extra each month`);
    if (extra) row.extraCents = extra;
    if (l.pslf) {
      row.pslf = true;
      const done = intOrUndefined(l.pslfDone, `${name} PSLF payments made`, 0, 120);
      if (done) row.pslfDone = done;
      const until = intOrUndefined(l.pslfUntil, `${name} last year of public service`, 1950, 2100);
      if (until) row.pslfUntil = until;
    }
    if (isIncomeDriven(l.plan)) {
      const done = intOrUndefined(l.idrDone, `${name} payments made toward forgiveness`, 0, 360);
      if (done) row.idrDone = done;
    }
    if (l.inSpending) row.inSpending = true;
    return row;
  }

  async function load() {
    try {
      household = await getHousehold(invoke);
      loans = (household?.studentLoans ?? []).map(toForm);
      dirty = false;
      const [c, v] = await Promise.all([studentLoanCandidates(invoke).catch(() => []), studentLoansView(invoke).catch(() => [])]);
      candidates = Array.isArray(c) ? c : [];
      views = Array.isArray(v) ? v : [];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    load();
    const again = () => { if (!saving) load(); };
    window.addEventListener("golden:household-saved", again);
    return () => window.removeEventListener("golden:household-saved", again);
  });

  async function save(next?: LoanForm[], auto = false) {
    error = "";
    savedNote = "";
    const list = next ?? loans;
    if (auto && list.some((l) => l.balance.trim() === "")) {
      draftNote = "Enter what you owe on each loan and it saves.";
      return;
    }
    draftNote = "";
    let rows: StudentLoanRow[];
    try {
      rows = list.map(fromForm);
    } catch (e) {
      return void (error = e instanceof Error ? e.message : String(e));
    }
    const at = edits;
    saving = true;
    try {
      const h = await getHousehold(invoke);
      await saveHousehold({ ...h, studentLoans: rows }, invoke);
      window.dispatchEvent(new CustomEvent("golden:household-saved"));
      // Don't refill the form over what was typed while saving.
      if (at === edits) await load();
      savedNote = "Saved. Run the plan to see the effect.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  function add(c?: LoanCandidate) {
    const l = toForm(newLoan(c));
    if (c) return void save([...loans, l]);
    l.balance = "";
    loans = [...loans, l];
    dirty = true;
    draftNote = "Enter what you owe and it saves.";
  }

  // Loans save as you type (no Save button). A loan with no balance yet waits as a draft.
  let edits = 0;
  let draftNote = $state("");
  const autosave = new Autosave(() => save(undefined, true));
  function touch(now: unknown = false) {
    edits++;
    dirty = true;
    autosave.schedule(now === true);
  }

  function usePlan(i: number, plan: string) {
    loans[i] = { ...loans[i], plan, payment: plan === loans[i].plan ? loans[i].payment : "", monthsLeft: plan === loans[i].plan ? loans[i].monthsLeft : "" };
    save();
  }

  const viewFor = (l: LoanForm) => views.find((v) => v.id === l.id);
</script>

<section class="tb-section" aria-label="Student loans" data-testid="student-loans">
  <TbPanelHead icon="graduation-cap" title="Student loans" />
  <p class="hint">Payments come out of your plan each year. Income-driven plans follow your income in the plan, and anything forgiven is shown with its tax. Leave a field empty to use Golden's default.</p>

  {#each candidates as c}
    <p class="found">
      <span><strong>{c.name}</strong> on your balance sheet: {formatCents(c.balanceCents, { whole: true })}{c.rateBp != null ? ` at ${c.rateBp / 100}%` : ""}.</span>
      <button type="button" onclick={() => add(c)} disabled={saving}>Add to plan</button>
    </p>
  {/each}

  {#if loans.length === 0 && candidates.length === 0}
    <p class="hint">No student loans in the plan.</p>
  {/if}

  {#each loans as l, i}
    {@const v = viewFor(l)}
    <div class="loan" data-testid="student-loan">
      <div class="row">
        <label>Name <input bind:value={l.name} oninput={touch} aria-label={`Loan ${i + 1} name`} /></label>
        {#if (household?.people.length ?? 1) > 1}
          <label>Whose
            <select bind:value={l.person} onchange={() => touch(true)} aria-label={`Loan ${i + 1} borrower`}>
              {#each household?.people ?? [] as p, pi}<option value={pi}>{p.name || `Person ${pi + 1}`}</option>{/each}
            </select>
          </label>
        {/if}
        <label>Owed now <input bind:value={l.balance} oninput={touch} inputmode="numeric" size="10" aria-label={`Loan ${i + 1} balance`} /></label>
        <label>Rate % <input bind:value={l.rate} oninput={touch} size="5" placeholder={String(DEFAULT_RATE_BP / 100)} aria-label={`Loan ${i + 1} rate`} /></label>
        <label>Repayment plan
          <select bind:value={l.plan} onchange={() => touch(true)} aria-label={`Loan ${i + 1} repayment plan`}>
            {#each PLANS as p}<option value={p.key}>{p.label}</option>{/each}
          </select>
        </label>
      </div>
      <p class="hint">{PLANS.find((p) => p.key === l.plan)?.blurb}{#if !l.rate.trim()} Rate left empty: 6.52%, the 2026-27 federal undergraduate rate.{/if}</p>
      <details>
        <summary>More details</summary>
        <div class="row">
          {#if !isIncomeDriven(l.plan)}
            <label>Payment per month <input bind:value={l.payment} oninput={touch} inputmode="numeric" size="8" placeholder="worked out" aria-label={`Loan ${i + 1} monthly payment`} /></label>
            <label>Months left <input bind:value={l.monthsLeft} oninput={touch} size="5" placeholder={l.plan === "extended" ? "300" : l.plan === "tiered_standard" ? "by balance" : "120"} aria-label={`Loan ${i + 1} months left`} /></label>
          {:else}
            <label>Payments made toward forgiveness <input bind:value={l.idrDone} oninput={touch} size="5" placeholder="0" aria-label={`Loan ${i + 1} payments made`} /></label>
          {/if}
          <label>Repayment starts (year) <input bind:value={l.repayFrom} oninput={touch} size="5" placeholder="already" aria-label={`Loan ${i + 1} repayment starts`} /></label>
          <label>Extra each month <input bind:value={l.extra} oninput={touch} inputmode="numeric" size="8" placeholder="0" aria-label={`Loan ${i + 1} extra payment`} /></label>
        </div>
        <div class="row">
          <label class="check"><input type="checkbox" bind:checked={l.pslf} onchange={() => touch(true)} aria-label={`Loan ${i + 1} PSLF`} /> I work for government or a nonprofit (PSLF)</label>
          {#if l.pslf}
            <label>Qualifying payments made <input bind:value={l.pslfDone} oninput={touch} size="5" placeholder="0" aria-label={`Loan ${i + 1} PSLF payments made`} /></label>
            <label>Last year of that work <input bind:value={l.pslfUntil} oninput={touch} size="5" placeholder="until forgiven" aria-label={`Loan ${i + 1} last PSLF year`} /></label>
          {/if}
        </div>
        <label class="check"><input type="checkbox" bind:checked={l.inSpending} onchange={() => touch(true)} aria-label={`Loan ${i + 1} already in spending`} /> My spending figure already includes this payment</label>
      </details>

      {#if v && !dirty}
        <p class="result" data-testid="loan-result">
          {formatCents(v.schedule.firstMonthlyCents, { whole: true })} a month to start. {endsText(v.schedule)}. Total paid {formatCents(v.schedule.totalPaidCents, { whole: true })}.
          {#if v.schedule.taxableForgivenCents > 0}
            <strong>Plan for about {formatCents(v.taxEstimateCents, { whole: true })} of tax in {v.schedule.forgivenYear}</strong>: forgiveness at the end of an income-driven plan counts as income from 2026. The plan includes it.
          {/if}
        </p>
        <details class="compare">
          <summary>Compare repayment plans</summary>
          <table>
            <thead><tr><th>Plan</th><th>First month</th><th>How it ends</th><th>Total cost</th><th></th></tr></thead>
            <tbody>
              {#each v.compare as o}
                <tr class:current={o.plan === v.plan} class:best={o.plan === cheapest(v.compare)}>
                  <td>{planLabel(o.plan)}{#if o.plan === cheapest(v.compare)} <span class="tag">lowest cost</span>{/if}</td>
                  <td class="num">{formatCents(o.firstMonthlyCents, { whole: true })}</td>
                  <td>{endsText(o)}</td>
                  <td class="num">{formatCents(o.costCents, { whole: true })}</td>
                  <td>{#if o.plan !== v.plan}<button type="button" class="link" onclick={() => usePlan(i, o.plan)} aria-label={`Use ${planLabel(o.plan)} for ${l.name}`}>Use</button>{:else}In use{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="hint">Total cost is what you pay plus a rough 27% tax on a taxable forgiveness. Income-driven payments use the income in your plan; new loans from July 2026 can only use Tiered Standard or RAP.</p>
        </details>
      {/if}
      <button type="button" class="link" onclick={() => { loans = loans.filter((_, j) => j !== i); touch(true); }} aria-label={`Remove loan ${i + 1}`}>Remove</button>
    </div>
  {/each}

  <div class="actions">
    <button type="button" onclick={() => add()}>Add a student loan</button>
    {#if draftNote}<span class="hint" data-testid="loans-draft-note">{draftNote}</span>{/if}
    {#if savedNote}<span class="hint" role="status">{savedNote}</span>{/if}
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  <details class="rules">
    <summary>The rules Golden uses (December 2026)</summary>
    <ul>
      <li>New federal loans from July 1, 2026 can use Tiered Standard or RAP only. Standard, Graduated, Extended and IBR stay open for older loans.</li>
      <li>SAVE has ended. PAYE and ICR close on July 1, 2028; Golden moves those loans to RAP then, keeping the payments made.</li>
      <li>PSLF forgives what is left after 120 qualifying payments, tax-free. Tiered Standard payments don't count.</li>
      <li>Forgiveness at the end of RAP, IBR, PAYE or ICR is taxable federal income from 2026 (the 2021-2025 exclusion ended). Some states tax it too.</li>
      <li>Poverty line: HHS 2026 guideline ($15,960 for one, $5,680 per extra person). Sources: Federal Student Aid, IRS Taxpayer Advocate (March 2026), Federal Register.</li>
    </ul>
  </details>
</section>

<style>
  .loan { border-top: 1px solid var(--line, #e5e5e5); padding: 10px 0; }
  .row { display: flex; gap: 12px; flex-wrap: wrap; align-items: end; margin: 6px 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  label.check { flex-direction: row; align-items: center; gap: 6px; }
  .hint { color: var(--muted); font-size: 13px; margin: 4px 0; }
  .found { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; margin: 6px 0; }
  .result { margin: 8px 0 4px; }
  table { border-collapse: collapse; font-size: 13px; margin-top: 6px; }
  th, td { text-align: left; padding: 3px 10px 3px 0; }
  td.num { text-align: right; font-variant-numeric: tabular-nums; }
  tr.current td { font-weight: 600; }
  .tag { font-size: 11px; color: var(--good); }
  .actions { display: flex; gap: 8px; align-items: center; margin-top: 8px; flex-wrap: wrap; }
  .rules { font-size: 13px; color: var(--muted); margin-top: 8px; }
  .err { color: var(--bad); }
</style>
