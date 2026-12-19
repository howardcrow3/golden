<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { saveSurvivor, survivorOutlook, type Invoke, type SurvivorCase, type SurvivorOutlook, type SurvivorRow } from "./api";
  import { formatCents, formatPercent, parseDollars } from "./money";
  import { lineChart } from "./tbchart";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { Autosave } from "./autosave.svelte";

  /** What happens to the plan if one partner dies first: both partners, and each one dying. */
  let { invoke, onfamily }: { invoke?: Invoke; onfamily?: () => void } = $props();

  let o = $state<SurvivorOutlook | null>(null);
  let error = $state("");
  let busy = $state(false);
  // The form, as text while typing.
  let deathAge = $state("");
  let spending = $state("");
  let pension = $state("");
  let finalCosts = $state("");
  let insurance = $state("");
  let person = $state(0);

  const money = (c: number) => formatCents(c, { whole: true });
  const plain = (c: number) => money(c).replace("$", "");
  const FILING: Record<string, string> = {
    single: "Single",
    married_joint: "Married filing jointly",
    married_separate: "Married filing separately",
    head_of_household: "Head of household",
  };

  function fill(v: SurvivorOutlook) {
    o = v;
    const s = v.settings;
    deathAge = String(s.deathAge ?? 85);
    spending = String((s.spendingBp ?? 7000) / 100);
    pension = String((s.pensionBp ?? 5000) / 100);
    finalCosts = plain(s.finalCents ?? 1_500_000);
    insurance = s.insuranceCents ? plain(s.insuranceCents) : "";
    person = s.person ?? 0;
  }

  async function load() {
    error = "";
    try {
      fill(await survivorOutlook(invoke));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  // Birth dates and other details saved in Settings > Family redraw this screen.
  $effect(() => {
    load();
    const again = () => void load();
    window.addEventListener("golden:household-saved", again);
    return () => window.removeEventListener("golden:household-saved", again);
  });

  const isAssumed = (k: string) => o?.assumed.includes(k) ?? false;

  /** The settings from the form; a value left as Golden's default stays a default. */
  function fromForm(on: boolean): SurvivorRow {
    const s = o!.settings;
    const age = Number(deathAge);
    if (!Number.isInteger(age) || age < 18 || age > 120) throw new Error("Enter an age at death between 18 and 120.");
    const pct = (v: string, what: string) => {
      const n = Number(v.replace("%", ""));
      if (!Number.isFinite(n) || n < 0 || n > 150) throw new Error(`${what} should be between 0% and 150%.`);
      return Math.round(n * 100);
    };
    const sp = pct(spending, "Survivor spending");
    const pe = pct(pension, "Pension continuing");
    const fc = parseDollars(finalCosts);
    if (fc === null || fc < 0) throw new Error("Enter final expenses in dollars.");
    const ins = insurance.trim() === "" ? 0 : parseDollars(insurance);
    if (ins === null || ins < 0) throw new Error("Enter life insurance in dollars.");
    const keep = <T,>(key: string, now: T, was: T | undefined) => (isAssumed(key) && now === was ? undefined : now);
    const row: SurvivorRow = { person };
    if (on) row.on = true;
    const a = keep("deathAge", age, s.deathAge);
    if (a !== undefined) row.deathAge = a;
    const b = keep("spendingBp", sp, s.spendingBp);
    if (b !== undefined) row.spendingBp = b;
    const c = keep("pensionBp", pe, s.pensionBp);
    if (c !== undefined) row.pensionBp = c;
    const d = keep("finalCents", fc, s.finalCents);
    if (d !== undefined) row.finalCents = d;
    if (ins > 0) row.insuranceCents = ins;
    return row;
  }

  async function save(on = o?.inPlan ?? false) {
    error = "";
    busy = true;
    try {
      fill(await saveSurvivor(fromForm(on), invoke));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // The settings save and recalculate as you type (no Save button). A save doesn't refill
  // the fields if more was typed while it ran.
  let edits = 0;
  const autosave = new Autosave(async () => {
    const at = edits;
    const r = await saveSurvivor(fromForm(o?.inPlan ?? false), invoke);
    if (at === edits) fill(r);
    else o = r;
  });
  function changed() {
    edits++;
    error = "";
    autosave.schedule();
  }

  async function reset() {
    error = "";
    busy = true;
    try {
      fill(await saveSurvivor(null, invoke));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const base = $derived(o?.cases[0]);
  const chart = $derived.by(() => {
    if (!o || !base) return null;
    const colors = ["var(--s1)", "var(--s2)", "var(--s3)"];
    return {
      cats: base.years.map((y) => String(y.year)),
      series: o.cases.map((c, i) => ({
        name: c.label,
        color: colors[i % colors.length],
        values: base.years.map((y) => (c.years.find((z) => z.year === y.year)?.balanceCents ?? 0) / 100),
      })),
      height: 220,
      zero: true,
      label: "Median savings by year, with both partners and after each death",
    };
  });

  /** A survivor who files jointly is a qualifying surviving spouse. */
  function filingText(c: SurvivorCase): string {
    if (c.dies !== null && c.filingAfter === "married_joint") return "Qualifying surviving spouse";
    return FILING[c.filingAfter] ?? c.filingAfter;
  }

  function outcome(c: SurvivorCase): string {
    return c.depletedYear ? `Money runs out in ${c.depletedYear} on the expected path` : "Money lasts on the expected path";
  }
</script>

<section class="survivor" aria-label="Surviving partner">
  <header>
    <h1>Surviving partner</h1>
    <p class="sub">What happens to your plan if one of you dies first: tax filing, Social Security, pensions and spending all change.</p>
  </header>

  {#if error || autosave.state === "error"}<p class="err" role="alert">{error || autosave.error}</p>{/if}

  {#if o}
    {#if o.assumedPartner}
      <p class="note" data-testid="assumed-partner">
        No partner is entered, so Golden assumes a partner your age with no income of their own.
        <button type="button" class="link" onclick={() => onfamily?.()}>Add your partner in Settings &gt; Family</button>
      </p>
    {/if}

    <div class="cases">
      {#each o.cases as c, ci (c.key)}
        <article class="case" class:inverse={ci === 0} data-testid={`case-${c.key}`}>
          <header class="ch">
            <span class="tb-icon-tile" data-tone={c.dies === null ? undefined : c.depletedYear ? "danger" : "accent"}><TbIcon name={c.dies === null ? "users" : "user"} weight="duotone" size={18} /></span>
            <h3>{c.label}</h3>
          </header>
          {#if c.survivor}<p class="muted">{c.survivor} plans alone from {(c.deathYear ?? 0) + 1}</p>{:else}<p class="muted">Both of you, for the whole plan</p>{/if}
          <p class="rate"><strong>{formatPercent(c.successRate, 0)}</strong> of simulated futures last</p>
          <p class:bad={c.depletedYear}>{outcome(c)}</p>
          <dl>
            <dt>Social Security, {(c.deathYear ?? new Date().getFullYear()) + 1}</dt><dd>{money(c.socialSecurityAfterCents)}</dd>
            <dt>Spending that year</dt><dd>{money(c.spendingAfterCents)}</dd>
            <dt>Taxes that year</dt><dd>{money(c.taxesAfterCents)}</dd>
            <dt>Files as</dt><dd>{filingText(c)}</dd>
            <dt>Median left at the end</dt><dd>{money(c.finalCents)}</dd>
          </dl>
          {#if c.dies !== null}
            {#if c.insuranceNeededCents > 0}
              <p class="need" data-testid={`insurance-${c.key}`}>About <strong>{money(c.insuranceNeededCents)}</strong> more life insurance on {o.partners[c.dies]} would keep the money lasting.</p>
            {:else}
              <p class="ok">No extra life insurance needed on the expected path.</p>
            {/if}
          {/if}
        </article>
      {/each}
    </div>

    {#if chart}
      <figure class="card">
        <TbPanelHead icon="chart-line" title="Savings in each case" sub="Median, in today's dollars" />
        <div use:lineChart={chart} data-testid="survivor-chart"></div>
        <figcaption class="hint">Median savings in today's dollars, to the end of the plan with both partners.</figcaption>
      </figure>
    {/if}

    <form class="card settings" aria-label="Surviving partner settings" oninput={changed} onsubmit={(e) => { e.preventDefault(); void autosave.flush(); }}>
      <TbPanelHead icon="sliders-horizontal" title="Assumptions" />
      <p class="hint">Marked <span class="tag">assumed</span> until you change them.</p>
      <label>
        Age at death <input bind:value={deathAge} inputmode="numeric" size="4" aria-label="Age at death" />
        {#if isAssumed("deathAge")}<span class="tag">assumed</span>{/if}
      </label>
      <label>
        Survivor spends <input bind:value={spending} inputmode="decimal" size="4" aria-label="Survivor spending percent" />% of what the couple spent
        {#if isAssumed("spendingBp")}<span class="tag">assumed</span>{/if}
      </label>
      <label>
        Pensions continue at <input bind:value={pension} inputmode="decimal" size="4" aria-label="Pension survivor percent" />% (the survivor option chosen when the pension starts)
        {#if isAssumed("pensionBp")}<span class="tag">assumed</span>{/if}
      </label>
      <label>
        Final expenses <input bind:value={finalCosts} inputmode="numeric" size="9" aria-label="Final expenses" />
        {#if isAssumed("finalCents")}<span class="tag">assumed</span>{/if}
      </label>
      <label>
        Life insurance already in place <input bind:value={insurance} inputmode="numeric" size="9" placeholder="0" aria-label="Life insurance" />
      </label>
      <div class="buttons">
        <span class="hint" data-testid="survivor-save-state">{autosave.state === "saving" ? "Recalculating…" : autosave.state === "saved" ? "Saved and recalculated" : "Changes save and recalculate as you type."}</span>
        <button type="button" class="link" disabled={busy} onclick={reset}>Go back to Golden's assumptions</button>
      </div>

      <h3>Count it in this plan</h3>
      <p class="hint">
        Normally the plan assumes you both live to the end. To compare, make an alternate plan in the plans panel on <TbGoLink to="Retirement">Retirement</TbGoLink>, view it, then count the death in it.
      </p>
      {#if !o.assumedPartner}
        <label>
          Who dies
          <select bind:value={person} aria-label="Who dies">
            {#each o.partners as name, i}<option value={i}>{name}</option>{/each}
          </select>
        </label>
        <label class="check">
          <input type="checkbox" checked={o.inPlan} disabled={busy} aria-label="Count the death in the plan being viewed" onchange={(e) => save(e.currentTarget.checked)} />
          Count this death in the plan being viewed
        </label>
      {:else}
        <p class="hint">Add your partner first.</p>
      {/if}
    </form>

    <details class="card how">
      <summary>How Golden works this out</summary>
      <ul>
        <li>The year of death is planned as a couple. From the next year the survivor files single, or as a qualifying surviving spouse for two years while a child lives at home.</li>
        <li>The survivor keeps the larger of their own Social Security and a survivor benefit on the partner's record (71.5% at 60 rising to 100% at full retirement age; at least 82.5% of the partner's full benefit if they claimed early).</li>
        <li>The partner's wages stop, pensions pay the survivor share, and rent and similar income continue.</li>
        <li>Retirement accounts roll over to the survivor, and the partner's half of taxable investments gets a stepped-up cost basis.</li>
        <li>Life insurance needed is the smallest extra payout that keeps money lasting at the expected return, to the nearest $1,000.</li>
      </ul>
    </details>
  {:else if !error}
    <p class="hint">Working out both cases…</p>
  {/if}
</section>

<style>
  .survivor { display: grid; gap: 16px; }
  h1 { margin: 0 0 6px; }
  .sub { color: var(--muted); margin: 0; }
  figure { margin: 0; }
  .cases { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 16px; }
  .case { padding: 18px 20px; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); min-width: 0; }
  .case p { margin: 4px 0; }
  .ch { display: flex; align-items: center; gap: 10px; margin-bottom: 6px; }
  .case h3 { margin: 0; }
  .muted { color: var(--muted); font-size: 12.5px; }
  .rate strong { font-size: 28px; font-weight: 600; letter-spacing: -0.02em; color: var(--ink); font-variant-numeric: tabular-nums; }
  .case.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); box-shadow: var(--elev-2);
    --ink: var(--on-inverse); --body: var(--on-inverse); --muted: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse)); color: var(--on-inverse); }
  .case.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .case.inverse h3 { color: var(--on-inverse); }
  .case dl { padding: 10px 12px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .case.inverse dl { background: color-mix(in srgb, var(--on-inverse) 8%, transparent); box-shadow: none; }
  dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 12px; margin: 8px 0; font-size: 13px; }
  dt { color: var(--muted); }
  dd { margin: 0; text-align: right; font-variant-numeric: tabular-nums; }
  .bad { color: var(--danger); }
  .need { color: var(--danger); }
  .note { background: var(--selected); border-radius: 12px; padding: 10px 14px; margin: 0; }
  .settings { display: grid; gap: 8px; }
  .settings h3 { margin: 8px 0 0; }
  .tag { font-size: 11px; color: var(--muted); background: var(--sunken); box-shadow: var(--well); border-radius: 999px; padding: 1px 8px; margin-left: 6px; }
  .buttons { display: flex; gap: 8px; }
  .check { display: flex; gap: 6px; align-items: center; }
  .how ul { margin: 8px 0 0; padding-left: 18px; font-size: 13px; }
</style>
