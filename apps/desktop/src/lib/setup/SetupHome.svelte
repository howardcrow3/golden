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
    <label class="worth">What it's worth
      <span class="dollar"><span aria-hidden="true">$</span><input bind:value={value} onchange={save} inputmode="numeric" placeholder="Dollars" aria-label="What the home is worth" /></span>
    </label>
    <p class="sub">The mortgage{owedCents && !rate ? ", found in your statements" : ""}</p>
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
      <path d="M50 12 L90 46 V90 H10 V46 Z" fill="#e9dcb4" />
      <rect clip-path="url(#setup-house)" x="0" y={90 - 78 * share} width="100" height={78 * share} fill="#d4a853" />
    </svg>
    <span class="eq">{valueCents ? formatCents(equity, { whole: true }) : "$—"}</span>
    <span class="eql">{valueCents ? `${Math.round(share * 100)}% of the home is yours` : "Your equity"}</span>
    <span class="pill">Adds to net worth</span>
  </div>
</div>

<style>
  .home { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 28px; align-items: center; }
  @container (max-width: 640px) { .home { grid-template-columns: 1fr; } }
  .fields { display: flex; flex-direction: column; gap: 10px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .worth { font-size: 13px; font-weight: 600; color: var(--ink); }
  .worth input { font-size: 22px; font-weight: 700; height: 46px; }
  .dollar { display: flex; align-items: center; gap: 4px; }
  .dollar input { flex: 1; min-width: 0; }
  .sub { margin: 8px 0 0; font-size: 12.5px; font-weight: 600; color: var(--body); }
  .row { display: grid; grid-template-columns: 1.4fr 1fr 1fr; gap: 10px; }
  .row input { width: 100%; min-width: 0; }
  .bubble { position: relative; width: 280px; height: 280px; border-radius: 50%; background: var(--accent-soft); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; overflow: hidden; }
  .house { position: absolute; inset: 22% 20% 10%; width: 60%; height: 68%; opacity: .55; }
  .eq { position: relative; font-size: 34px; font-weight: 700; color: var(--ink); font-variant-numeric: tabular-nums; }
  .eql { position: relative; font-size: 13px; color: var(--ink); }
  .pill { position: relative; margin-top: 6px; font-size: 12px; font-weight: 600; padding: 4px 10px; border-radius: 999px; background: var(--ink); color: var(--accent-soft); }
  .ok { margin: 0; font-size: 12.5px; color: var(--ok); }
  .err { margin: 0; color: var(--danger); }
</style>
