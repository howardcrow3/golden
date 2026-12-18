<script lang="ts">
  // The Add an account or asset and Add a debt pickers: a grid of drawn tiles, then a short form
  // in the same window. Only the bank tile goes online, and only through Banks, where Plaid is
  // opt-in. The AI estimate runs on the model chosen in Settings, AI (local unless Turtle AI).
  import AddArt from "./AddArt.svelte";
  import MortgageForm from "./MortgageForm.svelte";
  import { ASSET_TILES, DEBT_TILES, amortizedPayment, cleanTicker, monthsText, monthsToClear, parseRate, parseShares, type PickerKind, type Tile } from "./addTiles";
  import { ACCOUNT_KINDS, addDebt, addHolding, addManualAccount, estimateValue, getHoldings, saveHoldings, type AssetClass, type Invoke, type ValueEstimate } from "./api";
  import { formatCents, parseDollars } from "./money";
  import { localIso } from "./localDate";

  let {
    kind,
    invoke,
    onclose,
    onnavigate,
    onadded,
    start,
  }: { kind: PickerKind; start?: string; invoke?: Invoke; onclose: () => void; onnavigate?: (page: string) => void; onadded?: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let mode = $state<PickerKind>(kind);
  let tiles = $derived(mode === "asset" ? ASSET_TILES : DEBT_TILES);
  let title = $derived(mode === "asset" ? "Add an account or asset" : "Add a debt");
  let tile = $state<Tile | null>(null);
  let form = $derived(tile && "form" in tile.action ? tile.action.form : null);
  let fixedKind = $derived(tile && "kind" in tile.action ? tile.action.kind : "");
  let error = $state("");
  let busy = $state(false);
  let done = $state("");

  // Form fields, shared by the forms (only one is open at a time).
  let name = $state("");
  let accountKind = $state<string>("Savings");
  let valueKind = $state("");
  let amount = $state("");
  let ticker = $state("");
  let shares = $state("");
  let price = $state("");
  let assetClass = $state<AssetClass>("stock");
  let singleStock = $state(false);
  let rate = $state("");
  let payment = $state("");
  let months = $state("");
  let describe = $state("");
  let estimate = $state<ValueEstimate | null>(null);

  // Opened for one thing (a second home from setup, say): go straight to its form.
  $effect.pre(() => {
    const t = start ? tiles.find((x) => x.id === start) : undefined;
    if (t && !tile) pick(t);
  });
  function pick(t: Tile) {
    error = "";
    done = "";
    const a = t.action;
    if ("go" in a) {
      onnavigate?.(a.go);
      onclose();
      return;
    }
    tile = t;
    name = "";
    amount = "";
    describe = "";
    estimate = null;
    valueKind = "kind" in a ? a.kind : "Vehicle";
  }
  const ESTIMATE_KINDS = ["Property", "Vehicle", "Precious metals", "Collectible", "Other asset"];
  /** From a value form, switch to the AI estimate keeping what was typed. */
  function toEstimate() {
    const k = ESTIMATE_KINDS.includes(valueKind) ? valueKind : "Other asset";
    const typed = name;
    pick(ASSET_TILES.find((x) => x.id === "estimate")!);
    valueKind = k;
    describe = typed;
    name = typed;
  }
  function back() {
    tile = null;
    error = "";
  }

  // Escape steps back from a form, then closes. Caught first so nothing behind also closes.
  $effect(() => {
    const onkeydown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      if (tile) back();
      else onclose();
    };
    window.addEventListener("keydown", onkeydown, true);
    return () => window.removeEventListener("keydown", onkeydown, true);
  });

  async function run(work: () => Promise<string>) {
    error = "";
    busy = true;
    try {
      done = await work();
      tile = null;
      onadded?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const money = (s: string, what: string) => {
    const c = parseDollars(s);
    if (c === null || c < 0) throw new Error(`Enter ${what} as a number, like 12000.`);
    return c;
  };

  function saveBalance() {
    return run(async () => {
      const c = money(amount, "the balance");
      await addManualAccount(name, accountKind, c, invoke);
      return `${name.trim()} added at ${formatCents(c, { whole: true })}.`;
    });
  }

  function saveValue() {
    return run(async () => {
      const c = money(amount, "its value");
      await addHolding(name, valueKind, c, invoke);
      return `${name.trim()} added at ${formatCents(c, { whole: true })}.`;
    });
  }

  let tickerTotal = $derived.by(() => {
    const n = parseShares(shares);
    const p = parseDollars(price);
    return n !== null && p !== null && p > 0 ? Math.round(n * p) : null;
  });
  function saveTicker() {
    return run(async () => {
      const t = cleanTicker(ticker);
      if (!t) throw new Error("Enter a ticker symbol, such as VTI or AAPL.");
      const n = parseShares(shares);
      if (n === null) throw new Error("Enter how many shares or units, like 12 or 3.5.");
      const p = parseDollars(price);
      if (p === null || p <= 0) throw new Error("Enter the price per share, like 245.10.");
      const value = Math.round(n * p);
      const list = await getHoldings(invoke);
      list.push({ name: t, valueCents: value, class: assetClass, expenseBp: 0, singleStock, ticker: t, shares: n, priceCents: p, priceDay: localIso() });
      await saveHoldings(list, invoke);
      return `${t} added to Investments: ${n} at ${formatCents(p)} is ${formatCents(value, { whole: true })}.`;
    });
  }

  async function askEstimate() {
    error = "";
    estimate = null;
    busy = true;
    try {
      estimate = await estimateValue(valueKind, describe || name, invoke);
      if (!name.trim()) name = describe.trim().slice(0, 80);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  function useEstimate(cents: number) {
    amount = (cents / 100).toFixed(0);
  }

  // Debt form: work out whichever of payment and months left is blank.
  let debtPreview = $derived.by(() => {
    const owed = parseDollars(amount);
    const bp = parseRate(rate);
    if (owed === null || owed <= 0 || bp === null) return "";
    const pay = parseDollars(payment);
    const m = parseInt(months, 10);
    if ((pay === null || pay === 0) && m > 0) {
      const p = amortizedPayment(owed, bp, m);
      return p ? `About ${formatCents(p)} a month clears it in ${monthsText(m)}.` : "";
    }
    if (pay && pay > 0) {
      const left = monthsToClear(owed, bp, pay);
      return left === null ? "That payment doesn't cover the interest, so the balance would grow." : `Paid off in about ${monthsText(left)} at that payment.`;
    }
    return "";
  });
  function saveDebt() {
    return run(async () => {
      const owed = parseDollars(amount);
      if (owed === null || owed <= 0) throw new Error("Enter what you owe now, like 18500.");
      const bp = parseRate(rate);
      if (bp === null) throw new Error("Enter the interest rate as a percent, like 6.5.");
      const pay = payment.trim() ? parseDollars(payment) : 0;
      if (pay === null || pay < 0) throw new Error("Enter the monthly payment as a number, like 450.");
      const m = months.trim() ? parseInt(months, 10) : null;
      if (m !== null && !(m > 0)) throw new Error("Enter months left as a whole number, like 48.");
      await addDebt({ name, kind: valueKind, owedCents: owed, aprBp: bp, paymentCents: pay, termMonths: m }, invoke);
      return `${name.trim()} added: ${formatCents(owed, { whole: true })} owed. It now shows on Net worth and Loans.`;
    });
  }

  const placeholders: Record<string, string> = {
    Property: "Our house on Elm St",
    Vehicle: "2019 Honda Civic",
    "Precious metals": "Silver coins",
    Collectible: "Baseball cards",
    "Other asset": "Shares in a friend's company",
    Mortgage: "Home mortgage",
    "Credit card": "Store card",
    "Auto loan": "Truck loan",
    "Student loan": "Federal student loans",
    "Personal loan": "Credit union loan",
    HELOC: "Home equity line",
    "Medical debt": "Hospital payment plan",
    "Family loan": "Loan from Mom",
    "Other debt": "Taxes owed",
  };
</script>

<div class="tb-scrim add-scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="tb-modal add" role="dialog" aria-modal="true" aria-labelledby="add-title" data-testid={`add-picker-${mode}`}>
    <header>
      {#if tile}
        <button type="button" class="ghost" onclick={back} data-testid="add-back">← All choices</button>
      {/if}
      <h2 id="add-title">{tile ? tile.title : title}</h2>
      <button type="button" class="ghost close" aria-label="Close" onclick={onclose}>✕</button>
    </header>

    {#if !tile}
      {#if done}<p class="done" role="status" data-testid="add-done">{done} Add another, or close.</p>{/if}
      <div class="grid">
        {#each tiles as t (t.id)}
          <button type="button" class="tile" class:wide={t.size === "wide"} onclick={() => pick(t)} data-testid={`tile-${t.id}`}>
            <span class="words">
              <b>{t.title}</b>
              <span class="blurb">{t.blurb}</span>
              {#if t.tag}<span class="tag" class:online={t.tag.startsWith("Goes online")}>{t.tag}</span>{/if}
            </span>
            <AddArt name={t.art} />
          </button>
        {/each}
      </div>
      <p class="foot">
        {#if mode === "asset"}
          Owe money on something? <button type="button" class="link" onclick={() => { mode = "debt"; done = ""; }} data-testid="switch-debt">Add a debt</button> instead.
        {:else}
          Want to add something you own? <button type="button" class="link" onclick={() => { mode = "asset"; done = ""; }} data-testid="switch-asset">Add an account or asset</button> instead.
        {/if}
        You can change any value later on Net worth.
      </p>
    {:else}
      <form class="form" class:wide={form === "mortgage"} onsubmit={(e) => e.preventDefault()}>
        {#if form === "balance"}
          <p class="muted">For an account with no statements in Golden. Its balance counts on Net worth now; update it any time on Net worth. If you later import its statements, use the same name.</p>
          <label>Name <input bind:value={name} placeholder="Credit union savings" data-plain data-testid="f-name" /></label>
          <label>Kind
            <select bind:value={accountKind} data-testid="f-account-kind">{#each ACCOUNT_KINDS as k}<option value={k}>{k}</option>{/each}</select>
          </label>
          <label>Balance now <input bind:value={amount} inputmode="decimal" placeholder="Dollars" data-testid="f-amount" /></label>
          <div class="btns"><button type="button" class="primary" disabled={busy} onclick={saveBalance} data-testid="f-save">Add account</button></div>
        {:else if form === "ticker"}
          <p class="muted">Golden doesn't look up prices, so type today's price. Holdings show on Investments for the fee and mix check-up. Net worth counts the account's balance, so also add the account under Account balance if it isn't there yet.</p>
          <div class="pair">
            <label>Ticker <input bind:value={ticker} placeholder="VTI" data-plain data-testid="f-ticker" /></label>
            <label>Shares <input bind:value={shares} inputmode="decimal" placeholder="Number" data-plain data-testid="f-shares" /></label>
            <label>Price per share <input bind:value={price} inputmode="decimal" placeholder="Dollars" data-testid="f-price" /></label>
          </div>
          <div class="pair">
            <label>Mostly
              <select bind:value={assetClass}><option value="stock">Stocks</option><option value="bond">Bonds</option><option value="cash">Cash</option><option value="other">Other</option></select>
            </label>
            <label class="check"><input type="checkbox" bind:checked={singleStock} /> One company, not a fund</label>
          </div>
          {#if tickerTotal !== null}<p class="sum" data-testid="ticker-total">Worth {formatCents(tickerTotal, { whole: true })} at that price.</p>{/if}
          <div class="btns"><button type="button" class="primary" disabled={busy} onclick={saveTicker} data-testid="f-save">Add holding</button></div>
        {:else if form === "value" || form === "estimate"}
          {#if form === "estimate"}
            <p class="muted">Describe it in a few words and the AI gives a rough range. It's an estimate, not an appraisal: check it and change the value as you like. Only the words you type are sent, to the AI chosen in Settings, AI.</p>
            <label>What is it
              <select bind:value={valueKind} data-testid="f-value-kind">{#each ESTIMATE_KINDS as k}<option value={k}>{k}</option>{/each}</select>
            </label>
            <label>Describe it <input bind:value={describe} placeholder="2019 Honda Civic EX, 60,000 miles, good shape" data-plain data-testid="f-describe" /></label>
            <div class="btns"><button type="button" disabled={busy} onclick={askEstimate} data-testid="f-estimate">{busy ? "Estimating…" : "Estimate its value"}</button></div>
          {:else if fixedKind === "Precious metals"}
            <label>Kind
              <select bind:value={valueKind}><option>Precious metals</option><option>Collectible</option></select>
            </label>
          {/if}
          {#if estimate}
            <div class="estimate" data-testid="estimate-range">
              <span class="tag">AI estimate</span>
              <p>Somewhere between <b>{formatCents(estimate.lowCents, { whole: true })}</b> and <b>{formatCents(estimate.highCents, { whole: true })}</b>, most likely about <b>{formatCents(estimate.likelyCents, { whole: true })}</b>.</p>
              {#if estimate.basis}<p class="muted">{estimate.basis}</p>{/if}
              <div class="btns">
                <button type="button" onclick={() => useEstimate(estimate!.lowCents)}>Use low</button>
                <button type="button" onclick={() => useEstimate(estimate!.likelyCents)} data-testid="use-likely">Use likely</button>
                <button type="button" onclick={() => useEstimate(estimate!.highCents)}>Use high</button>
              </div>
            </div>
          {/if}
          {#if form === "value" || estimate}
            <label>Name <input bind:value={name} placeholder={placeholders[valueKind] ?? ""} data-plain data-testid="f-name" /></label>
            <label>Value now <input bind:value={amount} inputmode="decimal" placeholder="Dollars" data-testid="f-amount" /></label>
            {#if form === "value"}
              <p class="muted small">Not sure? <button type="button" class="link" onclick={toEstimate} data-testid="to-estimate">Get an AI estimate</button>.</p>
            {/if}
            <div class="btns"><button type="button" class="primary" disabled={busy} onclick={saveValue} data-testid="f-save">Add to what I own</button></div>
          {/if}
        {:else if form === "debt"}
          <p class="muted">What you owe now, with its rate and payment, so Loans can plan the payoff. Leave the payment blank and give months left to work it out.</p>
          <label>Name <input bind:value={name} placeholder={placeholders[valueKind] ?? ""} data-plain data-testid="f-name" /></label>
          <div class="pair">
            <label>Owed now <input bind:value={amount} inputmode="decimal" placeholder="Dollars" data-testid="f-amount" /></label>
            <label>Interest rate % <input bind:value={rate} inputmode="decimal" placeholder="Percent" data-plain data-testid="f-rate" /></label>
          </div>
          <div class="pair">
            <label>Monthly payment <input bind:value={payment} inputmode="decimal" placeholder="Dollars" data-testid="f-payment" /></label>
            <label>Months left <input bind:value={months} inputmode="numeric" placeholder="Months" data-plain data-testid="f-months" /></label>
          </div>
          {#if debtPreview}<p class="sum" data-testid="debt-preview">{debtPreview}</p>{/if}
          <div class="btns"><button type="button" class="primary" disabled={busy} onclick={saveDebt} data-testid="f-save">Add debt</button></div>
        {:else if form === "mortgage"}
          <MortgageForm {invoke} onadded={(msg) => { done = msg; tile = null; onadded?.(); }} />
        {:else if form === "connected"}
          <p class="muted">Cards and loans from a linked bank or an imported statement are added for you, with their balances kept up to date. Then set each one's rate and payment on Loans.</p>
          <div class="btns">
            <button type="button" onclick={() => { onnavigate?.("Banks"); onclose(); }}>Link a bank</button>
            <button type="button" onclick={() => { onnavigate?.("Documents"); onclose(); }}>Import a statement</button>
            <button type="button" onclick={() => { onnavigate?.("Loans"); onclose(); }}>Go to Loans</button>
          </div>
        {/if}
        {#if error}<p class="err" role="alert" data-testid="add-error">{error}</p>{/if}
      </form>
    {/if}
  </div>
</div>

<style>
  .add-scrim { z-index: 55; }
  .add { grid-template-columns: 1fr; grid-template-rows: auto 1fr auto; width: min(820px, 100%); height: auto; max-height: 100%; overflow: auto; padding: 0 22px 18px; }
  header { display: flex; align-items: center; gap: 10px; padding: 18px 0 12px; position: sticky; top: 0; background: var(--raised); z-index: 1; }
  h2 { margin: 0; font-size: 20px; flex: 1; color: var(--ink); text-transform: none; letter-spacing: 0; font-weight: 650; }
  .ghost { background: none; border: none; color: var(--muted); cursor: pointer; padding: 4px 6px; border-radius: var(--r-sm); }
  .ghost:hover { background: var(--hover); color: var(--ink); }
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px; }
  .tile { all: unset; box-sizing: border-box; cursor: pointer; display: flex; flex-direction: column; justify-content: space-between; gap: 8px; min-height: 148px; padding: 16px; border-radius: 16px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); transition: box-shadow 0.15s, transform 0.15s; }
  .tile:hover { box-shadow: var(--sheen), var(--elev-2), 0 0 0 1.5px color-mix(in srgb, var(--accent) 55%, transparent); transform: translateY(-2px); }
  .tile:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .tile.wide { grid-column: span 2; flex-direction: row; align-items: stretch; }
  .tile.wide .words { align-self: flex-start; max-width: 70%; }
  .tile.wide .words { flex: 1; }
  .tile :global(.art) { align-self: flex-end; }
  .words { display: grid; gap: 4px; align-content: start; }
  .words b { font-size: 14px; color: var(--ink); }
  .blurb { font-size: 12.5px; color: var(--body); line-height: 1.35; }
  .tag { justify-self: start; font-size: 11px; padding: 1px 7px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--ink); font-weight: 600; margin-top: 2px; }
  .tag.online { background: var(--sunken); color: var(--body); box-shadow: var(--well); }
  .foot { font-size: 12.5px; color: var(--muted); margin: 14px 0 0; }
  .link { all: unset; cursor: pointer; color: var(--ink); text-decoration: underline; text-underline-offset: 2px; }
  .done { margin: 0 0 12px; padding: 8px 12px; border-radius: var(--r-md); background: color-mix(in srgb, var(--ok) 14%, transparent); color: var(--ok); font-size: 13px; }
  .form { display: grid; gap: 12px; max-width: 560px; padding-bottom: 6px; }
  .form.wide { max-width: none; }
  .form label { display: grid; gap: 4px; font-size: 12.5px; color: var(--body); }
  .form label.check { display: flex; align-items: center; gap: 6px; align-self: end; padding-bottom: 6px; }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 10px; }
  .muted { color: var(--muted); font-size: 13px; margin: 0; line-height: 1.45; }
  .small { font-size: 12.5px; }
  .sum { margin: 0; font-size: 13px; color: var(--ink); }
  .btns { display: flex; gap: 8px; flex-wrap: wrap; }
  .estimate { background: var(--sunken); box-shadow: var(--well); border-radius: 14px; padding: 12px; display: grid; gap: 8px; }
  .estimate p { margin: 0; font-size: 13px; color: var(--ink); }
  .err { color: var(--danger); margin: 0; font-size: 13px; }
  @media (max-width: 720px) { .grid { grid-template-columns: repeat(2, 1fr); } }
</style>
