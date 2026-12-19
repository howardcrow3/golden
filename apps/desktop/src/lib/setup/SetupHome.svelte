<script lang="ts">
  // Setup, stage 3: the home. What it's worth on top, the mortgage under it, and the equity as a
  // big bubble with the house filling up behind it. Saves as you type.
  import AddArt from "../AddArt.svelte";
  import { getHousehold, getRecurring, listAccounts, saveHousehold, type HomeRow, type Household, type Invoke } from "../api";
  import { formatCents, parseDollars } from "../money";
  import { onAdded, openAddPicker } from "../addPickerState.svelte";

  import { billRows, isMortgage, merchantName, perMonth, recurringWindow } from "./setupData";
  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  /** A rent payment seen in the statements, so renters are told they can skip this step. */
  let rent = $state("");
  /** Mortgage payments seen in the statements (the bills step sends them here). */
  let payments = $state<{ name: string; monthlyCents: number }[]>([]);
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
  /** Other homes (a rental, a cabin) added as property accounts; each counts in net worth on its own. */
  let others = $state<{ id: number; name: string; balanceCents: number }[]>([]);
  async function loadOthers() {
    const all = await listAccounts(invoke).catch(() => []);
    others = all.filter((a) => a.kind === "property");
  }
  $effect(() => {
    loadOthers();
    return onAdded(loadOthers);
  });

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
        const rec = await getRecurring(...recurringWindow(), invoke).catch(() => []);
        payments = billRows(rec).filter(isMortgage).map((r) => ({ name: merchantName(r.payee), monthlyCents: perMonth(r.yearlyCents) }));
        if (!mortgage) {
          const r = rec.find((x) => x.typicalCents < 0 && (/^rent$/i.test(x.category ?? "") || /\brent\b/i.test(x.payee)));
          rent = r ? merchantName(r.payee) : "";
        }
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
  let share = $derived(valueCents > 0 ? Math.max(0, Math.min(1, equity / valueCents)) : 0);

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
    <p class="k mort"><span>Mortgage{lender ? ` · ${lender}` : ""}</span>{#if lender}<span class="tag">From your statements</span>{:else if payments.length}<span class="tag">Payments found</span>{:else}<span class="tag none">None found in your statements</span>{/if}</p>
    {#if !lender && payments.length}
      <p class="hint">
        Golden sees mortgage {payments.length === 1 ? "payments" : "payments to"} {payments.map((p) => `${p.name} (${formatCents(p.monthlyCents, { whole: true })} a month)`).join(" and ")}. Type what's still owed{payments.length > 1 ? " on all of them" : ""}, or
        <button type="button" class="inl" onclick={() => onnavigate?.("Documents")}>add the mortgage {payments.length === 1 ? "statement" : "statements"}</button> and Golden fills it in.
      </p>
    {:else if !lender}
      <p class="hint">
        {#if rent}Golden sees rent going to {rent}. If you rent, choose <b>We rent</b> below and skip this.{:else}Own it outright? Leave these blank. Still paying it off? Type what's owed, or{/if}
        {#if !rent}<button type="button" class="inl" onclick={() => onnavigate?.("Documents")}>add a mortgage statement</button> and Golden fills it in.{/if}
      </p>
    {/if}
    <div class="row">
      <label>Still owed<span class="dollar"><span aria-hidden="true">$</span><input bind:value={owed} onchange={save} inputmode="numeric" placeholder="Dollars" aria-label="Mortgage still owed" /></span></label>
      <label>Rate<input bind:value={rate} onchange={save} inputmode="decimal" placeholder="Percent" aria-label="Mortgage rate, percent" /></label>
      <label>Paid off in<input bind:value={paidOff} onchange={save} inputmode="numeric" placeholder="Year" aria-label="Year the mortgage is paid off" /></label>
    </div>
    {#if others.length}
      <ul class="others" aria-label="Other homes">
        {#each others as o (o.id)}<li><span>{o.name}</span><span>{formatCents(o.balanceCents, { whole: true })}</span></li>{/each}
      </ul>
    {/if}
    <button type="button" class="another" onclick={() => openAddPicker("asset", "home")}>+ Add another home</button>
    {#if saved}<p class="ok" role="status">{saved}</p>{/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </div>
  <div class="bubble" data-testid="equity-bubble" aria-label={valueCents ? `${formatCents(equity, { whole: true })} of equity, ${Math.round(share * 100)}% of the home` : "Add what the home is worth to see your equity"}>
    <span class="level" style={`height: ${Math.round(share * 100)}%`} aria-hidden="true"></span>
    <span class="art"><AddArt name="home" /></span>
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
  /* The home drawn as on the Real estate tile of the Add picker, and the share that is yours filling the circle from below. */
  .art { position: relative; margin-bottom: 2px; }
  .art :global(.art) { width: 104px; height: 81px; }
  .art :global(.blob) { fill: #fff8e6; opacity: .7; }
  .level { position: absolute; left: 0; right: 0; bottom: 0; background: linear-gradient(180deg, rgba(212, 168, 83, .28), rgba(212, 168, 83, .42)); border-top: 1px solid rgba(255, 255, 255, .5); transition: height .8s cubic-bezier(.3, .7, .2, 1); }
  .ek { position: relative; font-size: 11.5px; font-weight: 700; letter-spacing: .12em; text-transform: uppercase; color: #7a5a12; }
  .eq { position: relative; font-size: 40px; font-weight: 700; letter-spacing: -.02em; font-variant-numeric: tabular-nums; }
  .eql { position: relative; font-size: 13.5px; color: #4a443c; }
  .pill { position: relative; margin-top: 6px; font-size: 12px; font-weight: 600; padding: 4px 10px; border-radius: 999px; background: #1c1c1c; color: #f1e3bd; }
  .tag.none { background: var(--sunken); color: var(--muted); }
  .hint { margin: -2px 0 2px; font-size: 12.5px; line-height: 1.5; color: var(--muted); }
  .inl { all: unset; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); text-decoration: underline; cursor: pointer; }
  .others { list-style: none; margin: 4px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .others li { display: flex; justify-content: space-between; font-size: 13px; color: var(--body); padding: 8px 12px; border-radius: 10px; background: var(--sunken); }
  .another { align-self: flex-start; border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; margin-top: 4px; font-size: 13px; color: var(--muted); cursor: pointer; }
  .another:hover { color: var(--ink); background: none; text-decoration: underline; }
  .ok { margin: 0; font-size: 12.5px; color: var(--ok); }
  .err { margin: 0; color: var(--danger); }
</style>
