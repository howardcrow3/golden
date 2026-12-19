<script lang="ts">
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import type { Invoke, ReplacementRow } from "./api";
  import PlanTag from "./PlanTag.svelte";
  import { formatCents, parseDollars } from "./money";
  import { everyText, nextYear, occurrences, REPLACEMENT_PRESETS } from "./replacements";

  /** Purchases that come back every few years; they feed the plan as costs in those years. */
  let {
    items = $bindable([]),
    thisYear,
    firstBirthYear,
    invoke,
    plan = null,
    states = {},
    onbase,
  }: {
    items: ReplacementRow[];
    thisYear: number;
    /** The first person's birth year: the plan runs until they are 95, and end ages count from it. */
    firstBirthYear: number;
    invoke?: Invoke;
    plan?: number | null;
    states?: Record<string, string>;
    /** Called after an item is copied into the Base plan. */
    onbase?: () => void;
  } = $props();

  let error = $state("");
  let label = $state("");
  let cost = $state("");
  let every = $state("");

  const money = (c: number) => formatCents(c, { whole: true });
  const unused = $derived(REPLACEMENT_PRESETS.filter((p) => !items.some((r) => r.label === p.label)));
  const lifetime = $derived(
    items.reduce((sum, r) => sum + occurrences(r, thisYear, firstBirthYear).reduce((s, o) => s + o.cents, 0), 0),
  );

  function addPreset(p: (typeof REPLACEMENT_PRESETS)[number]) {
    items = [...items, { label: p.label, cents: p.cents, everyYears: p.everyYears }];
  }

  function addCustom() {
    error = "";
    const c = parseDollars(cost);
    const n = Number(every);
    if (!label.trim()) return void (error = "Name it, like Replace the boat.");
    if (c === null || c <= 0) return void (error = "Enter what one purchase costs, in dollars.");
    if (!Number.isInteger(n) || n < 1 || n > 50) return void (error = "Enter how often in years, from 1 to 50.");
    items = [...items, { label: label.trim(), cents: c, everyYears: n }];
    label = cost = every = "";
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      addCustom();
    } else if (e.key === "Escape") {
      label = cost = every = "";
      error = "";
    }
  }

  function update(i: number, patch: Partial<ReplacementRow>) {
    const next = { ...items[i], ...patch };
    for (const k of Object.keys(patch) as (keyof ReplacementRow)[]) {
      if (patch[k] === undefined) delete next[k];
    }
    items[i] = next;
  }

  function setCost(i: number, v: string) {
    const c = parseDollars(v);
    if (c === null || c < 0) return void (error = "Enter the cost in dollars.");
    error = "";
    update(i, { cents: c });
  }
  function setInt(i: number, field: "everyYears" | "firstYear" | "endAge", v: string, lo: number, hi: number, msg: string) {
    if (v.trim() === "" && field !== "everyYears") {
      error = "";
      return update(i, { [field]: undefined });
    }
    const n = Number(v);
    if (!Number.isInteger(n) || n < lo || n > hi) return void (error = msg);
    error = "";
    update(i, { [field]: n });
  }
  function setGrowth(i: number, v: string) {
    if (v.trim() === "") return update(i, { growthBp: undefined });
    const n = Number(v.replace("%", ""));
    if (!Number.isFinite(n) || n < -10 || n > 10) return void (error = "Growth above inflation should be between -10% and 10%.");
    error = "";
    update(i, { growthBp: Math.round(n * 100) || undefined });
  }
</script>

