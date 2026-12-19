<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { getDebtPlan, setDebtTerms, type DebtPlan, type DebtRow, type Invoke, type Payoff } from "./api";
  import { formatCents, parseDollars } from "./money";
  import { markFor } from "./logos";
  import Logo from "./Logo.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { iconFor } from "../turtlebox/tb-icon";
  import { hue, type CardGroup, type CardItem } from "../turtlebox/tb-cards";
  import { Autosave } from "./autosave.svelte";
  import { paymentsLine } from "./allAccounts";

  // Loans in Design 2.0: three headline tiles, the payoff strategies, then every debt on the card list.
  // A debt opens in place to edit its rate and minimum; one with no terms yet opens by itself.
  let { invoke }: { invoke?: Invoke } = $props();
  let plan = $state<DebtPlan | null>(null);
  let extra = $state("0");
  let rates = $state<Record<string, string>>({});
  let mins = $state<Record<string, string>>({});
  let error = $state("");
  let open = $state<string | number | null>(null);
  let strategy = $state<"avalanche" | "snowball">("avalanche");

  async function load() {
    const cents = parseDollars(extra);
    if (cents === null || cents < 0) {
      error = "Enter the extra monthly payment as a number, like 200.";
      return;
    }
    error = "";
    try {
      const p = await getDebtPlan(cents, invoke);
      plan = p;
      for (const d of p.debts) {
        rates[d.name] ??= d.hasTerms ? (d.aprBp / 100).toFixed(2) : "";
        mins[d.name] ??= d.hasTerms ? (d.minCents / 100).toFixed(2) : "";
        saver(d.name);
      }
      if (open === null) open = p.debts.find((d) => !d.hasTerms)?.name ?? null;
    } catch {
      plan = null;
    }
  }
  $effect(() => {
    track("accounts", "goals");
    load();
  });

  // Terms save as you type (no Save button): once both are valid, a moment after typing stops.
  const savers = new Map<string, Autosave>();
  function saver(name: string): Autosave {
    let a = savers.get(name);
    if (!a) {
      a = new Autosave(() => save(name), { draft: true });
      savers.set(name, a);
    }
    return a;
  }

  async function save(name: string): Promise<boolean> {
    error = "";
    const r = (rates[name] ?? "").trim();
    const m = (mins[name] ?? "").trim();
    if (r === "" || m === "") return false;
    const rate = parseFloat(r);
    const min = parseDollars(m);
    if (!Number.isFinite(rate) || rate < 0 || min === null || min < 0) {
      error = `Enter ${name}'s yearly interest rate (like 22.99) and monthly minimum (like 90).`;
      return false;
    }
    await setDebtTerms(name, Math.round(rate * 100), min, invoke);
    await load();
    return true;
  }

  const months = (p: Payoff) => (p.feasible ? `${p.months} months` : "never at these payments");
  const whole = (c: number) => formatCents(c, { whole: true });
  /** "Mar 2029": the month a payoff lands, counted from this month. */
  function landing(n: number): string {
    const d = new Date();
    d.setDate(1);
    d.setMonth(d.getMonth() + n);
    return d.toLocaleDateString("en-US", { month: "short", year: "numeric" });
  }

  let chosen = $derived(plan ? (strategy === "avalanche" ? plan.avalanche : plan.snowball) : null);
  let total = $derived(plan ? plan.debts.reduce((a, d) => a + d.balanceCents, 0) : 0);
  let byName = $derived(new Map((plan?.debts ?? []).map((d) => [d.name, d])));
  let groups = $derived<CardGroup[]>(
    plan
      ? [
          {
            key: "debts",
            title: "What you owe",
            total: whole(total),
            note: chosen?.feasible ? `Debt-free ${landing(chosen.months)}` : undefined,
            noteTone: "ok",
            items: plan.debts.map((d: DebtRow): CardItem => {
              const done = chosen?.order.find((o) => o.name === d.name);
              return {
                key: d.name,
                title: d.name,
                details: d.needs ? [d.needs, ...(d.payments ? [paymentsLine(d.payments)!] : [])] : d.hasTerms ? [`${(d.aprBp / 100).toFixed(2)}% APR`, `${whole(d.minCents)} a month minimum`] : ["Add the rate and minimum"],
                chip: d.needs ? { label: "Needs a statement", tone: "warn" } : d.hasTerms ? undefined : { label: "Needs terms", tone: "warn" },
                amount: d.payments && d.balanceCents === 0 ? "Balance unknown" : whole(d.balanceCents),
                amountNote: done && chosen?.feasible ? `Paid off ${landing(done.month)}` : undefined,
              };
            }),
          },
        ]
      : [],
  );
</script>

