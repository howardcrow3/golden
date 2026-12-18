<script lang="ts">
  // Setup, stage 3: the home. What it's worth on top, the mortgage under it, and the equity as a
  // big bubble with the house filling up behind it. Saves as you type.
  import { getHousehold, listAccounts, saveHousehold, type HomeRow, type Household, type Invoke } from "../api";
  import { formatCents, parseDollars } from "../money";

  let { invoke }: { invoke?: Invoke } = $props();
  let loaded: Household | null = null;
  let h = $state<Household | null>(null);
  let value = $state("");
  let owed = $state("");
  let rate = $state("");
  let paidOff = $state("");
  /** The mortgage's name when a statement found it. */
  let lender = $state("");
  let error = $state("");
  let saved = $state("");
  const thisYear = new Date().getFullYear();

  $effect(() => {
    (async () => {
      try {
        const [hh, accounts] = await Promise.all([getHousehold(invoke), listAccounts(invoke).catch(() => [])]);
        loaded = hh;
        h = structuredClone(hh);
        const home = hh.home;
        // A mortgage from the statements fills in what's still owed.
        const mortgage = accounts.find((a) => /mortgage/i.test(a.kind) || /mortgage/i.test(a.name));
        lender = mortgage?.name ?? "";
        const owedCents = home?.mortgageBalanceCents || (mortgage ? Math.abs(mortgage.balanceCents) : 0);
        value = home?.valueCents ? String(Math.round(home.valueCents / 100)) : "";
        owed = owedCents ? String(Math.round(owedCents / 100)) : "";
        rate = home?.mortgageRateBp ? String(home.mortgageRateBp / 100) : "";
        paidOff = home?.mortgageYearsLeft ? String(thisYear + home.mortgageYearsLeft) : "";
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  let valueCents = $derived(parseDollars(value) ?? 0);
  let owedCents = $derived(parseDollars(owed) ?? 0);
  let equity = $derived(Math.max(0, valueCents - owedCents));
  let share = $derived(valueCents > 0 ? Math.min(1, equity / valueCents) : 0);

  async function save() {
    if (!h || valueCents <= 0) return;
    error = "";
    const prev = h.home;
    const home: HomeRow = {
      basisCents: prev?.basisCents || valueCents,
      sellYear: prev?.sellYear ?? null,
      sellingCostBp: prev?.sellingCostBp ?? 600,
      replacementCostCents: prev?.replacementCostCents ?? 0,
      rentAfterCents: prev?.rentAfterCents ?? 0,
      valueCents,
      mortgageBalanceCents: owedCents,
      mortgageRateBp: Math.round((Number(rate) || 0) * 100),
      mortgageYearsLeft: Math.max(0, (Number(paidOff) || thisYear) - thisYear),
    };
    h.home = home;
    try {
      await saveHousehold($state.snapshot(h), invoke, loaded);
      loaded = structuredClone($state.snapshot(h));
      saved = "Saved";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<div class="home">
  <div class="fields">
    <p class="k">What it's worth</p>
    <label class="worth">Your best guess is fine
      <span class="dollar"><span aria-hidden="true">$</span><input bind:value={value} onchange={save} inputmode="numeric" placeholder="Dollars" aria-label="What the home is worth" /></span>
    </label>
    <p class="k mort"><span>Mortgage{lender ? ` · ${lender}` : ""}</span>{#if lender}<span class="tag">From your statements</span>{/if}</p>
    <div class="row">
      <label>Still owed<span class="dollar"><span aria-hidden="true">$</span><input bind:value={owed} onchange={save} inputmode="numeric" placeholder="Dollars" aria-label="Mortgage still owed" /></span></label>
      <label>Rate<input bind:value={rate} onchange={save} inputmode="decimal" placeholder="Percent" aria-label="Mortgage rate, percent" /></label>
      <label>Paid off in<input bind:value={paidOff} onchange={save} inputmode="numeric" placeholder="Year" aria-label="Year the mortgage is paid off" /></label>
    </div>
    {#if saved}<p class="ok" role="status">{saved}</p>{/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </div>
  <div class="bubble" data-testid="equity-bubble" aria-label={valueCents ? `${formatCents(equity, { whole: true })} of equity, ${Math.round(share * 100)}% of the home` : "Add what the home is worth to see your equity"}>
    <svg class="house" viewBox="0 0 100 100" aria-hidden="true">
      <defs><clipPath id="setup-house"><path d="M50 12 L90 46 V90 H10 V46 Z" /></clipPath></defs>
      <rect clip-path="url(#setup-house)" x="0" y={90 - 78 * share} width="100" height={78 * share} fill="#d4a853" opacity=".35" />
      <path d="M50 12 L90 46 V90 H10 V46 Z" fill="none" stroke="#c99a3e" stroke-width="2" />
    </svg>
    <span class="ek">Your equity</span>
    <span class="eq">{valueCents ? formatCents(equity, { whole: true }) : "$—"}</span>
    <span class="eql">{valueCents ? `${Math.round(share * 100)}% of the home is yours` : "Add what it's worth"}</span>
    <span class="pill">Adds to net worth</span>
  </div>
</div>

<style>
  .home { display: grid; grid-template-columns: minmax(0, 1fr) 300px; gap: 28px; align-items: center; }
  @container (max-width: 640px) { .home { grid-template-columns: 1fr; } }
  .fields { display: flex; flex-direction: column; gap: 10px; }
  .k { margin: 0; font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  .k.mort { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 8px; padding-top: 16px; border-top: 1px solid var(--line); }
  .tag { font-size: 11.5px; font-weight: 600; letter-spacing: 0; text-transform: none; padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--body); }
  .worth input { font-size: 24px; font-weight: 700; height: 56px; }
  .dollar { display: flex; align-items: center; gap: 4px; }
  .dollar input { flex: 1; min-width: 0; }
  .row { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .row input { width: 100%; min-width: 0; height: 44px; }
  .bubble { position: relative; width: 300px; height: 300px; border-radius: 50%; background: radial-gradient(circle at 35% 30%, #f6ead0 0%, #ecd49a 60%, #e2c27a 100%); box-shadow: 0 18px 40px -18px rgba(150, 110, 30, .55); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; overflow: hidden; color: #1c1c1c; }
  .house { position: absolute; inset: 18% 18% 12%; width: 64%; height: 70%; }
  .ek { position: relative; font-size: 11.5px; font-weight: 700; letter-spacing: .12em; text-transform: uppercase; color: #7a5a12; }
  .eq { position: relative; font-size: 40px; font-weight: 700; letter-spacing: -.02em; font-variant-numeric: tabular-nums; }
  .eql { position: relative; font-size: 13.5px; color: #4a443c; }
  .pill { position: relative; margin-top: 6px; font-size: 12px; font-weight: 600; padding: 4px 10px; border-radius: 999px; background: #1c1c1c; color: #f1e3bd; }
  .ok { margin: 0; font-size: 12.5px; color: var(--ok); }
  .err { margin: 0; color: var(--danger); }
</style>