<section class="tb-section" aria-label="Recurring purchases and replacements" data-testid="replacements">
  <TbPanelHead icon="arrows-clockwise" title="Recurring purchases and replacements" />
  <p class="hint">
    Things you buy again every few years. Costs are in today's dollars and keep pace with inflation unless you set growth above it.
  </p>
  <div class="scroll"><table>
      <thead>
        <tr><th>In plan</th><th>What</th><th>Cost each time</th><th>Every (years)</th><th>Next</th><th>Until age</th><th>Growth above inflation</th><th>Over the plan</th><th></th></tr>
      </thead>
      <tbody>
        <tr class="blank" data-testid="replacements-blank" onkeydown={onKey}>
          <td></td>
          <td><input bind:value={label} placeholder="Add one, like Replace the boat" aria-label="Recurring purchase name" /></td>
          <td><input class="num" size="9" bind:value={cost} inputmode="numeric" placeholder="20,000" aria-label="Recurring purchase cost" /></td>
          <td><input class="num" size="3" bind:value={every} inputmode="numeric" placeholder="10" aria-label="Recurring purchase every how many years" /></td>
          <td colspan="5" class="muted">{label.trim() ? "Press Enter to add" : ""}</td>
        </tr>
        {#each items as r, i (r.id ?? `${r.label}-${i}`)}
          {@const times = occurrences(r, thisYear, firstBirthYear)}
          <tr class:off={r.off}>
            <td><input type="checkbox" checked={!r.off} aria-label={`Count ${r.label} in the plan`} onchange={(e) => update(i, { off: e.currentTarget.checked ? undefined : true })} /></td>
            <td><input value={r.label} aria-label={`Name of ${r.label}`} onchange={(e) => update(i, { label: e.currentTarget.value.trim() || r.label })} /></td>
            <td><input class="num" size="9" value={money(r.cents).replace("$", "")} aria-label={`${r.label} cost`} onchange={(e) => setCost(i, e.currentTarget.value)} /></td>
            <td><input class="num" size="3" value={r.everyYears} aria-label={`${r.label} every how many years`} onchange={(e) => setInt(i, "everyYears", e.currentTarget.value, 1, 50, "Enter how often in years, from 1 to 50.")} /></td>
            <td><input class="num" size="5" value={r.firstYear ?? ""} placeholder={String(nextYear(r, thisYear))} aria-label={`${r.label} next purchase year`} onchange={(e) => setInt(i, "firstYear", e.currentTarget.value, thisYear - 60, thisYear + 80, `Enter the year of the next purchase, like ${thisYear + 2}.`)} /></td>
            <td><input class="num" size="3" value={r.endAge ?? ""} placeholder="life" aria-label={`${r.label} last age`} onchange={(e) => setInt(i, "endAge", e.currentTarget.value, 18, 120, "The last age should be between 18 and 120.")} /></td>
            <td><input class="num" size="4" value={r.growthBp ? `${r.growthBp / 100}%` : ""} placeholder="0%" aria-label={`${r.label} growth above inflation`} onchange={(e) => setGrowth(i, e.currentTarget.value)} /></td>
            <td class="num" title={times.map((t) => t.year).join(", ")}>
              {times.length === 0 ? "None" : `${times.length}× · ${money(times.reduce((s, t) => s + t.cents, 0))}`}
            </td>
            <td>
              <PlanTag {invoke} {plan} {states} {onbase} list="replacements" id={r.id} label={r.label} />
              <button type="button" class="link" aria-label={`Remove ${r.label}`} onclick={() => (items = items.filter((_, j) => j !== i))}>Remove</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table></div>
  {#if items.length > 0}
    <p class="hint" data-testid="replacements-total">
      {money(lifetime)} in today's dollars over the plan. Untick one and run the plan to see the difference it makes.
    </p>
  {:else}
    <p class="hint">None yet. Type one into the top row and press Enter, or add a common one below; the costs are typical prices you can change.</p>
  {/if}
  {#if unused.length > 0}
    <div class="presets" aria-label="Common recurring purchases">
      {#each unused as p (p.key)}
        <button type="button" class="chip" onclick={() => addPreset(p)} aria-label={`Add ${p.label}`}>
          + {p.label} <span class="muted">{money(p.cents)} {everyText(p.everyYears)}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  table { width: 100%; border-collapse: collapse; font-size: 13px; margin: 6px 0; }
  th { text-align: left; font-weight: 500; color: var(--muted); padding: 2px 4px; }
  td { padding: 2px 4px; }
  tr.off td { color: var(--muted); }
  tr.off input:not([type="checkbox"]) { text-decoration: line-through; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .scroll { overflow-x: auto; }
  .presets { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { border-radius: 999px; padding: 3px 10px; }
  .muted { color: var(--muted); }
  .blank input { width: 100%; min-width: 0; box-sizing: border-box; border: none; border-bottom: 1px solid var(--accent, #d4a853); background: transparent; color: inherit; font: inherit; }
  .blank input:focus { outline: none; border-bottom-width: 2px; }
  .hint { color: var(--muted); font-size: 13px; }
  .err { color: var(--bad); }
</style>
