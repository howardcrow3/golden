<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { estimateTax, gainsFromDocuments, getMortgageTaxYear, savePdf, type Invoke, type TaxEstimate, type TaxRequest, type YearGains } from "./api";
  import { taxPdf } from "./pdfDocs";
  import TbStatTiles, { type StatTile } from "../turtlebox/TbStatTiles.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";

  let { invoke }: { invoke?: Invoke } = $props();
  import { formatCents, formatPercent, parseDollars } from "./money";

  let wages = $state("150,000");
  let filing = $state<TaxRequest["filing"]>("married_joint");
  let usState = $state("TX");
  let shortGains = $state("0");
  let longGains = $state("0");
  /** Last year's 1099-B gains from the vault, when there are any. */
  let docGains = $state<YearGains | null>(null);
  const formYear = new Date().getFullYear() - 1;
  $effect(() => {
    track("documents", "transactions");
    gainsFromDocuments(formYear, invoke)
      .then((g) => (docGains = g && g.forms.length ? g : null))
      .catch(() => (docGains = null));
  });
  // Home itemized deductions, filled from the mortgages on Loans when there are any.
  let interest = $state("0");
  let propertyTax = $state("0");
  let pmi = $state("0");
  let fromMortgage = $state(0);
  $effect(() => {
    track("accounts", "tax");
    getMortgageTaxYear(invoke)
      .then((t) => {
        if (!t || !t.mortgages) return;
        interest = (t.deductibleInterestCents / 100).toFixed(0);
        propertyTax = (t.propertyTaxCents / 100).toFixed(0);
        pmi = (t.pmiCents / 100).toFixed(0);
        fromMortgage = t.mortgages;
      })
      .catch(() => {});
  });
  const dollars = (c: number) => (c / 100).toFixed(2);
  function useForms() {
    if (!docGains) return;
    shortGains = dollars(docGains.shortTermCents);
    longGains = dollars(docGains.longTermCents);
  }
  let result = $state<TaxEstimate | null>(null);
  let error = $state("");
  let asked = $state<TaxRequest | null>(null);
  let saved = $state("");

  async function run() {
    error = "";
    const cents = parseDollars(wages);
    if (cents === null) {
      error = "Enter wages as a dollar amount.";
      return;
    }
    const st = parseDollars(shortGains || "0");
    const lt = parseDollars(longGains || "0");
    if (st === null || lt === null) {
      error = "Enter gains as a dollar amount (a loss with a minus sign).";
      return;
    }
    const mi = parseDollars(interest || "0");
    const pt = parseDollars(propertyTax || "0");
    const pm = parseDollars(pmi || "0");
    if (mi === null || pt === null || pm === null || mi < 0 || pt < 0 || pm < 0) {
      error = "Enter mortgage interest, property tax and PMI as dollar amounts.";
      return;
    }
    try {
      const req = { wagesCents: cents, filing, state: usState, shortTermGainsCents: st, longTermGainsCents: lt, mortgageInterestCents: mi, propertyTaxCents: pt, pmiCents: pm };
      result = await estimateTax(req, invoke);
      asked = req;
      saved = "";
    } catch (e) {
      result = null;
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let tiles = $derived.by((): StatTile[] => {
    if (!result) return [];
    const m = (c: number) => formatCents(c, { whole: true });
    return [
      { key: "total", icon: "receipt", inverse: true, value: m(result.totalCents), label: "Total tax", note: `an effective rate of ${formatPercent(result.effectiveRate)}` },
      { key: "federal", icon: "bank", tone: "accent", value: m(result.federalCents), label: "Federal income tax" },
      { key: "state", icon: "map-pin", tone: "info", value: m(result.stateCents), label: `State income tax${result.stateIsEstimate ? " (estimate)" : ""}`, note: asked?.state ?? "" },
      { key: "fica", icon: "shield-check", tone: "ok", value: m(result.ficaCents), label: "Social Security and Medicare" },
    ];
  });

  async function saveTaxPdf() {
    if (!result || !asked) return;
    error = "";
    try {
      const when = new Date().toLocaleDateString(undefined, { dateStyle: "long" });
      saved = `Saved to ${await savePdf(`Golden tax estimate ${new Date().getFullYear()}`, taxPdf(asked, result, when), invoke)}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<h1>Tax estimate</h1>
<p class="sub">2026 federal and state income tax plus FICA on wages, with capital gains taxed the way Schedule D nets them.</p>

{#if result}<TbStatTiles {tiles} label="Tax at a glance" testid="tax-tiles" />{/if}

<form class="card" onsubmit={(e) => { e.preventDefault(); run(); }}>
  <TbPanelHead icon="calculator" title="Your income this year" sub="Change any figure, then estimate." />
  <label>Wages <input bind:value={wages} aria-label="Wages" /></label>
  <label>Filing
    <select bind:value={filing} aria-label="Filing status">
      <option value="single">Single</option>
      <option value="married_joint">Married filing jointly</option>
      <option value="married_separate">Married filing separately</option>
      <option value="head_of_household">Head of household</option>
    </select>
  </label>
  <label>State <input bind:value={usState} maxlength="2" size="3" aria-label="State" /></label>
  <label>Short-term gains <input bind:value={shortGains} size="10" aria-label="Short-term gains" /></label>
  <label>Long-term gains <input bind:value={longGains} size="10" aria-label="Long-term gains" /></label>
  <label>Mortgage interest <input bind:value={interest} size="9" aria-label="Mortgage interest" /></label>
  <label>Property tax <input bind:value={propertyTax} size="8" aria-label="Property tax" /></label>
  <label>PMI <input bind:value={pmi} size="7" aria-label="PMI" /></label>
  <button type="submit" class="primary">Estimate</button>
</form>

{#if docGains}
  <p class="forms" data-testid="form-gains">
    Your {formYear} 1099-B {docGains.forms.length === 1 ? "form shows" : `forms (${docGains.forms.length}) show`}
    {formatCents(docGains.shortTermCents, { whole: true })} short-term and {formatCents(docGains.longTermCents, { whole: true })} long-term.
    <button type="button" class="link" onclick={useForms}>Use these</button>
  </p>
{/if}
{#if fromMortgage}
  <p class="forms" data-testid="tax-from-mortgage">Mortgage interest, property tax and PMI for the next 12 months come from your {fromMortgage === 1 ? "mortgage" : `${fromMortgage} mortgages`} on <TbGoLink to="Loans">Loans</TbGoLink>. Interest is already limited to the first $750,000 of the loan.</p>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if result}
  <section class="card out">
    <TbPanelHead icon="list-bullets" title="How it adds up" />
    <div><span>Federal income tax</span><b class="num">{formatCents(result.federalCents, { whole: true })}</b></div>
    <div><span>State income tax{result.stateIsEstimate ? " (estimate)" : ""}</span><b class="num">{formatCents(result.stateCents, { whole: true })}</b></div>
    {#if result.itemizedCents}
      <div data-testid="tax-itemized"><span>{result.itemizes ? "Itemized deductions (beat the standard deduction)" : "Itemized deductions (the standard deduction is bigger, so it's used)"}</span><b class="num">{formatCents(result.itemizedCents, { whole: true })}</b></div>
    {/if}
    <div><span>Social Security and Medicare</span><b class="num">{formatCents(result.ficaCents, { whole: true })}</b></div>
    <div class="total"><span>Total</span><b class="num">{formatCents(result.totalCents, { whole: true })} · {formatPercent(result.effectiveRate)} of income</b></div>
    <p><button type="button" onclick={saveTaxPdf}>Export PDF</button>{#if saved} <span class="saved" role="status">{saved}</span>{/if}</p>
  </section>
{/if}

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  form { display: flex; gap: 16px; align-items: end; flex-wrap: wrap; margin-bottom: 16px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .out > div { display: flex; justify-content: space-between; padding: 9px 0; border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent); font-size: 13.5px; }
  .out > div span { color: var(--body); }
  .out .total { border-bottom: 0; font-size: 16px; margin-top: 6px; padding: 12px 14px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .err { color: var(--bad); }
  .forms { color: var(--muted); font-size: 13px; margin: 0 0 12px; }
  .saved { color: var(--muted); font-size: 13px; }
</style>