{#snippet lead(item: CardItem)}
  {#if markFor(item.title).brand}
    <Logo name={item.title} size={28} />
  {:else}
    <span class="medal" style={`--h:${hue(item.title)}`}><TbIcon name={iconFor(item.title)} weight="duotone" /></span>
  {/if}
{/snippet}

{#snippet detail(item: CardItem)}
  {@const d = byName.get(String(item.key))}
  {#if d}
    {@const a = savers.get(d.name)}
    <div class="terms" data-testid="debt-terms" oninput={() => saver(d.name).schedule()}>
      <label>Yearly rate %<input aria-label={`${d.name} interest rate`} bind:value={rates[d.name]} inputmode="decimal" placeholder="22.99" /></label>
      <label>Monthly minimum $<input aria-label={`${d.name} minimum payment`} bind:value={mins[d.name]} inputmode="decimal" placeholder="90" /></label>
      <span class="state" data-testid="debt-save-state">{a?.state === "saving" ? "Saving…" : a?.state === "saved" ? "Saved" : a?.state === "error" ? a.error : ""}</span>
    </div>
  {/if}
{/snippet}

{#if plan && plan.debts.length}
  <section class="debts" data-testid="debts" aria-label="Paying off what you owe">
    <div class="tiles">
      <div class="tile">
        <span class="tb-icon-tile" data-tone="danger"><TbIcon name="hand-coins" weight="duotone" size={18} /></span>
        <b>{whole(total)}</b><span class="l">You owe</span><span class="n">across {plan.debts.length} {plan.debts.length === 1 ? "debt" : "debts"}</span>
      </div>
      <div class="tile inverse">
        <span class="tb-icon-tile"><TbIcon name="flag-checkered" weight="duotone" size={18} /></span>
        <b>{chosen?.feasible ? landing(chosen.months) : "Not yet"}</b><span class="l">Debt-free</span>
        <span class="n">{chosen ? (chosen.feasible ? `in ${chosen.months} months` : "the payments don't cover the interest") : "add the rates to see when"}</span>
      </div>
      <div class="tile">
        <span class="tb-icon-tile" data-tone="warn"><TbIcon name="percent" weight="duotone" size={18} /></span>
        <b>{chosen ? whole(chosen.totalInterestCents) : "—"}</b><span class="l">Interest still to pay</span>
        <span class="n">{strategy === "avalanche" ? "highest rate first" : "smallest balance first"}</span>
      </div>
    </div>

    <div class="panel">
      <div class="plan-head">
        <h2>How to pay it off</h2>
        <label class="extra">Extra per month $<input aria-label="Extra monthly payment" bind:value={extra} onchange={load} inputmode="decimal" /></label>
      </div>
      {#if error}<p class="err" role="alert">{error}</p>{/if}
      {#if plan.avalanche && plan.snowball && plan.minimumsOnly}
        <div class="ways" data-testid="payoff" role="radiogroup" aria-label="Payoff order">
          <button class="way" role="radio" aria-checked={strategy === "avalanche"} onclick={() => (strategy = "avalanche")}>
            <span class="t">Highest rate first</span><span>Debt-free in <b>{months(plan.avalanche)}</b></span><span class="m">Interest <span class="num">{whole(plan.avalanche.totalInterestCents)}</span>. Saves the most.</span>
          </button>
          <button class="way" role="radio" aria-checked={strategy === "snowball"} onclick={() => (strategy = "snowball")}>
            <span class="t">Smallest balance first</span><span>Debt-free in <b>{months(plan.snowball)}</b></span><span class="m">Interest <span class="num">{whole(plan.snowball.totalInterestCents)}</span>. Quick wins.</span>
          </button>
        </div>
        {#if plan.extraCents > 0 && plan.minimumsOnly.feasible && plan.avalanche.feasible}
          <p class="saved" data-testid="saved">Minimums only would take {plan.minimumsOnly.months} months. The extra saves <span class="num">{whole(plan.minimumsOnly.totalInterestCents - plan.avalanche.totalInterestCents)}</span> in interest.</p>
        {/if}
      {:else}
        <p class="muted">Add each debt's rate and minimum payment to see how fast you can clear them.</p>
      {/if}
    </div>

    <TbCardList {groups} label="Debts" noun="debt" {lead} {detail} bind:open collapsible={false} />
  </section>
{/if}

<style>
  .debts { display: grid; gap: 18px; margin-top: 4px; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 16px; }
  .tile { display: grid; gap: 4px; align-content: start; padding: 18px; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .tile b { font-size: 24px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; font-variant-numeric: tabular-nums; }
  .tile .l { font-size: 13px; color: var(--body); font-weight: 500; }
  .tile .n { font-size: 12px; color: var(--muted); }
  .tile.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); box-shadow: var(--elev-2); }
  .tile.inverse b, .tile.inverse .l { color: var(--on-inverse); }
  .tile.inverse .n { color: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse)); }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .panel { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; padding: 18px 20px; box-shadow: var(--sheen), var(--elev-1); }
  .plan-head { display: flex; justify-content: space-between; align-items: center; gap: 12px; margin-bottom: 14px; flex-wrap: wrap; }
  .plan-head h2 { margin: 0; font-size: 15px; font-weight: 600; color: var(--ink); text-transform: none; letter-spacing: -0.01em; }
  .extra { display: inline-flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--muted); }
  input { width: 96px; height: 32px; padding: 0 10px; border: 0; border-radius: 10px; background: var(--sunken); box-shadow: var(--well); color: var(--ink); font: 500 13px var(--sans); }
  .ways { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .way { all: unset; box-sizing: border-box; cursor: pointer; display: grid; gap: 3px; padding: 14px 16px; border-radius: 14px; background: var(--sunken); box-shadow: var(--well); font-size: 13px; color: var(--body); }
  .way .t { font-weight: 600; color: var(--ink); }
  .way .m { color: var(--muted); font-size: 12px; }
  .way[aria-checked="true"] { background: var(--raised-2); box-shadow: inset 0 0 0 1.5px var(--accent), var(--sheen), var(--elev-1); }
  .way:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .saved { margin: 12px 0 0; font-size: 12.5px; color: var(--ok); }
  .terms { display: flex; gap: 14px; align-items: end; flex-wrap: wrap; }
  .terms input { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .terms label { display: inline-flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--muted); }
  .state { align-self: center; font-size: 12px; color: var(--muted); min-width: 4em; }
  .medal { width: 100%; height: 100%; display: grid; place-items: center; color: #fff; background: linear-gradient(155deg, hsl(var(--h) 55% 62%), hsl(var(--h) 48% 42%)); }
  .medal :global(.tb-icon) { width: 55%; height: 55%; --tb-icon-duo: #fff; }
  .muted { color: var(--muted); margin: 0; }
  .err { color: var(--danger, var(--bad)); margin: 0 0 10px; }
</style>
