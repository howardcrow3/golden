<script lang="ts">
  import { planSeparation, saveSeparation, separationView, type Invoke, type SeparationRow, type SeparationView } from "./api";
  import { formatCents, parseDollars } from "./money";

  /**
   * Plan a separation: who, when, your share of the accounts, spending afterward, support and
   * one-off costs. Every field starts at a labelled default, so the two-household picture shows
   * before anything is typed. Best tried as an alternate plan, to compare with things as they are.
   */
  let { invoke, people = [], onsaved }: { invoke?: Invoke; people?: { name: string }[]; onsaved?: () => void } = $props();

  let view = $state<SeparationView | null>(null);
  let loaded = $state(false);
  let error = $state("");
  let note = $state("");
  let busy = $state(false);
  // The form, as typed.
  let person = $state(1);
  let year = $state("");
  let keep = $state("");
  let spending = $state("");
  let costs = $state("");
  let alimony = $state("");
  let alimonyWho = $state<"pay" | "get">("pay");
  let alimonyUntil = $state("");
  let support = $state("");
  let supportWho = $state<"pay" | "get">("get");
  let withYou = $state(true);

  const money = (c: number | undefined) => (c ? formatCents(Math.abs(c), { whole: true }).replace("$", "") : "");

  function fill(v: SeparationView | null) {
    view = v;
    if (!v) return;
    const r = v.row;
    person = r.person;
    year = String(r.year);
    keep = r.keepBp == null ? "" : String(r.keepBp / 100);
    spending = r.spendingBp == null ? "" : String(r.spendingBp / 100);
    costs = money(r.costsCents);
    alimony = money(r.alimonyCents);
    alimonyWho = (r.alimonyCents ?? 0) < 0 ? "get" : "pay";
    alimonyUntil = r.alimonyUntil?.toString() ?? "";
    support = money(r.childSupportCents);
    supportWho = (r.childSupportCents ?? 0) > 0 ? "pay" : "get";
    withYou = r.childrenWithYou ?? true;
  }

  async function load() {
    try {
      fill(await separationView(invoke));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loaded = true;
    }
  }

  $effect(() => {
    load();
  });

  function pct(text: string, label: string, max: number): number | undefined {
    const t = text.trim().replace(/%$/, "");
    if (!t) return undefined;
    const n = Number(t);
    if (!Number.isFinite(n) || n < 0 || n > max) throw new Error(`${label}: enter a percentage from 0 to ${max}, or leave it empty.`);
    return Math.round(n * 100);
  }

  function dollars(text: string, label: string): number {
    const t = text.trim();
    if (!t) return 0;
    const c = parseDollars(t);
    if (c === null || c < 0) throw new Error(`${label}: enter a dollar amount, or leave it empty.`);
    return c;
  }

  function row(on: boolean): SeparationRow {
    const y = Number(year.trim());
    if (!/^\d{4}$/.test(year.trim())) throw new Error("Separation year: enter a year like 2028.");
    const r: SeparationRow = { on, person: Number(person), year: y, childrenWithYou: withYou };
    const k = pct(keep, "Your share of the accounts", 100);
    if (k !== undefined) r.keepBp = k;
    const s = pct(spending, "Your spending afterward", 150);
    if (s !== undefined) r.spendingBp = s;
    const c = dollars(costs, "Separation costs");
    if (c) r.costsCents = c;
    const a = dollars(alimony, "Alimony");
    if (a) r.alimonyCents = alimonyWho === "pay" ? a : -a;
    if (a && alimonyUntil.trim()) {
      if (!/^\d{4}$/.test(alimonyUntil.trim())) throw new Error("Alimony ends: enter a year, or leave it empty.");
      r.alimonyUntil = Number(alimonyUntil.trim());
    }
    const cs = dollars(support, "Child support");
    if (cs) r.childSupportCents = supportWho === "pay" ? cs : -cs;
    return r;
  }

  async function run(what: "alternate" | "this" | "remove") {
    error = "";
    note = "";
    busy = true;
    try {
      if (what === "alternate") {
        await planSeparation(row(true), invoke);
        note = "Made an alternate plan with the separation in it. Pick it in the plans panel on Retirement to compare.";
        window.dispatchEvent(new CustomEvent("golden:plans-changed"));
      } else {
        fill(await saveSeparation(what === "remove" ? null : row(true), invoke));
        note = what === "remove" ? "Separation taken out of this plan." : "Saved in the plan you are viewing.";
        window.dispatchEvent(new CustomEvent("golden:household-saved"));
        onsaved?.();
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const o = $derived(view?.outlook);
</script>

{#if loaded && view && o}
  <section class="tb-section" aria-label="Plan a separation" data-testid="separation">
    <h2>Plan a separation</h2>
    <p class="hint">See what a separation or divorce would mean for your plan: two households, your share of what you have, and any support. Try it as an alternate plan so your current plan stays as it is.{#if view.assumed} Golden's defaults are filled in; change any of them.{/if}</p>

    <div class="row">
      {#if people.length > 2}
        <label>From
          <select bind:value={person} aria-label="Partner">
            {#each people as p, i}{#if i > 0}<option value={i}>{p.name || `Person ${i + 1}`}</option>{/if}{/each}
          </select>
        </label>
      {/if}
      <label>In year <input bind:value={year} size="5" aria-label="Separation year" /></label>
      <label>Your share of accounts % <input bind:value={keep} size="5" placeholder="50" aria-label="Your share of accounts" /></label>
      <label>Your spending after, % of today's <input bind:value={spending} size="5" placeholder="71" aria-label="Your spending after" /></label>
      <label>Legal and moving costs <input bind:value={costs} size="9" placeholder="0" inputmode="numeric" aria-label="Separation costs" /></label>
    </div>
    <div class="row">
      <label>Alimony per year <input bind:value={alimony} size="9" placeholder="none" inputmode="numeric" aria-label="Alimony per year" /></label>
      <label>You
        <select bind:value={alimonyWho} aria-label="Alimony direction"><option value="pay">pay it</option><option value="get">receive it</option></select>
      </label>
      <label>Until <input bind:value={alimonyUntil} size="5" placeholder={year ? String(Number(year) + 4) : ""} aria-label="Alimony ends" /></label>
      <label>Child support per year <input bind:value={support} size="9" placeholder="none" inputmode="numeric" aria-label="Child support per year" /></label>
      <label>You
        <select bind:value={supportWho} aria-label="Child support direction"><option value="get">receive it</option><option value="pay">pay it</option></select>
      </label>
      <label class="check"><input type="checkbox" bind:checked={withYou} aria-label="Children live with you" /> Children live with me</label>
    </div>

    <div class="two" aria-label="The two households">
      <div class="side">
        <h3>You</h3>
        <p>Accounts <strong>{formatCents(o.yoursCents, { whole: true })}</strong></p>
        <p>Pay <strong>{formatCents(o.yourIncomeCents, { whole: true })}</strong> a year</p>
        <p>Spending <strong>{formatCents(o.yourSpendingCents, { whole: true })}</strong> a year</p>
        <p>Files as <strong>{o.filingAfter === "head_of_household" ? "head of household" : "single"}</strong></p>
        {#if o.supportCents !== 0}<p>{o.supportCents > 0 ? "Pays" : "Receives"} <strong>{formatCents(Math.abs(o.supportCents), { whole: true })}</strong> support a year</p>{/if}
      </div>
      <div class="side">
        <h3>{o.partner || "Your partner"}</h3>
        <p>Accounts <strong>{formatCents(o.theirsCents, { whole: true })}</strong></p>
        <p>Pay <strong>{formatCents(o.theirIncomeCents, { whole: true })}</strong> a year</p>
        <p>Spending <strong>{formatCents(o.theirSpendingCents, { whole: true })}</strong> a year</p>
      </div>
    </div>
    <p class="hint">From {o.year} the plan is yours alone: {o.partner || "your partner"}'s pay, pension and Social Security leave it, every account is split by your share, and you file {o.filingAfter === "head_of_household" ? "as head of household while a child lives with you" : "single"}. Alimony and child support are not taxed either way (divorces after 2018). Shown as of {o.year} in today's dollars; save to update.</p>

    <div class="actions">
      <button type="button" class="primary" onclick={() => run("alternate")} disabled={busy}>Try it as an alternate plan</button>
      <button type="button" onclick={() => run("this")} disabled={busy}>Save in the plan I'm viewing</button>
      {#if o.on}<button type="button" class="link" onclick={() => run("remove")} disabled={busy}>Take it out of this plan</button>{/if}
      {#if note}<span class="hint" role="status">{note}</span>{/if}
    </div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  .row { display: flex; gap: 12px; flex-wrap: wrap; align-items: end; margin: 8px 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  label.check { flex-direction: row; align-items: center; gap: 6px; }
  .hint { color: var(--muted); font-size: 13px; margin: 4px 0 8px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; margin: 10px 0; max-width: 560px; }
  .side { border: 1px solid var(--line, #e5e5e5); border-radius: var(--r-sm, 6px); padding: 8px 12px; }
  .side h3 { margin: 0 0 4px; font-size: 14px; }
  .side p { margin: 2px 0; font-size: 13px; }
  .actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .err { color: var(--bad); }
</style>
