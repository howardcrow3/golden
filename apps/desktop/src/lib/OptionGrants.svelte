<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { addOptionsToPlan, deleteOptionGrant, optionGrants, optionsSummary, saveOptionGrant, type Invoke, type OptionKind, type OptionsSummary, type StoredGrant } from "./api";
  import { formatCents, parseDollars } from "./money";
  import { Autosave } from "./autosave.svelte";

  let { invoke }: { invoke?: Invoke } = $props();
  let summary = $state<OptionsSummary | null>(null);
  let stored = $state<StoredGrant[]>([]);
  let error = $state("");
  let note = $state("");
  /** Index being edited; -1 is a new grant, null is no form. */
  let editing = $state<number | null>(null);
  let f = $state({ name: "", kind: "iso" as OptionKind, shares: "", strike: "", grantDate: "", cliff: "12", vest: "48", exercised: "0", price: "" });

  async function load() {
    try {
      const s = await optionsSummary(invoke);
      summary = s && Array.isArray(s.grants) ? s : null;
      const g = await optionGrants(invoke);
      stored = Array.isArray(g) ? g : [];
    } catch {
      summary = null;
    }
  }
  $effect(() => {
    track("accounts", "household");
    load();
  });

  function edit(i: number) {
    error = "";
    note = "";
    const g = stored[i];
    f = g
      ? { name: g.name, kind: g.kind, shares: String(g.shares), strike: (g.strikeCents / 100).toFixed(2), grantDate: g.grantDate, cliff: String(g.cliffMonths), vest: String(g.vestMonths), exercised: String(g.exercised), price: (g.priceCents / 100).toFixed(2) }
      : { name: "", kind: "iso", shares: "", strike: "", grantDate: "", cliff: "12", vest: "48", exercised: "0", price: "" };
    editing = g ? i : -1;
    if (g) autosave.state = "idle";
    else autosave.draft();
  }

  /** The grant form saves as you type (no Save button); a new grant is a draft until its numbers are in. */
  const autosave = new Autosave(save, { draft: true });

  async function save(): Promise<boolean> {
    error = "";
    if (editing === null) return false;
    const strike = parseDollars(f.strike);
    const price = parseDollars(f.price);
    const whole = (s: string) => (/^\d+$/.test(s.trim()) ? parseInt(s, 10) : NaN);
    const shares = whole(f.shares);
    if (!f.shares.trim() || !f.strike.trim() || !f.price.trim()) return false;
    if (strike === null || price === null || !Number.isFinite(shares)) throw new Error("Enter the shares, the strike price and what a share is worth now as numbers.");
    const grant: StoredGrant = { name: f.name.trim(), kind: f.kind, shares, strikeCents: strike, grantDate: f.grantDate.trim(), cliffMonths: whole(f.cliff) || 0, vestMonths: whole(f.vest) || 0, exercised: whole(f.exercised) || 0, priceCents: price };
    const wasNew = editing === -1;
    summary = await saveOptionGrant(wasNew ? null : editing, grant, invoke);
    await load();
    // A new grant is appended; later edits change it in place.
    if (wasNew && editing === -1) editing = stored.length - 1;
    return true;
  }

  async function done() {
    if (autosave.pending) await autosave.flush();
    if (autosave.state !== "error") editing = null;
  }

  async function remove(i: number) {
    try {
      summary = await deleteOptionGrant(i, invoke);
      editing = null;
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function toPlan() {
    error = "";
    try {
      const n = await addOptionsToPlan(invoke);
      note = n === 0 ? "No future vests with a spread to add." : `Added ${n} ${n === 1 ? "year" : "years"} of option income to your plan, as if each vest is exercised and sold. Adding again replaces them.`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const money = (c: number) => formatCents(c, { whole: true });
</script>

{#if summary}
  <div class="opts" data-testid="option-grants">
    <h3>Stock options (ISO and NSO)</h3>
    {#each summary.grants as g}
      <div class="grant" data-testid="grant-row">
        <p>
          <b>{g.name}</b> <span class="muted">· {g.kind.toUpperCase()}</span><br />
          {g.vested.toLocaleString()} vested ({g.exercisable.toLocaleString()} not yet exercised, spread {money(g.exercisableSpreadCents)}), {g.unvested.toLocaleString()} still to vest.
          {#if g.nextVest}Next: {g.nextVestShares.toLocaleString()} on {g.nextVest}.{/if}
        </p>
        {#if g.years.length}
          <table>
            <thead><tr><th>Year</th><th>Vesting</th><th>Spread at today's price</th></tr></thead>
            <tbody>{#each g.years as y}<tr><td>{y.year}</td><td class="num">{y.shares.toLocaleString()}</td><td class="num">{money(y.spreadCents)}</td></tr>{/each}</tbody>
          </table>
        {/if}
        <button class="link" onclick={() => edit(g.index)}>Change</button>
        <button class="link" aria-label={`Remove ${g.name}`} onclick={() => remove(g.index)}>Remove</button>
      </div>
    {/each}
    {#if summary.amt}
      <p class="hint" data-testid="amt-hint">
        AMT: with {money(summary.amt.wagesCents)} of wages you could exercise and hold about {money(summary.amt.freeSpreadCents)} of ISO spread this year without owing AMT.
        {#if summary.amt.amtIfAllCents > 0}Exercising and holding every vested ISO ({money(summary.amt.isoSpreadCents)} of spread) would add about {money(summary.amt.amtIfAllCents)} of AMT.{:else if summary.amt.isoSpreadCents > 0}All your vested ISOs ({money(summary.amt.isoSpreadCents)} of spread) fit inside that.{/if}
        Sold the same year, ISOs are taxed like NSOs instead.
      </p>
    {/if}
    {#if editing !== null}
      <div class="row" data-testid="grant-form" oninput={() => autosave.schedule()} onchange={() => autosave.schedule()}>
        <label>Name <input aria-label="Grant name" bind:value={f.name} placeholder="Acme 2025" /></label>
        <label>Type <select aria-label="Option type" bind:value={f.kind}><option value="iso">ISO</option><option value="nso">NSO</option></select></label>
        <label>Shares <input aria-label="Grant shares" bind:value={f.shares} inputmode="numeric" /></label>
        <label>Strike $ <input aria-label="Strike price" bind:value={f.strike} inputmode="decimal" /></label>
        <label>Share worth now $ <input aria-label="Share price now" bind:value={f.price} inputmode="decimal" /></label>
        <label>Grant date <input aria-label="Grant date" type="date" bind:value={f.grantDate} /></label>
        <label>Cliff (months) <input aria-label="Cliff months" bind:value={f.cliff} inputmode="numeric" /></label>
        <label>Vesting (months) <input aria-label="Vesting months" bind:value={f.vest} inputmode="numeric" /></label>
        <label>Exercised <input aria-label="Shares exercised" bind:value={f.exercised} inputmode="numeric" /></label>
        <span class="state" data-testid="grant-save-state">{autosave.state === "draft" ? "Draft: add the shares, strike and price" : autosave.state === "saving" ? "Saving…" : autosave.state === "saved" ? "Saved" : ""}</span>
        <button class="link" onclick={done}>Done</button>
      </div>
    {:else}
      <p>
        <button onclick={() => edit(-1)}>Add an option grant</button>
        {#if summary.grants.length}<button onclick={toPlan}>Add vests to my plan</button>{/if}
      </p>
    {/if}
    {#if note}<p class="ok" role="status">{note}</p>{/if}
    {#if error || autosave.state === "error"}<p class="err" role="alert">{error || autosave.error}</p>{/if}
  </div>
{/if}

<style>
  .opts { margin-top: 12px; }
  h3 { margin: 12px 0 4px; font-size: 14px; }
  .grant { border-bottom: 1px solid var(--line); padding: 6px 0; }
  .row { display: flex; gap: 12px; align-items: end; flex-wrap: wrap; }
  .state { font-size: 12px; color: var(--muted); align-self: center; }
  label { display: inline-flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  input { width: 110px; }
  table { border-collapse: collapse; margin: 4px 0; font-size: 13px; }
  th, td { text-align: left; padding: 2px 12px 2px 0; }
  .muted, .hint { color: var(--muted); }
  .hint { font-size: 13px; }
  .err { color: var(--bad); }
  .link { background: none; border: none; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; margin-right: 8px; }
</style>
