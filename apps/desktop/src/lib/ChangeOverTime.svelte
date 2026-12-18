<script lang="ts">
  import type { ChangeRow } from "./api";
  import { describeChange, describeSchedule, isFlat, parsePercent, PRESETS, scheduleAmounts, type Schedule } from "./scheduleMath";
  import { formatCents, parseDollars } from "./money";

  /**
   * "Change over time" for one amount: a yearly growth rate above inflation, an optional limit,
   * and steps in chosen years. With nothing set the amount keeps pace with inflation, which is
   * what the plan assumed before; a person only opens this to refine it.
   */
  let {
    schedule = {},
    onchange,
    baseCents = 0,
    firstYear,
    lastYear,
    what,
    income = true,
  }: { schedule: Schedule; baseCents?: number; firstYear: number; lastYear: number; what: string; income?: boolean; onchange: (s: Schedule) => void } = $props();

  let error = $state("");
  // The new change being typed.
  let cYear = $state("");
  let cKind = $state<"step" | "set" | "growth">("step");
  let cValue = $state("");
  let cGrowth = $state("");
  let cNote = $state("");

  const growthText = $derived(schedule.growthBp ? String(schedule.growthBp / 100) : "");
  const limitText = $derived(schedule.limitCents != null ? formatCents(schedule.limitCents, { whole: true }).replace("$", "") : "");
  const amounts = $derived(scheduleAmounts(baseCents, schedule, firstYear, Math.max(firstYear, lastYear)));
  const peak = $derived(Math.max(1, ...amounts.map((a) => a.cents)));
  const points = $derived(
    amounts.length < 2
      ? ""
      : amounts.map((a, i) => `${((i / (amounts.length - 1)) * 200).toFixed(1)},${(40 - (a.cents / peak) * 36).toFixed(1)}`).join(" "),
  );
  /** A few labelled years for the preview. */
  const marks = $derived.by(() => {
    if (amounts.length === 0) return [];
    const picks = new Set<number>([0, amounts.length - 1]);
    for (const c of schedule.changes ?? []) {
      const i = amounts.findIndex((a) => a.year === c.year);
      if (i >= 0) picks.add(i);
    }
    return [...picks].sort((a, b) => a - b).slice(0, 6).map((i) => amounts[i]);
  });

  function setGrowth(text: string) {
    error = "";
    try {
      const bp = parsePercent(text, "Yearly change", -50, 50);
      onchange({ ...schedule, growthBp: bp ?? undefined });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function setLimit(text: string) {
    error = "";
    const t = text.trim();
    if (!t) return void onchange({ ...schedule, limitCents: undefined });
    const c = parseDollars(t);
    if (c === null || c < 0) return void (error = "Limit: enter a dollar amount, or leave it empty.");
    onchange({ ...schedule, limitCents: c });
  }

  function usePreset(id: string) {
    const p = PRESETS.find((x) => x.id === id);
    if (!p) return;
    error = "";
    onchange(p.make(firstYear, baseCents));
  }

  function addChange() {
    error = "";
    const y = Number(cYear.trim());
    if (!Number.isInteger(y) || y < firstYear - 80 || y > firstYear + 80) return void (error = `Change: enter the year it happens, like ${firstYear + 5}.`);
    const row: ChangeRow = { year: y };
    try {
      if (cKind === "set") {
        const c = parseDollars(cValue);
        if (c === null || c < 0) throw new Error("Change: enter the new yearly amount in dollars.");
        row.setCents = c;
      } else if (cKind === "step") {
        const bp = parsePercent(cValue, "Change", -100, 1000);
        if (bp === null) throw new Error("Change: enter the percentage, like 10 for a raise or -20 for a cut.");
        row.stepBp = bp;
      } else {
        const bp = parsePercent(cValue, "Yearly change from then", -50, 50);
        if (bp === null) throw new Error("Change: enter the new yearly percentage, like 0 or -2.");
        row.growthBp = bp;
      }
      if (cKind !== "growth") {
        const g = parsePercent(cGrowth, "Then each year", -50, 50);
        if (g !== null) row.growthBp = g;
      }
    } catch (e) {
      return void (error = e instanceof Error ? e.message : String(e));
    }
    if (cNote.trim()) row.note = cNote.trim();
    onchange({ ...schedule, changes: [...(schedule.changes ?? []), row].sort((a, b) => a.year - b.year) });
    cYear = cValue = cGrowth = cNote = "";
  }

  function removeChange(i: number) {
    const changes = (schedule.changes ?? []).filter((_, j) => j !== i);
    onchange({ ...schedule, changes: changes.length ? changes : undefined });
  }
</script>

<details class="cot" data-testid="change-over-time">
  <summary aria-label={`Change over time for ${what}`}><span class="cue">Change over time:</span> {describeSchedule(schedule)}{#if isFlat(schedule)}{" "}<span class="default">(default)</span>{/if}</summary>
  <div class="body">
    <p class="hint">Golden plans in today's dollars, so by default {what} keeps pace with inflation. Pick a pattern or set your own.</p>
    <div class="row">
      <label>Pattern
        <select aria-label={`Pattern for ${what}`} onchange={(e) => { usePreset(e.currentTarget.value); e.currentTarget.value = ""; }}>
          <option value="">Choose a pattern…</option>
          {#each PRESETS.filter((p) => p.forIncome === income || p.id === "flat") as p}<option value={p.id}>{p.label}</option>{/each}
        </select>
      </label>
      <label>Each year, above inflation (%)
        <input value={growthText} placeholder="0" size="6" aria-label={`Yearly change for ${what}`} onchange={(e) => setGrowth(e.currentTarget.value)} />
      </label>
      <label>{(schedule.growthBp ?? 0) < 0 ? "Stop falling at" : "Stop growing at"}
        <input value={limitText} placeholder="no limit" size="10" aria-label={`Limit for ${what}`} onchange={(e) => setLimit(e.currentTarget.value)} />
      </label>
    </div>

    {#if schedule.changes?.length}
      <ul class="changes">
        {#each schedule.changes as c, i}
          <li>
            <span>{describeChange(c)}{#if c.note} <em>({c.note})</em>{/if}</span>
            <button type="button" class="link" onclick={() => removeChange(i)} aria-label={`Remove the ${c.year} change to ${what}`}>Remove</button>
          </li>
        {/each}
      </ul>
    {/if}

    <div class="row add">
      <label>In year <input bind:value={cYear} size="5" placeholder={String(firstYear + 5)} aria-label={`Change year for ${what}`} /></label>
      <label>It
        <select bind:value={cKind} aria-label={`Change kind for ${what}`}>
          <option value="step">rises or drops by %</option>
          <option value="set">becomes a new amount</option>
          <option value="growth">changes its yearly rate</option>
        </select>
      </label>
      <label>{cKind === "set" ? "New amount per year" : cKind === "step" ? "By % (minus for a cut)" : "New yearly %"}
        <input bind:value={cValue} size="8" placeholder={cKind === "set" ? "60,000" : cKind === "step" ? "10" : "-1"} aria-label={`Change amount for ${what}`} />
      </label>
      {#if cKind !== "growth"}
        <label>Then each year % <input bind:value={cGrowth} size="5" placeholder="same" aria-label={`Rate after the change for ${what}`} /></label>
      {/if}
      <label>Why <input bind:value={cNote} size="12" placeholder={income ? "Promotion" : "Kids leave home"} aria-label={`Change note for ${what}`} /></label>
      <button type="button" onclick={addChange}>Add change</button>
    </div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}

    {#if baseCents > 0 && !isFlat(schedule) && points}
      <figure class="preview" aria-label={`How ${what} changes`}>
        <svg viewBox="0 0 200 42" preserveAspectRatio="none" role="img" aria-hidden="true"><polyline {points} /></svg>
        <figcaption>
          {#each marks as m}<span>{m.year}: {formatCents(m.cents, { whole: true })}</span>{/each}
        </figcaption>
      </figure>
    {/if}
  </div>
</details>

<style>
  .cot { font-size: 13px; margin: 2px 0 6px; flex-basis: 100%; }
  .cot summary { cursor: pointer; color: var(--muted); }
  .cue { color: var(--text, inherit); }
  .default { color: var(--muted); }
  .body { padding: 8px 0 4px 14px; border-left: 2px solid var(--line, #ddd); margin-top: 6px; }
  .row { display: flex; gap: 12px; flex-wrap: wrap; align-items: end; margin-bottom: 8px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .changes { list-style: none; padding: 0; margin: 4px 0 8px; }
  .changes li { display: flex; gap: 12px; align-items: center; padding: 2px 0; }
  .hint { color: var(--muted); margin: 0 0 8px; }
  .err { color: var(--bad); }
  .preview { margin: 6px 0 0; max-width: 420px; }
  .preview svg { width: 100%; height: 42px; display: block; }
  .preview polyline { fill: none; stroke: var(--accent, #b8860b); stroke-width: 1.5; vector-effect: non-scaling-stroke; }
  .preview figcaption { display: flex; justify-content: space-between; gap: 8px; color: var(--muted); font-size: 11px; flex-wrap: wrap; }
</style>
