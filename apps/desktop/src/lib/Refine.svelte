<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import { getAssumptions, keepAllAssumptions, keepAssumption, refinePlan, setPick, type AssumptionRow, type Invoke, type Refine, type RefineItem } from "./api";
  import { optionText } from "./assumptions";

  let { invoke, version = 0, onpick }: { invoke?: Invoke; version?: number; onpick?: (key: string, label: string) => void } = $props();

  let data = $state<Refine | null>(null);
  let options = $state<Record<string, AssumptionRow>>({});
  let error = $state("");
  let open = $state(false);
  let changing = $state("");

  /** Where on the Retirement page each value is changed. */
  const FIELD: Record<string, string> = {
    spending_rule: "Spending rule",
    withdrawal_order: "Withdrawal order",
    health: "Include healthcare estimates",
    ltc_cost: "Long-term care cost",
    medicare: "Include Medicare premiums",
    needs: "Needs per year",
  };
  /** Values that can only be kept for now (no other choice yet). */
  const FIXED = new Set(["leftover"]);

  async function load() {
    try {
      const r = await refinePlan(invoke);
      // Show nothing until there is a real answer.
      data = r && Array.isArray(r.items) ? r : null;
      const got = await getAssumptions(invoke).catch(() => [] as AssumptionRow[]);
      const rows = Array.isArray(got) ? got : [];
      options = Object.fromEntries(rows.map((r) => [r.key, r]));
      error = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track(...PLAN);
    void version;
    load();
  });

  async function keep(item: RefineItem) {
    try {
      data = await keepAssumption(item.key, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function keepAll() {
    try {
      data = await keepAllAssumptions(invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function change(item: RefineItem) {
    if (item.pickKey) {
      changing = changing === item.key ? "" : item.key;
      return;
    }
    const label = FIELD[item.key] ?? (item.key.startsWith("ss:") || item.key.startsWith("retire:") ? "People" : "");
    const el = label ? document.querySelector<HTMLElement>(`[aria-label="${label}"]`) : null;
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
    el?.focus();
  }

  async function pick(item: RefineItem, label: string) {
    if (!item.pickKey) return;
    try {
      await setPick(item.pickKey, label, invoke);
      changing = "";
      onpick?.(item.pickKey, label);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let shown = $derived(data ? (open ? data.items : data.items.filter((i) => i.status === "assumed")) : []);
</script>

{#if data}
  <section class="tb-section refine" aria-label="Refine your plan" data-testid="refine">
    <h2>Refine your plan</h2>
    {#if data.example}
      <p class="warn">These are example figures, not yours yet. Enter your household below and run the plan, then check each value Golden assumed.</p>
    {/if}
    {#if data.toReview > 0}
      <p class="muted">Golden filled in {data.toReview} {data.toReview === 1 ? "value" : "values"} for you. Keep each one or change it.</p>
    {:else}
      <p class="muted" data-testid="refine-done">You've looked at every value Golden assumed.</p>
    {/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#each shown as item (item.key)}
      <div class="item" data-testid="refine-item">
        <div class="text">
          <b>{item.label}</b>: {item.value}
          <div class="muted small">{item.why}</div>
        </div>
        <div class="btns">
          {#if item.status === "assumed"}
            <button type="button" onclick={() => keep(item)} aria-label={`Keep ${item.label}`}>Keep</button>
          {:else}
            <span class="muted small">{item.status === "kept" ? "Kept" : "Yours"}</span>
          {/if}
          {#if !FIXED.has(item.key)}<button type="button" onclick={() => change(item)} aria-label={`Change ${item.label}`}>Change</button>{/if}
        </div>
        {#if changing === item.key && item.pickKey && options[item.pickKey]}
          {@const row = options[item.pickKey]}
          <div class="choices">
            {#each row.options as o (o.label)}
              <button type="button" aria-pressed={o.label === row.active} onclick={() => pick(item, o.label)}>{optionText(o)}</button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
    <div class="btns foot">
      {#if data.toReview > 1}<button type="button" onclick={keepAll}>Keep all {data.toReview}</button>{/if}
      <button type="button" class="link" onclick={() => (open = !open)}>{open ? "Show only what needs a look" : "Show everything, including what you set"}</button>
    </div>
  </section>
{/if}

<style>
  .item { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 8px 16px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .text { flex: 1 1 320px; }
  .btns { display: flex; gap: 8px; align-items: center; }
  .foot { margin-top: 10px; }
  .choices { flex-basis: 100%; display: flex; gap: 8px; flex-wrap: wrap; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .warn { color: var(--warn, var(--bad)); }
  .err { color: var(--bad); }
</style>
