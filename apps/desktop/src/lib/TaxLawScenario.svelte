<script lang="ts">
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { onDataChange, PLAN } from "./dataChanges.svelte";
  import { saveTaxLaw, taxLaw, type Invoke, type TaxLawRow, type TaxLawView } from "./api";
  import { columnsChart } from "./tbchart";
  import { formatCents, formatPercent } from "./money";

  /**
   * What if federal tax law changes? Runs the plan under today's law and under a change from a
   * chosen year, side by side. Starts with "rates 10% higher from 2030" as a labelled what-if.
   */
  let {
    invoke,
    law = $bindable(undefined),
    version = 0,
    onchange,
  }: { invoke?: Invoke; law?: TaxLawRow; version?: number; onchange?: () => void } = $props();

  let view = $state<TaxLawView | null>(null);
  let error = $state("");
  let busy = $state(false);
  let draft = $state({ preset: "higher", from: "2030", rate: "10", deduction: "0", pre2018: false });
  let edited = $state(false);

  function fill(r: TaxLawRow) {
    draft = { preset: r.preset, from: String(r.fromYear), rate: String(r.rateChangeBp / 100), deduction: String(r.deductionChangeBp / 100), pre2018: r.pre2018Rates };
  }

  function rowOf(): TaxLawRow | string {
    const from = Math.round(Number(draft.from));
    const rate = Number(draft.rate);
    const ded = Number(draft.deduction);
    if (!Number.isFinite(from) || from < 2000 || from > 2200) return "Enter the year the change starts.";
    if (!Number.isFinite(rate) || rate < -50 || rate > 100) return "Rate change should be between -50% and +100%.";
    if (!Number.isFinite(ded) || ded < -90 || ded > 100) return "Standard deduction change should be between -90% and +100%.";
    return { on: law?.on ?? false, preset: draft.preset, fromYear: from, rateChangeBp: Math.round(rate * 100), pre2018Rates: draft.pre2018, deductionChangeBp: Math.round(ded * 100) };
  }

  async function load(preview: TaxLawRow | null) {
    busy = true;
    error = "";
    try {
      const v = await taxLaw(preview, invoke);
      // Nothing usable (no plan to run yet): show nothing rather than half a card.
      if (!v || !Array.isArray(v.years)) return void (view = null);
      view = v;
      if (!edited) fill(v.taxLaw);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    version;
    edited = false;
    load(null).then(() => {
      // A plan that can't run yet is explained on the plan itself; keep this card quiet.
      if (!view) error = "";
    });
  });
  // Changes made anywhere show at once, unless a change is being previewed here.
  $effect(() =>
    onDataChange(PLAN, () => {
      if (!edited) void load(null);
    }),
  );

  /** Picking a ready-made change fills in its figures and shows it. */
  function pick(key: string) {
    const p = view?.presets.find((x) => x.key === key);
    draft.preset = key;
    if (p) {
      draft.rate = String(Math.round(p.law.rateChange * 1000) / 10);
      draft.deduction = String(Math.round(p.law.deductionChange * 1000) / 10);
      draft.pre2018 = p.law.pre2018Rates;
      preview();
    }
  }

  function preview() {
    const r = rowOf();
    if (typeof r === "string") return void (error = r);
    edited = true;
    load(r);
  }

  async function use(on: boolean) {
    const r = rowOf();
    if (typeof r === "string") return void (error = r);
    const row = { ...r, on };
    try {
      await saveTaxLaw(row, invoke);
      law = row;
      edited = false;
      await load(null);
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let inUse = $derived(law?.on ?? false);
  let changed = $derived(view ? view.years.filter((y) => y.year >= view!.taxLaw.fromYear) : []);
  let chart = $derived(
    view && changed.length
      ? {
          cats: changed.map((y) => String(y.year)),
          series: [
            { name: "Today's law", color: "var(--s3)", values: changed.map((y) => y.todayLawCents / 100) },
            { name: "Changed law", color: "var(--s1)", values: changed.map((y) => y.changedLawCents / 100) },
          ],
          height: 180,
          label: "Taxes each year on the average path, both ways",
        }
      : null,
  );
  let extra = $derived(view ? view.changedLaw.lifetimeTaxesCents - view.todayLaw.lifetimeTaxesCents : 0);
  /** 22% as "22%", 24.2% as "24.2%". */
  const rate = (r: number) => formatPercent(r, Math.round(r * 1000) % 10 ? 1 : 0);
  let detail = $derived(view?.presets.find((p) => p.key === draft.preset)?.detail ?? "Your own change.");
</script>

<section class="card taxlaw" aria-label="Tax law change" data-testid="tax-law">
  <TbPanelHead icon="gavel" title="What if tax law changes?" />
  <p class="hint">Today's federal rates have no end date, but Congress can change them. Run your plan both ways to see how much a change would matter.</p>
  {#if view?.assumed}
    <p class="assumed" data-testid="tax-law-assumed">Example what-if: every federal rate a tenth higher from 2030. Pick another change or set your own.</p>
  {/if}
  <div class="presets" role="radiogroup" aria-label="Tax change">
    {#each view?.presets ?? [] as p}
      <label class="preset"><input type="radio" name="taxlaw-preset" value={p.key} checked={draft.preset === p.key} onchange={() => pick(p.key)} /> {p.label}</label>
    {/each}
    <label class="preset"><input type="radio" name="taxlaw-preset" value="custom" checked={draft.preset === "custom"} onchange={() => (draft.preset = "custom")} /> My own</label>
  </div>
  <p class="detail">{detail}</p>
  <div class="fields">
    <label>From year<input bind:value={draft.from} inputmode="numeric" aria-label="Tax change from year" /></label>
    <label>Every rate changes by (%)<input bind:value={draft.rate} inputmode="decimal" aria-label="Rate change percent" oninput={() => (draft.preset = "custom")} /></label>
    <label>Standard deduction changes by (%)<input bind:value={draft.deduction} inputmode="decimal" aria-label="Deduction change percent" oninput={() => (draft.preset = "custom")} /></label>
    <label class="check"><input type="checkbox" bind:checked={draft.pre2018} onchange={() => (draft.preset = "custom")} /> Use pre-2018 rates</label>
    <button type="button" onclick={preview} disabled={busy}>{busy ? "Working…" : "Compare"}</button>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if view}
    <table class="compare" data-testid="tax-law-compare">
      <thead><tr><th></th><th>Today's law</th><th>Changed law</th></tr></thead>
      <tbody>
        <tr><td>Chance the money lasts</td><td class="num">{formatPercent(view.todayLaw.successRate, 0)}</td><td class="num">{formatPercent(view.changedLaw.successRate, 0)}</td></tr>
        <tr><td>Taxes over the plan</td><td class="num">{formatCents(view.todayLaw.lifetimeTaxesCents, { whole: true })}</td><td class="num">{formatCents(view.changedLaw.lifetimeTaxesCents, { whole: true })}</td></tr>
        <tr><td>Left at the end (average path)</td><td class="num">{formatCents(view.todayLaw.finalCents, { whole: true })}</td><td class="num">{formatCents(view.changedLaw.finalCents, { whole: true })}</td></tr>
      </tbody>
    </table>
    <p data-testid="tax-law-answer">
      {#if extra > 0}The change would cost about <strong>{formatCents(extra, { whole: true })}</strong> more in tax over the plan (today's dollars).
      {:else if extra < 0}The change would save about <strong>{formatCents(-extra, { whole: true })}</strong> in tax over the plan.
      {:else}The change makes no difference to your taxes.{/if}
    </p>
    <p class="rates">Federal rates: today {view.todayRates.map(rate).join(", ")}; changed {view.changedRates.map(rate).join(", ")}.</p>
    {#if chart}<div use:columnsChart={chart} data-testid="tax-law-chart"></div>{/if}
    <div class="actions">
      {#if inUse && !edited}
        <span class="on" data-testid="tax-law-in-use">This plan assumes the change.</span>
        <button type="button" onclick={() => use(false)}>Plan with today's law</button>
      {:else}
        <button type="button" onclick={() => use(true)}>Assume this change in my plan</button>
      {/if}
    </div>
    <p class="note">State taxes stay as they are today. {#if view.example}Shown for the example plan until you enter your own household.{/if}</p>
  {/if}
</section>

<style>
  .taxlaw { margin: 16px 0; }
  .hint, .note, .detail, .rates { color: var(--muted); font-size: 13px; }
  .assumed { font-size: 13px; padding: 6px 10px; border-radius: var(--r-sm); background: var(--accent-soft); }
  .presets { display: flex; gap: 14px; flex-wrap: wrap; margin: 6px 0; font-size: 13px; }
  .fields { display: flex; gap: 10px; flex-wrap: wrap; align-items: end; margin: 8px 0; }
  .fields label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .fields label.check { flex-direction: row; align-items: center; }
  .fields input:not([type="checkbox"]) { width: 110px; }
  .compare { border-collapse: collapse; margin: 8px 0; font-size: 13px; }
  .compare th, .compare td { padding: 4px 12px 4px 0; text-align: left; }
  .actions { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .on { color: var(--good); font-size: 13px; }
  .err { color: var(--bad); }
</style>
