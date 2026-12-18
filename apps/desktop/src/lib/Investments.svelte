<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { QUESTIONS, profileFrom } from "./riskSurvey";
  import { getHoldings, investmentCheckup, parseHoldings, saveHoldings, type AssetClass, type Checkup, type Holding, type Invoke, type RiskProfile } from "./api";
  import { formatCents, formatPercent, parseDollars } from "./money";
  import { loadRisk, saveRisk } from "./investRisk";
  import { Autosave } from "./autosave.svelte";

  let { invoke, onsaved }: { invoke?: Invoke; onsaved?: () => void } = $props();
  /** Shares and price, kept for a holding added by ticker until its value is changed by hand. */
  type Lot = Pick<Holding, "ticker" | "shares" | "priceCents" | "priceDay"> & { valueCents: number };
  type Row = { name: string; value: string; class: AssetClass; fee: string; single: boolean; lot?: Lot };
  let rows = $state<Row[]>([]);
  let risk = $state<RiskProfile>(loadRisk());
  let surveying = $state(false);
  let answers = $state<(number | null)[]>(QUESTIONS.map(() => null));
  let suggested = $derived(profileFrom(answers));
  let result = $state<Checkup | null>(null);
  let error = $state("");
  let edited = false;
  let imported = $state("");
  /** Holdings save as you edit (no Save button): typing after a pause, choices at once. */
  const autosave = new Autosave(async () => {
    await saveHoldings(toHoldings(), invoke);
    onsaved?.();
  });
  function changed(now = false) {
    edited = true;
    autosave.schedule(now);
  }
  const blank = $state<Row>({ name: "", value: "", class: "stock", fee: "", single: false });
  let blankError = $state("");
  let blankName = $state<HTMLInputElement>();

  function addBlank() {
    blankError = "";
    if (!blank.name.trim()) return void (blankError = "Name it, like Total stock market fund.");
    if (parseDollars(blank.value) === null) return void (blankError = "Enter what it's worth in dollars.");
    const fee = blank.fee.trim() || "0";
    if (!Number.isFinite(Number(fee)) || Number(fee) < 0) return void (blankError = "Enter the yearly fee as a percentage.");
    rows.unshift({ name: blank.name.trim(), value: blank.value.trim(), class: blank.class, fee, single: blank.single });
    Object.assign(blank, { name: "", value: "", class: "stock", fee: "", single: false });
    changed(true);
    blankName?.focus();
  }
  function blankKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      addBlank();
    } else if (e.key === "Escape") {
      Object.assign(blank, { name: "", value: "", class: "stock", fee: "", single: false });
      blankError = "";
    }
  }

  function load() {
    getHoldings(invoke)
      .then((h) => {
        if (edited) return;
        rows = (h ?? []).map((x) => ({
          name: x.name,
          value: formatCents(x.valueCents, { whole: true }).replace("$", ""),
          class: x.class,
          fee: String(x.expenseBp / 100),
          single: x.singleStock,
          lot: x.shares != null ? { ticker: x.ticker, shares: x.shares, priceCents: x.priceCents, priceDay: x.priceDay, valueCents: x.valueCents } : undefined,
        }));
      })
      .catch(() => {});
  }
  $effect(() => {
    track("accounts");
    load();
  });

  function toHoldings(): Holding[] {
    return rows.map((r, i) => {
      const label = r.name.trim() || `Holding ${i + 1}`;
      const v = parseDollars(r.value);
      if (v === null) throw new Error(`${label}: enter a dollar value.`);
      const fee = Number(r.fee.trim() || "0");
      if (!Number.isFinite(fee) || fee < 0) throw new Error(`${label}: enter the yearly fee as a percentage.`);
      const h: Holding = { name: label, valueCents: v, class: r.class, expenseBp: Math.round(fee * 100), singleStock: r.single };
      // Shares and price stay while the value matches them (whole dollars as shown).
      if (r.lot && Math.abs(r.lot.valueCents - v) < 100) {
        Object.assign(h, { ticker: r.lot.ticker, shares: r.lot.shares, priceCents: r.lot.priceCents, priceDay: r.lot.priceDay, valueCents: r.lot.valueCents });
      } else if (r.lot?.ticker) h.ticker = r.lot.ticker;
      return h;
    });
  }

  function readText(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result ?? ""));
      r.onerror = () => reject(new Error("Couldn't read that file."));
      r.readAsText(file);
    });
  }

  async function importFile(ev: Event) {
    const input = ev.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = "";
    try {
      const found = await parseHoldings(await readText(file), invoke);
      edited = true;
      for (const x of found) {
        rows.push({
          name: x.name,
          value: formatCents(x.valueCents, { whole: true }).replace("$", ""),
          class: x.class,
          fee: String(x.expenseBp / 100),
          single: x.singleStock,
        });
      }
      changed(true);
      imported = `Added ${found.length} holding${found.length === 1 ? "" : "s"} from ${file.name}. Check them, then run the check-up.`;
    } catch (e) {
      imported = "";
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function run() {
    error = "";
    result = null;
    try {
      toHoldings();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return;
    }
    try {
      await autosave.flush();
      if (autosave.state === "error") return;
      saveRisk(risk);
      result = await investmentCheckup(risk, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const names = { stock: "Stocks", bond: "Bonds", cash: "Cash", other: "Other" } as const;
</script>

<div class="inv" data-testid="investments">
  <h3>Holdings and check-up</h3>
  <p class="hint">List what you hold to compare your mix with a target for your risk profile, see what fees cost, and spot a holding that is too big. Saved on this computer only.</p>
  <div class="tools">
    <label class="file">Import a positions file (CSV) <input type="file" accept=".csv,text/csv" onchange={importFile} data-testid="inv-import" /></label>
    <span class="state" data-testid="inv-save-state">{autosave.state === "saving" ? "Saving…" : autosave.state === "saved" ? "Saved" : ""}</span>
  </div>
  {#if imported}<p class="hint" data-testid="inv-imported">{imported}</p>{/if}
  <table class="holdings" oninput={() => changed()}>
    <thead><tr><th>Name</th><th>Value</th><th>Type</th><th>Fee % a year</th><th>One company</th><th></th></tr></thead>
    <tbody>
      <tr class="blank" data-testid="holding-blank" oninput={(e) => e.stopPropagation()} onkeydown={blankKey}>
        <td><input bind:this={blankName} bind:value={blank.name} placeholder="Add one, like Total stock market fund" aria-label="New holding name" /></td>
        <td><input bind:value={blank.value} inputmode="numeric" placeholder="25,000" aria-label="New holding value" /></td>
        <td>
          <select bind:value={blank.class} aria-label="New holding type">
            <option value="stock">Stocks</option><option value="bond">Bonds</option><option value="cash">Cash</option><option value="other">Other</option>
          </select>
        </td>
        <td><input bind:value={blank.fee} size="4" placeholder="0" aria-label="New holding fee" /></td>
        <td><input type="checkbox" bind:checked={blank.single} aria-label="New holding is one company" /></td>
        <td class="muted">{blank.name.trim() ? "Enter to add" : ""}</td>
      </tr>
      {#each rows as r, i}
        <tr data-testid="holding-row">
          <td>
            <input bind:value={r.name} aria-label={`Holding ${i + 1} name`} />
            {#if r.lot?.shares != null && r.lot.priceCents != null}<div class="lot" data-testid="holding-lot">{r.lot.shares} at {formatCents(r.lot.priceCents)}{r.lot.priceDay ? ` on ${r.lot.priceDay}` : ""}</div>{/if}
          </td>
          <td><input bind:value={r.value} aria-label={`Holding ${i + 1} value`} inputmode="numeric" /></td>
          <td>
            <select bind:value={r.class} aria-label={`Holding ${i + 1} type`} onchange={() => changed(true)}>
              <option value="stock">Stocks</option><option value="bond">Bonds</option><option value="cash">Cash</option><option value="other">Other</option>
            </select>
          </td>
          <td><input bind:value={r.fee} aria-label={`Holding ${i + 1} fee`} size="4" /></td>
          <td><input type="checkbox" bind:checked={r.single} aria-label={`Holding ${i + 1} is one company`} onchange={() => changed(true)} /></td>
          <td><button type="button" class="link" onclick={() => { rows.splice(i, 1); changed(true); }}>Remove</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if blankError}<p class="err" role="alert">{blankError}</p>{/if}
  {#if autosave.state === "error"}<p class="err" role="alert" data-testid="inv-save-error">{autosave.error}</p>{/if}
  <label class="risk">Risk profile
    <select bind:value={risk} aria-label="Risk profile">
      <option value="conservative">Conservative</option><option value="moderate">Moderate</option><option value="aggressive">Aggressive</option>
    </select>
  </label>
  <button type="button" class="link" onclick={() => (surveying = !surveying)} aria-expanded={surveying}>Not sure? Answer three questions</button>
  {#if surveying}
    <div class="survey" data-testid="risk-survey">
      {#each QUESTIONS as q, qi}
        <fieldset>
          <legend>{q.text}</legend>
          {#each q.answers as a}
            <label><input type="radio" name={`risk-${q.key}`} checked={answers[qi] === a.points} onchange={() => (answers[qi] = a.points)} /> {a.label}</label>
          {/each}
        </fieldset>
      {/each}
      {#if suggested}
        <p>That sounds <strong>{suggested}</strong>. <button type="button" onclick={() => { risk = suggested!; surveying = false; }}>Use {suggested}</button></p>
      {/if}
    </div>
  {/if}
  <button type="button" onclick={run}>Check my investments</button>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if result}
    <p data-testid="inv-total">{formatCents(result.totalCents, { whole: true })} across {rows.length} holdings.</p>
    <table>
      <thead><tr><th>Type</th><th>You hold</th><th>Target</th></tr></thead>
      <tbody>
        {#each result.mix.filter((m) => m.share > 0 || m.target > 0) as m}
          <tr data-testid="inv-mix"><th scope="row">{names[m.class]}</th><td>{formatPercent(m.share, 0)}</td><td>{formatPercent(m.target, 0)}</td></tr>
        {/each}
      </tbody>
    </table>
    <p data-testid="inv-gap">
      {#if Math.abs(result.stockGap) < 0.05}Your stock share is close to the target.
      {:else if result.stockGap > 0}You hold {formatPercent(result.stockGap, 0)} more in stocks than the target, so more ups and downs.
      {:else}You hold {formatPercent(-result.stockGap, 0)} less in stocks than the target, so less growth.{/if}
    </p>
    <p data-testid="inv-fees">
      Fees average {formatPercent(result.weightedFee, 2)} a year, {formatCents(result.yearlyFeeCents, { whole: true })} now. Over 20 years at a 5% return that costs about {formatCents(result.feeCost20yCents, { whole: true })}.
    </p>
    {#if result.flags.length > 0}
      <ul>
        {#each result.flags as f}
          <li data-testid="inv-flag"><strong>{f.name}</strong> ({formatPercent(f.share, 0)}): {f.reason}</li>
        {/each}
      </ul>
    {/if}
    <p class="hint">A rule of thumb, not advice: the target is 40%, 60% or 80% stocks by profile, lower from age 60.</p>
  {/if}
</div>

<style>
  .survey fieldset { border: none; padding: 0; margin: 6px 0; font-size: 13px; }
  .survey label { display: block; }
  .inv { margin-top: 4px; }
  h3 { margin: 0 0 4px; font-size: 15px; }
  .hint { color: var(--muted); font-size: 13px; margin: 0 0 8px; }
  .tools { display: flex; gap: 12px; align-items: center; justify-content: space-between; margin-bottom: 6px; }
  .state { font-size: 12px; color: var(--muted); }
  .holdings { width: 100%; }
  .holdings input:not([type="checkbox"]), .holdings select { width: 100%; min-width: 0; box-sizing: border-box; }
  .blank input:not([type="checkbox"]) { border: none; border-bottom: 1px solid var(--accent, #d4a853); border-radius: 0; background: transparent; color: inherit; font: inherit; }
  .blank input:focus { outline: none; border-bottom-width: 2px; }
  .muted { color: var(--muted); font-size: 12px; }
  .link { background: none; border: none; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; }
  .lot { font-size: 12px; color: var(--muted); margin-top: 2px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .risk { margin: 8px 0; max-width: 200px; }
  table { border-collapse: collapse; margin: 8px 0; font-size: 14px; }
  th, td { text-align: left; padding: 3px 12px 3px 0; }
  .err { color: var(--danger); }
</style>
