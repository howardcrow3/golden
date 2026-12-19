<script lang="ts">
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { onDataChange, PLAN } from "./dataChanges.svelte";
  import { glidePath, saveGlidePath, type GlideRow, type GlideView, type Invoke } from "./api";
  import { lineChart } from "./tbchart";
  import { formatCents, formatPercent } from "./money";

  /**
   * Glide path: the share in stocks falls with age, and each year's return follows the mix.
   * Shows Golden's standard path (labelled as an assumption) until the person changes it, and
   * the plan both ways so they can decide whether to use it.
   */
  let {
    invoke,
    glide = $bindable(undefined),
    version = 0,
    onchange,
  }: { invoke?: Invoke; glide?: GlideRow; version?: number; onchange?: () => void } = $props();

  let view = $state<GlideView | null>(null);
  let error = $state("");
  let busy = $state(false);
  /** The path as typed: percentages and ages. */
  let draft = $state({ start: "", end: "", from: "", to: "" });
  let edited = $state(false);

  function fill(row: GlideRow) {
    draft = { start: String(row.startStockBp / 100), end: String(row.endStockBp / 100), from: String(row.startAge), to: String(row.endAge) };
  }

  /** The draft as a row, or an error message. */
  function rowOf(): GlideRow | string {
    const pct = (s: string) => Number(s.replace("%", "").trim());
    const start = pct(draft.start);
    const end = pct(draft.end);
    const from = Math.round(Number(draft.from));
    const to = Math.round(Number(draft.to));
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || start > 100 || end < 0 || end > 100) return "Stock shares should be 0 to 100 percent.";
    if (!Number.isFinite(from) || !Number.isFinite(to) || from < 0 || to > 120) return "Enter ages from 0 to 120.";
    if (to < from) return "The path should reach its end share at or after the age it starts falling.";
    return { on: glide?.on ?? false, startStockBp: Math.round(start * 100), endStockBp: Math.round(end * 100), startAge: from, endAge: to };
  }

  async function load(preview: GlideRow | null) {
    busy = true;
    error = "";
    try {
      const v = await glidePath(preview, invoke);
      // Nothing usable (no plan to run yet): show nothing rather than half a card.
      if (!v || !Array.isArray(v.years)) return void (view = null);
      view = v;
      if (!edited) fill(v.glide);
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
      await saveGlidePath(row, invoke);
      glide = row;
      edited = false;
      await load(null);
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function reset() {
    try {
      await saveGlidePath(null, invoke);
      glide = undefined;
      edited = false;
      await load(null);
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let inUse = $derived(glide?.on ?? false);
  let mix = $derived(
    view
      ? {
          cats: view.years.map((y) => String(y.age)),
          heads: view.years.map((y) => `Age ${y.age} (${y.year})`),
          series: [
            { name: "Stocks %", color: "var(--s1)", values: view.years.map((y) => Math.round(y.stockShare * 1000) / 10) },
            { name: "Bonds %", color: "var(--s2)", values: view.years.map((y) => Math.round((1 - y.stockShare) * 1000) / 10) },
          ],
          height: 180,
          zero: true,
          format: "count" as const,
          label: "Share in stocks and bonds by age",
        }
      : null,
  );
  let returns = $derived(
    view
      ? {
          cats: view.years.map((y) => String(y.age)),
          heads: view.years.map((y) => `Age ${y.age} (${y.year})`),
          series: [
            { name: "Expected return %", color: "var(--s1)", values: view.years.map((y) => Math.round(y.expectedReturn * 1000) / 10) },
            { name: "Ups and downs %", color: "var(--s3)", values: view.years.map((y) => Math.round(y.volatility * 1000) / 10) },
          ],
          height: 150,
          zero: true,
          format: "count" as const,
          label: "Expected return and volatility by age, after inflation",
        }
      : null,
  );
  const diff = (a: number, b: number) => {
    const d = Math.round(a * 100) - Math.round(b * 100);
    return d === 0 ? "the same" : `${d > 0 ? "+" : ""}${d} points`;
  };
</script>

<section class="card glide" aria-label="Glide path" data-testid="glide-path">
  <TbPanelHead icon="chart-line-down" title="Glide path" />
  <p class="hint">
    Most people hold more stocks while young and shift toward bonds near retirement. With a glide path, each year's return
    follows the mix you hold that year, in the plan and in every simulated future.
  </p>
  {#if view?.assumed}
    <p class="assumed" data-testid="glide-assumed">Assumption: Golden's standard path, {formatPercent(view.glide.startStockBp / 10000, 0)} stocks until {view.glide.startAge}, falling to {formatPercent(view.glide.endStockBp / 10000, 0)} at {view.glide.endAge}. Change it to match your own mix.</p>
  {/if}
  <div class="fields">
    <label>Stocks now (%)<input bind:value={draft.start} inputmode="decimal" aria-label="Stocks now percent" /></label>
    <label>Starts falling at age<input bind:value={draft.from} inputmode="numeric" aria-label="Glide starts at age" /></label>
    <label>Stocks at the end (%)<input bind:value={draft.end} inputmode="decimal" aria-label="Stocks at the end percent" /></label>
    <label>Reached at age<input bind:value={draft.to} inputmode="numeric" aria-label="Glide ends at age" /></label>
    <button type="button" onclick={preview} disabled={busy}>{busy ? "Working…" : "Show"}</button>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if view}
    {#if mix}<div use:lineChart={mix} data-testid="glide-mix-chart"></div>{/if}
    {#if returns}<div use:lineChart={returns} data-testid="glide-return-chart"></div>{/if}
    <table class="compare" data-testid="glide-compare">
      <thead><tr><th></th><th>Fixed 60/40</th><th>This glide path</th></tr></thead>
      <tbody>
        <tr><td>Chance the money lasts</td><td class="num">{formatPercent(view.fixed.successRate, 0)}</td><td class="num">{formatPercent(view.glided.successRate, 0)} <span class="muted">({diff(view.glided.successRate, view.fixed.successRate)})</span></td></tr>
        <tr><td>Middle outcome at the end</td><td class="num">{formatCents(view.fixed.p50Cents, { whole: true })}</td><td class="num">{formatCents(view.glided.p50Cents, { whole: true })}</td></tr>
      </tbody>
    </table>
    <div class="actions">
      {#if inUse && !edited}
        <span class="on" data-testid="glide-in-use">In use in this plan.</span>
        <button type="button" onclick={() => use(false)}>Stop using it</button>
      {:else}
        <button type="button" class="primary" onclick={() => use(true)}>Use this glide path in my plan</button>
      {/if}
      {#if glide}<button type="button" class="link" onclick={reset}>Back to the standard path</button>{/if}
    </div>
    <p class="note">
      Assumptions, after inflation: stocks {formatPercent(view.classes.stockReturn)} a year with {formatPercent(view.classes.stockVolatility, 0)} swings,
      bonds {formatPercent(view.classes.bondReturn)} with {formatPercent(view.classes.bondVolatility, 0)}. Your return assumption ({formatPercent(view.planReturn)})
      stands for a 60/40 mix; other mixes are moved up or down from it.
      {#if view.example}Shown for the example plan until you enter your own household.{/if}
    </p>
  {/if}
</section>

<style>
  .glide { margin: 16px 0; }
  .hint, .note, .muted { color: var(--muted); font-size: 13px; }
  .assumed { font-size: 13px; padding: 6px 10px; border-radius: var(--r-sm); background: var(--accent-soft); }
  .fields { display: flex; gap: 10px; flex-wrap: wrap; align-items: end; margin: 8px 0; }
  .fields label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .fields input { width: 110px; }
  .compare { border-collapse: collapse; margin: 8px 0; font-size: 13px; }
  .compare th, .compare td { padding: 4px 12px 4px 0; text-align: left; }
  .actions { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .on { color: var(--good); font-size: 13px; }
  .err { color: var(--bad); }
</style>
