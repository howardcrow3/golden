<script lang="ts">
  import { getHousehold, householdIsSaved, interviewPrefill, previewHousehold, saveHousehold, type Household, type Invoke, type Prefill, type QuickPlanResult } from "./api";
  import { fromForm, newPerson, toForm, type Form } from "./household";
  import { STEPS, findPay, missing, payIndex, startForm } from "./interview";
  import { FOCI, loadFocus, saveFocus, type FocusKey } from "./focus";
  import { formatCents, formatPercent } from "./money";
  import { verdict } from "./chart";

  let { invoke, ondone, oncancel, onnavigate }: { invoke?: Invoke; ondone?: () => void; oncancel?: () => void; onnavigate?: (page: string) => void } = $props();

  let f = $state<Form | null>(null);
  /** The saved household as read, so finishing only writes the answers changed here. */
  let loaded: Household | null = null;
  let prefill = $state<Prefill | null>(null);
  let step = $state(0);
  let live = $state<QuickPlanResult | null>(null);
  let liveNote = $state("");
  let error = $state("");
  let saving = $state(false);

  $effect(() => {
    (async () => {
      try {
        const [h, saved, p] = await Promise.all([getHousehold(invoke), householdIsSaved(invoke).catch(() => true), interviewPrefill(invoke).catch(() => null)]);
        prefill = p && typeof p.cashCents === "number" ? p : null;
        loaded = saved ? h : null;
        f = startForm(toForm(h), !saved, prefill);
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  // The pay step edits each person's pay line; make sure there is one to edit.
  $effect(() => {
    if (step !== 3 || !f) return;
    for (let i = 0; i < f.people.length; i++) if (findPay(f, i) < 0) payIndex(f, i);
  });

  // Live result: rerun a moment after each change, with the newest answer winning.
  let runs = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!f) return;
    const snapshot = JSON.stringify(f);
    clearTimeout(timer);
    timer = setTimeout(() => void refresh(snapshot), 400);
    return () => clearTimeout(timer);
  });
  async function refresh(snapshot: string) {
    const form = JSON.parse(snapshot) as Form;
    const need = missing(form);
    if (need.length) {
      live = null;
      liveNote = `Add ${need.join(", ")} to see your result.`;
      return;
    }
    const mine = ++runs;
    try {
      const r = await previewHousehold(fromForm(form), 200, invoke);
      if (mine !== runs) return;
      live = r && typeof r.successRate === "number" ? r : null;
      liveNote = "";
    } catch (e) {
      if (mine !== runs) return;
      live = null;
      liveNote = e instanceof Error ? e.message : String(e);
    }
  }

  const dollars = (c: number) => formatCents(c, { whole: true }).replace("$", "");
  const thisYear = new Date().getFullYear();

  function useAccounts() {
    if (!f || !prefill) return;
    f.cash = dollars(prefill.cashCents);
    f.taxable = dollars(prefill.taxableCents);
    f.traditional = dollars(prefill.traditionalCents);
    f.roth = dollars(prefill.rothCents);
  }

  function horizon(): string {
    return f?.picks?.horizon_age ?? "";
  }
  function setHorizon(label: string) {
    if (!f) return;
    const picks = { ...f.picks };
    if (label) picks.horizon_age = label;
    else delete picks.horizon_age;
    f.picks = picks;
  }

  let focus = $state<FocusKey | "">(loadFocus());

  async function finish() {
    if (!f) return;
    error = "";
    const need = missing(f);
    if (need.length) {
      error = `Still needed: ${need.join(", ")}.`;
      return;
    }
    saving = true;
    try {
      await saveHousehold(fromForm(f), invoke, loaded);
      saveFocus(focus);
      ondone?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  let v = $derived(live ? verdict(live.successRate) : null);
</script>

<section class="tb-section interview" aria-label="Guided setup" data-testid="interview">
  <h2>Set up your plan</h2>
  <ol class="steps" aria-label="Steps">
    {#each STEPS as s, i}
      <li><button type="button" class:on={i === step} aria-current={i === step ? "step" : undefined} onclick={() => (step = i)}>{i + 1}. {s}</button></li>
    {/each}
  </ol>

  <div class="live" data-testid="live-result" aria-live="polite">
    {#if live && v}
      <span class="big num">{formatPercent(live.successRate, 0)}</span> chance the money lasts to {live.horizonAge} <span class={v.tone}>{v.label}</span>
      {#if live.depletedYear}<span class="muted"> · on the average path it runs out in {live.depletedYear}</span>{/if}
    {:else}
      <span class="muted">{liveNote || "Your result shows here as you answer."}</span>
    {/if}
  </div>

  {#if f}
    <div class="body">
      {#if step === 0}
        <p class="muted">Who is in the plan? Birth dates set Social Security, Medicare and required withdrawals.</p>
        {#each f.people as p, i}
          <div class="row">
            <label>Name <input bind:value={p.name} aria-label={`Person ${i + 1} name`} placeholder={i === 0 ? "You" : "Partner"} /></label>
            <label>Birth date <input type="date" bind:value={p.birthDate} aria-label={`Person ${i + 1} birth date`} /></label>
            {#if i > 0}<button type="button" onclick={() => { f!.people.splice(i, 1); f!.streams = f!.streams.filter((s) => s.person !== i); }}>Remove</button>{/if}
          </div>
        {/each}
        {#if f.people.length < 2}<button type="button" onclick={() => { f!.people.push(newPerson()); if (f!.filing === "single") f!.filing = "married_joint"; }}>Add a spouse or partner</button>{/if}
      {:else if step === 1}
        <p class="muted">State and filing status decide your income taxes.</p>
        <div class="row">
          <label>State <input bind:value={f.state} maxlength="2" size="3" aria-label="Your state" placeholder="WA" /></label>
          <label>Filing
            <select bind:value={f.filing} aria-label="Your filing status">
              <option value="single">Single</option>
              <option value="married_joint">Married filing jointly</option>
              <option value="married_separate">Married filing separately</option>
              <option value="head_of_household">Head of household</option>
            </select>
          </label>
        </div>
      {:else if step === 2}
        <p class="muted">What you've saved, today.</p>
        {#if prefill && prefill.accounts.length}
          <p class="from" data-testid="from-accounts">
            From your {prefill.accounts.length} {prefill.accounts.length === 1 ? "account" : "accounts"} in Golden: {prefill.accounts.map((a) => `${a.name} (${a.bucket})`).join(", ")}.
            <button type="button" class="link" onclick={useAccounts}>Use these balances</button>
          </p>
        {/if}
        <div class="row">
          <label>Cash and savings <input bind:value={f.cash} inputmode="numeric" aria-label="Your cash" /></label>
          <label>Taxable investments <input bind:value={f.taxable} inputmode="numeric" aria-label="Your taxable investments" /></label>
          <label>Pre-tax 401(k)/IRA <input bind:value={f.traditional} inputmode="numeric" aria-label="Your pre-tax savings" /></label>
          <label>Roth <input bind:value={f.roth} inputmode="numeric" aria-label="Your Roth savings" /></label>
        </div>
      {:else if step === 3}
        <p class="muted">Pay before tax and Social Security, per year. {#if onnavigate}A paystub or your SSA statement on <button type="button" class="link" onclick={() => onnavigate("Documents")}>Documents</button> fills these in exactly.{/if}</p>
        {#each f.people as p, i}
          {@const at = findPay(f, i)}
          {#if at >= 0}<div class="row">
            <b>{p.name.trim() || (i === 0 ? "You" : "Partner")}</b>
            <label>Pay per year <input bind:value={f.streams[at].amount} inputmode="numeric" aria-label={`Person ${i + 1} pay`} /></label>
            <label>Saved for retirement per year <input bind:value={f.streams[at].contribution} inputmode="numeric" aria-label={`Person ${i + 1} retirement saving`} /></label>
            <label>Social Security per year <input bind:value={p.ss} inputmode="numeric" aria-label={`Person ${i + 1} Social Security`} /></label>
          </div>{/if}
        {/each}
      {:else if step === 4}
        <p class="muted">What the household spends in a year, in today's dollars, not counting taxes or saving.</p>
        {#if prefill?.spendingCents}
          <p class="from" data-testid="from-statements">
            Your last {prefill.spendingMonths} {prefill.spendingMonths === 1 ? "month" : "months"} of statements come to {formatCents(prefill.spendingCents, { whole: true })} a year.
            <button type="button" class="link" onclick={() => (f!.spending = dollars(prefill!.spendingCents!))}>Use it</button>
          </p>
        {/if}
        <div class="row">
          <label>Spending per year <input bind:value={f.spending} inputmode="numeric" aria-label="Your spending per year" /></label>
        </div>
      {:else}
        <p class="muted">When each of you stops working, and how long to plan for.</p>
        {#each f.people as p, i}
          <div class="row">
            <label>{p.name.trim() || (i === 0 ? "You" : "Partner")} retires at <input type="number" min="40" max="85" bind:value={p.retireAge} aria-label={`Person ${i + 1} retirement age`} /></label>
          </div>
        {/each}
        <div class="row">
          <label>Plan until
            <select value={horizon()} onchange={(e) => setHorizon(e.currentTarget.value)} aria-label="Plan until age">
              <option value="">Likeliest (95)</option>
              <option value="Age 90">Age 90</option>
              <option value="Age 95">Age 95</option>
              <option value="Age 100">Age 100</option>
            </select>
          </label>
        </div>
        <div class="row">
          <label>What do you most want to know?
            <select bind:value={focus} aria-label="What do you most want to know">
              <option value="">Nothing in particular</option>
              {#each FOCI as q}<option value={q.key}>{q.label}</option>{/each}
            </select>
          </label>
        </div>
      {/if}
    </div>

    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <div class="btns">
      {#if step > 0}<button type="button" onclick={() => (step -= 1)}>Back</button>{/if}
      {#if step < STEPS.length - 1}
        <button type="button" onclick={() => (step += 1)}>Next</button>
      {/if}
      <button type="button" class:primary={step === STEPS.length - 1} disabled={saving} onclick={finish}>{step === STEPS.length - 1 ? "Save my plan" : "Save and finish later"}</button>
      <button type="button" class="link" onclick={() => oncancel?.()}>Cancel</button>
    </div>
    <p class="muted small">Every step can be skipped and changed later. Golden fills in the rest (investment return, healthcare and more) and shows each assumed value under Refine your plan. {thisYear} dollars throughout.</p>
  {/if}
</section>

<style>
  .steps { display: flex; gap: 6px; flex-wrap: wrap; list-style: none; padding: 0; margin: 0 0 10px; }
  .steps button { font-size: 12px; }
  .steps .on { font-weight: 700; }
  .live { padding: 8px 12px; border: 1px solid var(--line); border-radius: 8px; margin-bottom: 12px; }
  .big { font-size: 20px; font-weight: 700; }
  .row { display: flex; gap: 16px; flex-wrap: wrap; align-items: end; margin: 8px 0; }
  .row label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .from { font-size: 13px; }
  .btns { display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .good { color: var(--good, var(--accent)); }
  .ok { color: var(--warn, #c9a227); }
  .bad { color: var(--bad); }
  .err { color: var(--bad); }
</style>
