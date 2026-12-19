<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import Explain from "./Explain.svelte";
  import { getHousehold, LOCALITIES, runPlan, saveHousehold, type Household, type Invoke, type QuickPlanResult } from "./api";
  import { verdict } from "./chart";
  import { formatCents, formatPercent, parseDollars } from "./money";
  import { ageAtYearEnd, limitHint, matchFromFormula } from "./limits";
  import { fromForm, newChild, newHome, newPerson, newStream, removePerson, toForm, yearHints, type Form } from "./household";
  import Assumptions from "./Assumptions.svelte";
  import SafeSpend from "./SafeSpend.svelte";
  import RetireWhen from "./RetireWhen.svelte";
  import RothExplorer from "./RothExplorer.svelte";
  import SsExplorer from "./SsExplorer.svelte";
  import PlanReport from "./PlanReport.svelte";
  import PlannerScore from "./PlannerScore.svelte";
  import FanChart from "./FanChart.svelte";
  import TaxInsights from "./TaxInsights.svelte";
  import Milestones from "./Milestones.svelte";
  import Legacy from "./Legacy.svelte";
  import Alerts from "./Alerts.svelte";
  import CareCostPicker from "./CareCostPicker.svelte";
  import AcaCover from "./AcaCover.svelte";
  import PlannedEvents from "./PlannedEvents.svelte";
  import Replacements from "./Replacements.svelte";
  import PlanMetrics from "./PlanMetrics.svelte";
  import StressTest from "./StressTest.svelte";
  import Rental from "./Rental.svelte";
  import AssetsReach from "./AssetsReach.svelte";
  import TaxPlanSearch from "./TaxPlanSearch.svelte";
  import SelfEmployedRoom from "./SelfEmployedRoom.svelte";
  import PlanFromBooks from "./PlanFromBooks.svelte";
  import Backtest from "./Backtest.svelte";
  import Sepp from "./Sepp.svelte";
  import Daf from "./Daf.svelte";
  import RentBuy from "./RentBuy.svelte";
  import Harvest from "./Harvest.svelte";
  import PlanFile from "./PlanFile.svelte";
  import Progress from "./Progress.svelte";
  import CashFlowSankey from "./CashFlowSankey.svelte";
  import Refine from "./Refine.svelte";
  import NeedsWants from "./NeedsWants.svelte";
  import { RISK_LEVELS, riskOf, withRisk, type RiskLevel } from "./riskLevel";
  import { localToday } from "./localDate";
  import PlanDelta from "./PlanDelta.svelte";
  import PlanCheck from "./PlanCheck.svelte";
  import Interview from "./Interview.svelte";
  import PlanPanel from "./PlanPanel.svelte";
  import PlanTag from "./PlanTag.svelte";
  import { itemStates } from "./api";
  import ChangeOverTime from "./ChangeOverTime.svelte";
  import StudentLoans from "./StudentLoans.svelte";
  import GlidePath from "./GlidePath.svelte";
  import TaxLawScenario from "./TaxLawScenario.svelte";
  import TbStatTiles, { type StatTile } from "../turtlebox/TbStatTiles.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { Autosave } from "./autosave.svelte";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  /** The plan being viewed: null for the Base plan. Edits saved here go to it only. */
  let viewing = $state<{ id: number | null; name: string }>({ id: null, name: "Base plan" });
  /** For an alternate: per list, which items it changed or has on its own. */
  let states = $state<Record<string, Record<string, string>>>({});
  $effect(() => {
    const id = viewing.id;
    saved;
    if (id === null) {
      states = {};
      return;
    }
    Promise.all(["streams", "events", "children", "replacements"].map((l) => itemStates(id, "household", l, invoke).then((r) => [l, r ?? {}] as const)))
      .then((all) => (states = Object.fromEntries(all)))
      .catch(() => (states = {}));
  });
  /** After an alternate's item became the Base plan's: refresh the tags and the form. */
  async function onbase() {
    saved += 1;
    await reloadHousehold();
  }
  let f = $state<Form | null>(null);
  /** The household as this screen last read it, so saving only writes what was changed here. */
  let loaded: Household | null = null;
  let result = $state<QuickPlanResult | null>(null);
  let error = $state("");
  let busy = $state(false);
  let trials = $state(400);
  let saved = $state(0);
  let interviewing = $state(false);
  /** The result before the latest change, for the "Plan updated" card. */
  let previous = $state<QuickPlanResult | null>(null);
  const thisYear = new Date().getFullYear();
  // Match formula inputs per income line (not saved; they fill the match amount).
  let matchRate = $state<Record<number, string>>({});
  let matchUpTo = $state<Record<number, string>>({});

  $effect(() => {
    getHousehold(invoke)
      .then((h: Household) => {
        loaded = h;
        f = toForm(h);
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  // Settings > Family saves the same household: take its people and children without losing
  // other edits on this screen.
  $effect(() => {
    const onSaved = () => {
      getHousehold(invoke)
        .then((h: Household) => {
          if (!f) return;
          const fresh = toForm(h);
          // What was taken counts as read, so saving here keeps it and only adds this screen's edits.
          if (loaded) loaded = { ...loaded, people: h.people, children: h.children, streams: h.streams, studentLoans: h.studentLoans };
          f.people = fresh.people;
          f.children = fresh.children;
          f.streams = fresh.streams;
          f.studentLoans = fresh.studentLoans;
        })
        .catch(() => {});
    };
    window.addEventListener("golden:household-saved", onSaved);
    return () => window.removeEventListener("golden:household-saved", onSaved);
  });

  /** After a plan file replaces the saved household, show the new one and clear the old result. */
  async function reloadHousehold() {
    try {
      loaded = await getHousehold(invoke);
      f = toForm(loaded);
      result = null;
      previous = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  // The household saves as you edit (no Save button); Run plan runs the simulation on what's saved.
  const autosave = new Autosave(async () => {
    if (!f) return false;
    await saveHousehold(fromForm(f), invoke, loaded);
    loaded = await getHousehold(invoke);
    saved += 1;
  });

  async function run() {
    if (!f) return;
    busy = true;
    error = "";
    try {
      await autosave.flush();
      if (autosave.state === "error") throw new Error(autosave.error);
      const before = result;
      result = await runPlan(trials, invoke);
      previous = before;
    } catch (e) {
      result = null;
      previous = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function rerun() {
    if (!result) return;
    try {
      const before = result;
      result = await runPlan(trials, invoke);
      previous = before;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let scoreHousehold = $derived.by(() => {
    if (!f) return null;
    try {
      return fromForm(f);
    } catch {
      return null;
    }
  });
  let v = $derived(result ? verdict(result.successRate) : null);
  /** Headline tiles: the chance (the one dark tile), when the first person retires, spending, and what is left. */
  let tiles = $derived.by((): StatTile[] => {
    if (!f) return [];
    const p = f.people[0];
    const born = Number((p?.birthDate ?? "").slice(0, 4));
    const retireAge = Number(p?.retireAge);
    const years = born && retireAge ? born + retireAge - thisYear : null;
    const spend = parseDollars(String(f.spending ?? ""));
    const out: StatTile[] = [
      result && v
        ? { key: "chance", icon: "island", inverse: true, value: formatPercent(result.successRate, 0), label: `Chance the money lasts to ${result.horizonAge}`, note: v.label }
        : { key: "chance", icon: "island", inverse: true, value: "—", label: "Chance the money lasts", note: "Run the plan to see it" },
      { key: "retire", icon: "calendar-check", tone: "accent", value: retireAge ? String(retireAge) : "—", label: "Retire at",
        note: p?.name ? (years !== null && years > 0 ? `${p.name}, in ${years} ${years === 1 ? "year" : "years"}` : years !== null && years <= 0 ? `${p.name}, retired` : p.name) : "" },
      { key: "spend", icon: "wallet", tone: "info", value: spend ? formatCents(Math.round(spend / 12), { whole: true }) : "—", label: "Spending a month", note: "in today's dollars" },
    ];
    if (result) out.push({ key: "left", icon: "piggy-bank", tone: "ok", value: formatCents(result.p50Cents, { whole: true }), label: `Left at ${result.horizonAge}, typical`,
      note: `${formatCents(result.p10Cents, { whole: true })} in a bad case`, noteTone: result.p10Cents > 0 ? "ok" : "danger" });
    return out;
  });
</script>

<h1>Retirement</h1>
<p class="sub">Can you retire when you want, and spend what you want? Change a number, then run the plan.</p>
<TbStatTiles tiles={tiles} label="Retirement at a glance" testid="retire-tiles" />

<div class="plan-wrap">
<div class="plan-layout">
<PlanPanel
  {invoke}
  version={saved}
  oncompare={() => onnavigate?.("What if")}
  onswitch={async (c) => { viewing = { id: c.id, name: c.name }; await reloadHousehold(); }}
/>
<div class="plan-main">
{#if viewing.id !== null}
  <p class="viewing-note" role="status">Viewing <strong>{viewing.name}</strong>. Changes you save here change this plan only; your Base plan stays as it is.</p>
{/if}

{#if interviewing}
  <Interview {invoke} oncancel={() => (interviewing = false)} ondone={async () => { interviewing = false; saved += 1; await reloadHousehold(); }} />
{:else}
  <p><button type="button" onclick={() => (interviewing = true)}>Guided setup: 6 short steps</button></p>
{/if}
{#if f && !interviewing}
  {#if scoreHousehold}<PlannerScore household={scoreHousehold} />{/if}
  <PlanCheck {invoke} version={saved} />
  <Refine {invoke} version={saved} onpick={(key, label) => { if (f) f.picks = { ...f.picks, [key]: label }; rerun(); }} />
<form oninput={() => autosave.schedule()} onchange={() => autosave.schedule()} onsubmit={(e) => { e.preventDefault(); run(); }}>
  <section class="tb-section" aria-label="People">
    <TbPanelHead icon="users" title="People" />
    <p class="hint">Birth dates and children are also in <TbGoLink to="Settings > Family">Settings, Family</TbGoLink>, with a timeline of what comes up when.</p>
    {#each f.people as p, i}
      <div class="controls">
        <label>Name <input bind:value={p.name} aria-label={`Name ${i + 1}`} /></label>
        <label>Birth date <input bind:value={p.birthDate} aria-label={`Birth date ${i + 1}`} placeholder="YYYY-MM-DD" /></label>
        <label>Retire at <input type="number" bind:value={p.retireAge} min="18" max="100" aria-label={`Retire at ${i + 1}`} /></label>
        <label>Social Security per year at full retirement age <input bind:value={p.ss} aria-label={`Social Security ${i + 1}`} inputmode="numeric" /></label>
        {#if i > 0}<button type="button" onclick={() => (f = removePerson(f!, i))} aria-label={`Remove ${p.name || `person ${i + 1}`}`}>Remove</button>{/if}
      </div>
    {/each}
    {#if f.people.length < 4}<button type="button" onclick={() => f!.people.push(newPerson())}>Add person</button>{/if}
  </section>

  <section class="tb-section" aria-label="Home">
    <TbPanelHead icon="house" title="Home" />
    {#if f.home}
      <p class="hint">Your yearly spending should already include the mortgage payment; the plan frees that money once the loan is paid off. Leave "Year to sell" empty to stay put.</p>
      <div class="controls">
        <label>Value today <input bind:value={f.home.value} aria-label="Home value" inputmode="numeric" /></label>
        <label>Paid for it (plus improvements) <input bind:value={f.home.basis} aria-label="Home purchase price" inputmode="numeric" /></label>
        <label>Mortgage owed <input bind:value={f.home.balance} aria-label="Mortgage balance" inputmode="numeric" /></label>
        <label>Rate % <input bind:value={f.home.rate} aria-label="Mortgage rate" size="4" /></label>
        <label>Years left <input bind:value={f.home.yearsLeft} aria-label="Mortgage years left" size="3" /></label>
      </div>
      <div class="controls">
        <label>Year to sell <input bind:value={f.home.sellYear} aria-label="Year to sell" size="5" placeholder="stay" /></label>
        <label>Selling costs % <input bind:value={f.home.sellingCost} aria-label="Selling costs" size="4" /></label>
        <label>Next home costs <input bind:value={f.home.replacement} aria-label="Cost of the next home" inputmode="numeric" /></label>
        <label>Or rent per year <input bind:value={f.home.rentAfter} aria-label="Rent after selling" inputmode="numeric" /></label>
        <button type="button" onclick={() => (f!.home = null)}>Remove home</button>
      </div>
    {:else}
      <p class="hint">Add your home to plan for the mortgage ending, or selling and moving somewhere smaller.</p>
      <button type="button" onclick={() => (f!.home = newHome())}>Add a home</button>
    {/if}
  </section>

  <section class="tb-section" aria-label="Children">
    <TbPanelHead icon="baby" title="Children" />
    <p class="hint">Costs here are on top of your everyday spending: childcare from birth through age 12, and college for four years from age 18. The child tax credit is counted until 17.</p>
    {#each f.children as c, i}
      <div class="controls" data-testid="child-row">
        <label>Name <input bind:value={c.name} aria-label={`Child ${i + 1} name`} /></label>
        <label>Born <input bind:value={c.birthYear} aria-label={`Child ${i + 1} birth year`} size="5" /></label>
        <label>Childcare per year <input bind:value={c.childcare} aria-label={`Child ${i + 1} childcare`} inputmode="numeric" /></label>
        <label>College per year <input bind:value={c.college} aria-label={`Child ${i + 1} college`} inputmode="numeric" /></label>
        <button type="button" onclick={() => f!.children.splice(i, 1)}>Remove</button>
        <PlanTag {invoke} onbase={onbase} plan={viewing.id} states={states.children} list="children" id={c.id} label={c.name || `child ${i + 1}`} />
      </div>
    {/each}
    <button type="button" onclick={() => f!.children.push(newChild(new Date().getFullYear()))}>Add a child</button>
  </section>

  <section class="tb-section" aria-label="Income">
    <TbPanelHead icon="money-wavy" title="Income" tone="ok" />
    <p class="hint">Leave the years empty to earn until that person retires. For a bonus or a stock vest, use "Add one-time income".</p>
    {#each f.streams as s, i}
      <div class="controls">
        <label>What <input bind:value={s.label} aria-label={`Income name ${i + 1}`} /></label>
        <label>Who
          <select bind:value={s.person} aria-label={`Income owner ${i + 1}`}>
            {#each f.people as p, pi}<option value={pi}>{p.name || `Person ${pi + 1}`}</option>{/each}
          </select>
        </label>
        <label>Per year <input bind:value={s.amount} aria-label={`Income amount ${i + 1}`} inputmode="numeric" /></label>
        <label>First year <input bind:value={s.start} aria-label={`First year ${i + 1}`} size="5" placeholder={yearHints(s.kind).start} /></label>
        <label>Last year <input bind:value={s.end} aria-label={`Last year ${i + 1}`} size="5" placeholder={yearHints(s.kind).end} /></label>
        <label>401(k) saving <input bind:value={s.contribution} aria-label={`401(k) saving ${i + 1}`} inputmode="numeric" /></label>
        <label>Type
          <select bind:value={s.kind} aria-label={`Income type ${i + 1}`}>
            <option value="">Job</option>
            <option value="pension">Pension or annuity</option>
            <option value="public_pension">Government pension (federal, state or local)</option>
            <option value="military_pension">Military retired pay</option>
            <option value="other">Rent or other taxable</option>
          </select>
        </label>
        {#if !s.kind}
          <label>Employer match <input bind:value={s.match} aria-label={`Employer match ${i + 1}`} inputmode="numeric" /></label>
          <details class="formula">
            <summary>Work out the match</summary>
            <label>Match % <input size="4" placeholder="50" aria-label={`Match rate ${i + 1}`} oninput={(e) => (matchRate[i] = e.currentTarget.value)} /></label>
            <label>of the first % of pay <input size="4" placeholder="6" aria-label={`Match up to ${i + 1}`} oninput={(e) => (matchUpTo[i] = e.currentTarget.value)} /></label>
            <button type="button" onclick={() => { const m = matchFromFormula(parseDollars(String(s.amount ?? "")) ?? 0, parseDollars(String(s.contribution ?? "")) ?? 0, Number(matchRate[i]), Number(matchUpTo[i])); s.match = String(Math.round(m / 100)); }} aria-label={`Use match formula ${i + 1}`}>Use it</button>
          </details>
          <label>HSA saving <input bind:value={s.hsa} aria-label={`HSA saving ${i + 1}`} inputmode="numeric" /></label>
          <label class="check"><input type="checkbox" bind:checked={s.selfEmployed} aria-label={`Self-employed ${i + 1}`} /> Self-employed</label>
          {@const lh = limitHint(ageAtYearEnd(f.people[s.person]?.birthDate ?? ""), parseDollars(String(s.contribution ?? "")), parseDollars(String(s.hsa ?? "")))}
          <p class="hint limit" class:over={lh.over} data-testid="limit-hint">{lh.text}</p>
        {/if}
        {#if !(s.start && s.start === s.end)}
          <ChangeOverTime
            what={s.label || `income ${i + 1}`}
            baseCents={parseDollars(String(s.amount ?? "")) ?? 0}
            firstYear={Number(s.start) || thisYear}
            lastYear={Number(s.end) || thisYear + 30}
            schedule={{ growthBp: s.growthBp, limitCents: s.limitCents, changes: s.changes }}
            onchange={(x) => { s.growthBp = x.growthBp; s.limitCents = x.limitCents; s.changes = x.changes; }}
          />
        {/if}
        <button type="button" onclick={() => f!.streams.splice(i, 1)} aria-label={`Remove income ${i + 1}`}>Remove</button>
        <PlanTag {invoke} onbase={onbase} plan={viewing.id} states={states.streams} list="streams" id={s.id} label={s.label || `income ${i + 1}`} />
      </div>
    {/each}
    <button type="button" onclick={() => f!.streams.push(newStream(false, thisYear))}>Add income</button>
    <button type="button" onclick={() => f!.streams.push(newStream(true, thisYear))}>Add one-time income</button>
  </section>

  <StudentLoans {invoke} />

  <PlannedEvents bind:events={f.events} {thisYear} {invoke} plan={viewing.id} states={states.events} {onbase} />
  <Replacements bind:items={f.replacements} {thisYear} firstBirthYear={Number((f.people[0]?.birthDate ?? "").slice(0, 4)) || thisYear - 40} {invoke} plan={viewing.id} states={states.replacements} {onbase} />
  <GlidePath {invoke} bind:glide={f.glide} version={saved} onchange={rerun} />
  <TaxLawScenario {invoke} bind:law={f.taxLaw} version={saved} onchange={rerun} />

  <section class="card controls" aria-label="Household">
    <TbPanelHead icon="sliders-horizontal" title="Savings, spending and taxes" sub="Where you live, what you spend and how the plan draws on your accounts." />
    <label>State <input bind:value={f.state} maxlength="2" size="3" aria-label="State" /></label>
    {#if LOCALITIES.some((l) => l.state === f!.state.trim().toUpperCase())}
      <label>City or county tax
        <select bind:value={f.locality} aria-label="City or county tax">
          <option value="">None</option>
          {#each LOCALITIES.filter((l) => l.state === f!.state.trim().toUpperCase()).sort((a, b) => a.name.localeCompare(b.name)) as l}
            <option value={l.key}>{l.name}</option>
          {/each}
        </select>
      </label>
    {/if}
    <label>Move to state <input bind:value={f.moveState} maxlength="2" size="3" aria-label="Move to state" placeholder="FL" /></label>
    <label>in year <input bind:value={f.moveYear} size="5" aria-label="Move year" placeholder={f.home?.sellYear || "2032"} /></label>
    <label>Filing
      <select bind:value={f.filing} aria-label="Filing status">
        <option value="single">Single</option>
        <option value="married_joint">Married filing jointly</option>
        <option value="married_separate">Married filing separately</option>
        <option value="head_of_household">Head of household</option>
      </select>
    </label>
    <label>Spending per year <input bind:value={f.spending} aria-label="Spending per year" inputmode="numeric" /></label>
    <ChangeOverTime
      what="spending"
      income={false}
      baseCents={parseDollars(String(f.spending ?? "")) ?? 0}
      firstYear={thisYear}
      lastYear={thisYear + 40}
      schedule={{ growthBp: f.spendingGrowthBp, limitCents: f.spendingLimitCents, changes: f.spendingChanges }}
      onchange={(x) => { if (f) { f.spendingGrowthBp = x.growthBp; f.spendingLimitCents = x.limitCents; f.spendingChanges = x.changes; } }}
    />
    <label>Cash <input bind:value={f.cash} aria-label="Cash" inputmode="numeric" /></label>
    <label>Taxable investments <input bind:value={f.taxable} aria-label="Taxable investments" inputmode="numeric" /></label>
    <label>Traditional 401(k)/IRA <input bind:value={f.traditional} aria-label="Traditional 401(k)/IRA" inputmode="numeric" /></label>
    {#if f.people.length >= 2}
      <label>{f.people[0].name || "First person"}'s share of it (%)
        <input bind:value={f.traditionalFirst} aria-label="Pre-tax share" inputmode="decimal" placeholder="Split by pay" />
      </label>
    {/if}
    <label>Roth <input bind:value={f.roth} aria-label="Roth" inputmode="numeric" /></label>
    <label>How you invest
      <select value={riskOf(f.picks)} onchange={(e) => { const v = e.currentTarget.value; if (f && v !== "custom") f.picks = withRisk(f.picks, v as RiskLevel); }} aria-label="How you invest">
        {#each RISK_LEVELS as r}<option value={r.level}>{r.label}</option>{/each}
        {#if riskOf(f.picks) === "custom"}<option value="custom">Your own return and swings (see assumptions)</option>{/if}
      </select>
    </label>
    <label>Spending in retirement
      <select bind:value={f.spendingRule} aria-label="Spending rule">
        <option value="fixed">The same amount every year</option>
        <option value="guardrails">Guardrails: trim after bad years, raise after good ones</option>
        <option value="percent">4% of the portfolio each year</option>
        <option value="vpw">Variable: spend down evenly to age 95</option>
      </select>
    </label>
    {#if f.spendingRule === "guardrails" || f.spendingRule === "percent"}
      <label>Never cut below (needs) per year <input bind:value={f.needs} aria-label="Needs per year" inputmode="numeric" placeholder={f.spendingRule === "percent" ? "A quarter of spending" : "No floor"} /></label>
      <NeedsWants day={localToday().toISOString().slice(0, 10)} {invoke} onuse={(c) => { if (f) f.needs = String(Math.round(c / 100)); }} />
    {/if}
    <label>Draw accounts in this order
      <select bind:value={f.withdrawalOrder} aria-label="Withdrawal order">
        <option value="standard">Cash, taxable, traditional, then Roth</option>
        <option value="traditional_first">Cash, traditional, taxable, then Roth</option>
        <option value="roth_first">Cash, Roth, taxable, then traditional</option>
        <option value="blended">Cash, then all three in proportion</option>
      </select>
    </label>
    <details class="hold" open={!!(f.holdTaxable || f.holdTraditional || f.holdRoth)}>
      <summary>Leave an account alone until an age</summary>
      <p class="hint">For money you can't or don't want to touch yet, like a 401(k) before 59½ or savings kept for heirs. Required distributions still come out. If this lowers your chance of success, the plan update shows it.</p>
      <label>Taxable from age <input bind:value={f.holdTaxable} size="4" inputmode="numeric" aria-label="Taxable from age" placeholder="Any time" /></label>
      <label>Traditional from age <input bind:value={f.holdTraditional} size="4" inputmode="numeric" aria-label="Traditional from age" placeholder="Any time" /></label>
      <label>Roth from age <input bind:value={f.holdRoth} size="4" inputmode="numeric" aria-label="Roth from age" placeholder="Any time" /></label>
    </details>
    <label class="check">
      <input type="checkbox" bind:checked={f.medicare} aria-label="Include Medicare premiums" />
      Include Medicare premiums from 65, with the income surcharge (IRMAA)
    </label>
    <label>Charitable giving per year (part of spending)
      <input bind:value={f.giving} aria-label="Charitable giving per year" inputmode="numeric" />
    </label>
    <p class="hint">From about 71 the plan gives this straight from your IRA, which keeps it out of taxable income.</p>
    <label class="check">
      <input type="checkbox" bind:checked={f.health} aria-label="Include healthcare estimates" />
      Add healthcare estimates: about $9,600 a year each before 65, $5,500 after, and an expected three years of long-term care from 82 (half the chance of $110,000 a year). All grow faster than prices.
    </label>
    {#if f.health}
      <div class="controls" data-testid="health-detail">
        <label>Per person before 65 <input bind:value={f.healthDetail.pre65} aria-label="Healthcare before 65" inputmode="numeric" /></label>
        <label>Per person from 65 <input bind:value={f.healthDetail.post65} aria-label="Healthcare from 65" inputmode="numeric" /></label>
        <label>Grows above prices % <input bind:value={f.healthDetail.excessInflation} aria-label="Healthcare cost growth" size="4" /></label>
        <label>Care starts at age <input bind:value={f.healthDetail.ltcStartAge} aria-label="Long-term care start age" size="3" /></label>
        <label>For years <input bind:value={f.healthDetail.ltcYears} aria-label="Long-term care years" size="3" /></label>
        <label>Cost per year <input bind:value={f.healthDetail.ltcAnnual} aria-label="Long-term care cost" inputmode="numeric" /></label>
        <label>Chance % <input bind:value={f.healthDetail.ltcChance} aria-label="Chance of needing care" size="4" /></label>
      </div>
      <AcaCover people={f.people} householdSize={f.people.length + f.children.length} income={f.spending} {invoke} onuse={(d) => { if (f) f.healthDetail.pre65 = d; }} />
      <CareCostPicker region={f.state} onuse={(d) => { if (f) f.healthDetail.ltcAnnual = d; }} {invoke} />
      <p class="hint">Change these to match your area and plan. Set the start age to 0 to leave long-term care out. Costs differ a lot by state: care often runs $80,000 to $150,000 a year.</p>
    {/if}
    <div class="run-row">
      <button type="submit" disabled={busy}>{busy ? "Running…" : "Run plan"}</button>
      <span class="hint" data-testid="plan-save-state">{autosave.state === "saving" ? "Saving…" : autosave.state === "saved" ? "Saved" : "Changes save as you type."}</span>
    </div>
  </section>
</form>
{/if}

{#if error || autosave.state === "error"}<p class="err" role="alert">{error || autosave.error}</p>{/if}
{#if result && v}
  <section class="tb-section">
    {#if previous}<PlanDelta before={previous} after={result} ondismiss={() => (previous = null)} />{/if}
    <TbPanelHead icon="chart-line-up" title={`Chance the money lasts to ${result.horizonAge}`} sub="Every simulated future, with the typical path and a bad case" />
    <div class="big num" data-testid="success">{formatPercent(result.successRate, 0)} <span class={v.tone}>{v.label}</span></div>
    <p class="range num">
      Middle outcome {formatCents(result.p50Cents, { whole: true })} at the end; a rough decade {formatCents(result.p10Cents, { whole: true })},
      a good decade {formatCents(result.p90Cents, { whole: true })}.
      {#if result.depletedYear}On the average path the money runs out in {result.depletedYear}.{/if}
    </p>
    <FanChart {result} />
    <label class="trials">Simulated futures
      <select bind:value={trials} onchange={rerun} aria-label="Simulated futures">
        <option value={200}>200 (fast)</option>
        <option value={400}>400</option>
        <option value={1000}>1,000</option>
        <option value={2500}>2,500</option>
        <option value={5000}>5,000 (slowest)</option>
      </select>
    </label>
    <Explain {invoke} facts={{ successRate: result.successRate, depletedYear: result.depletedYear, retireAge: null, horizonAge: result.horizonAge, compare: null }} />
    <SafeSpend {invoke} refresh={result} />
    <RetireWhen {invoke} refresh={result} />
    <Backtest {invoke} refresh={result} />
    <StressTest {invoke} refresh={result} />
    <SsExplorer {invoke} refresh={result} />
    <RothExplorer {invoke} refresh={result} />
    <TaxPlanSearch {invoke} refresh={result} onuse={(o) => { if (f) f.withdrawalOrder = o; }} />
    <Sepp {invoke} />
    <Daf {invoke} />
    <Harvest {invoke} />
    <PlanFile {invoke} onimported={reloadHousehold} />
    <RentBuy {invoke} />
    <Rental onadd={(label, c) => { if (f) { const st = newStream(false, thisYear); f.streams.push({ ...st, label, kind: "other", amount: String(Math.round(c / 100)) }); } }} />
    <CashFlowSankey {result} />
    <Alerts {result} />
    {#if scoreHousehold}<PlanMetrics household={scoreHousehold} {result} {thisYear} />{/if}
    <Milestones {result} />
    <AssetsReach {result} retireAge={f?.people[0]?.retireAge ?? null} onretire={(age) => { if (f?.people[0]) f.people[0].retireAge = age; }} />
    <SelfEmployedRoom {result} />
    <Legacy {result} />
    <TaxInsights {result} household={scoreHousehold} />
    <PlanReport {invoke} {result} />
    <p class="assumptions">Assumes {formatPercent(result.realReturn)} real return, {formatPercent(result.volatility)} volatility, Social Security at {result.ssClaimAge}. These are estimates, not advice.</p>
  </section>
{/if}

<PlanFromBooks {invoke} onused={reloadHousehold} />
<Progress {invoke} />

{#key viewing.id}<Assumptions {invoke} onchange={rerun} />{/key}
</div>
</div>
</div>

<style>
  /* The plans list sits beside the form only when the content column has room for both (the
     sidebar and chat pane take part of the window), so the form never gets squeezed. */
  .plan-wrap { container-type: inline-size; }
  .run-row { display: flex; gap: 12px; align-items: center; }
  .plan-layout { display: grid; grid-template-columns: minmax(240px, 280px) minmax(0, 1fr); gap: 24px; align-items: start; }
  .plan-layout > :global(nav.plans) { position: sticky; top: 12px; }
  @container (max-width: 940px) { .plan-layout { grid-template-columns: minmax(0, 1fr); } .plan-layout > :global(nav.plans) { position: static; } }
  /* Every card on the page, including those from child components, sits 16px apart. */
  .plan-main { container-type: inline-size; min-width: 0; }
  .plan-main, .plan-main > form { display: flex; flex-direction: column; gap: 16px; }
  .plan-main > :global(*), .plan-main > form > :global(*) { margin-top: 0; margin-bottom: 0; }
  .viewing-note { margin: 0 0 16px; padding: 8px 12px; border-radius: var(--r-sm); background: var(--accent-soft); }
  .sub { color: var(--muted); margin: 0 0 20px; }
  .controls { display: flex; gap: 16px; flex-wrap: wrap; align-items: end; margin-bottom: 12px; }
  .hint { color: var(--muted); font-size: 13px; margin: 0 0 12px; }
  .formula { font-size: 13px; }
  .hint.over { color: var(--danger, #b42318); }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  /* A checkbox sits before its words on one line, not above them. */
  label.check { flex-direction: row; align-items: center; gap: 8px; font-size: 12.5px; color: var(--ink); }
  input[type="checkbox"] { width: auto; }
  input[type="number"] { width: 130px; }
  input { width: 150px; }
  .big { font-size: 36px; font-weight: 600; }
  .big span { font-size: 14px; font-weight: 500; margin-left: 8px; }
  .good { color: var(--good); } .ok { color: var(--muted); } .bad { color: var(--bad); }
  .range, .assumptions { color: var(--muted); font-size: 13px; }
  .err { color: var(--bad); }
</style>
