<script lang="ts">
  // Life map: everyone's life in years, months or weeks, coloured by chapter, with the plan's milestones.
  import type { Milestone, PersonRow } from "./api";
  import { ASSUMED_AGE, birthOrAssumed, chapterSpans, defaultChapters, lifeCells, loadChapters, milestoneSpots, perRow, saveChapters, tidy, type Chapter, type LifeUnit } from "./lifeMap";

  let { people = [], milestones = [], horizonAge = 95, today = new Date() }: { people?: PersonRow[]; milestones?: Milestone[]; horizonAge?: number; today?: Date } = $props();
  const COLORS = ["var(--s3)", "var(--s1)", "var(--s2)", "var(--accent)", "var(--danger)", "var(--muted)"];

  let who = $state(0);
  let unit = $state<LifeUnit>("years");
  let own = $state<Chapter[] | null>(loadChapters());
  let editing = $state(false);
  let draft = $state<Chapter[]>([]);
  let hover = $state("");

  let person = $derived(people[who] ?? people[0]);
  let b = $derived(birthOrAssumed(person?.birthDate, today));
  let chapters = $derived(own ?? defaultChapters(person?.retireAge ?? 67));
  let cells = $derived(lifeCells(b.birth, horizonAge, unit, today, chapters));
  let spots = $derived(milestoneSpots(milestones, cells, b.birth.getFullYear()));
  let spans = $derived(chapterSpans(chapters, horizonAge));
  let size = $derived(unit === "weeks" ? 9 : unit === "months" ? 14 : 30);
  let gap = $derived(unit === "weeks" ? 2 : 3);
  let rows = $derived(cells.length ? Math.max(...cells.map((c) => c.row)) + 1 : 0);
  let W = $derived(36 + perRow(unit) * (size + gap));
  let H = $derived(rows * (size + gap) + 4);
  const fill = (k: number) => (k < 0 ? "var(--line)" : COLORS[k % COLORS.length]);

  function startEdit() {
    draft = chapters.map((c) => ({ ...c }));
    opened = JSON.stringify(tidy(draft));
    editing = true;
  }
  /** The chapters as the editor opened, so opening it alone saves nothing. */
  let opened = "";
  // Chapter edits apply and save as they are typed; "Done" closes the editor.
  $effect(() => {
    if (!editing) return;
    const next = tidy($state.snapshot(draft) as Chapter[]);
    const text = JSON.stringify(next);
    if (text === opened || text === JSON.stringify($state.snapshot(own))) return;
    opened = "";
    own = next;
    saveChapters(next);
  });
  function keep() {
    editing = false;
  }
  function reset() {
    own = null;
    saveChapters(null);
    editing = false;
  }
</script>

<div class="lm" data-testid="life-map">
  <div class="bar">
    {#if people.length > 1}
      <select aria-label="Whose life" bind:value={who}>
        {#each people as p, i}<option value={i}>{p.name || `Person ${i + 1}`}</option>{/each}
      </select>
    {/if}
    <div class="tb-seg" role="group" aria-label="Show life in">
      {#each ["years", "months", "weeks"] as u}
        <button type="button" aria-pressed={unit === u} onclick={() => (unit = u as LifeUnit)}>{u[0].toUpperCase() + u.slice(1)}</button>
      {/each}
    </div>
    <button type="button" onclick={startEdit}>Edit chapters</button>
  </div>

  {#if b.assumed}
    <p class="assume" data-testid="lm-assumed">No birth date yet, so this map assumes {person?.name || "you"} {person?.name ? "is" : "are"} {ASSUMED_AGE} today. Add birth dates on Retirement or in Settings &gt; Family.</p>
  {/if}

  {#if editing}
    <div class="cardx edit" data-testid="lm-editor">
      <p class="hint">A chapter runs from its starting age until the next chapter starts.</p>
      {#each draft as c, i}
        <div class="row">
          <input aria-label={`Chapter ${i + 1} name`} bind:value={c.name} />
          <label>from age <input type="number" min="0" max="120" aria-label={`Chapter ${i + 1} starts at age`} bind:value={c.start} /></label>
          <button type="button" class="x" aria-label={`Remove chapter ${i + 1}`} onclick={() => (draft = draft.filter((_, k) => k !== i))}>×</button>
        </div>
      {/each}
      <div class="row">
        <button type="button" onclick={() => (draft = [...draft, { name: "New chapter", start: Math.min(120, (draft.at(-1)?.start ?? 0) + 5) }])}>Add a chapter</button>
        <button type="button" onclick={keep}>Done</button>
        <button type="button" class="link" onclick={reset}>Use the plan's chapters</button>
      </div>
    </div>
  {/if}

  <div class="tb-legend" data-testid="lm-legend">
    {#each spans as s, i}<span><i style={`background:${fill(i)}`}></i>{s.name} ({s.from}–{s.to}, {s.years} yrs)</span>{/each}
    <span><i class="past"></i>Already lived</span>
  </div>

  <div class="tb-chart">
    <svg viewBox={`0 0 ${W} ${H}`} width={W} role="img" aria-label={`Life map in ${unit}`} onmouseleave={() => (hover = "")}>
      {#each Array(rows) as _, r}
        {#if unit !== "years" ? r % 10 === 0 : true}
          <text x="30" y={r * (size + gap) + size - 1} text-anchor="end" class="ax">{unit === "years" ? r * 10 : r}</text>
        {/if}
      {/each}
      {#each cells as c}
        <rect x={36 + c.col * (size + gap)} y={c.row * (size + gap)} width={size} height={size} rx={unit === "years" ? 3 : 1}
          fill={c.past ? "none" : fill(c.chapter)} stroke={c.past ? fill(c.chapter) : "none"} stroke-width="1"
          role="presentation" onmouseenter={() => (hover = c.label)} />
      {/each}
      {#each spots as s}
        <circle cx={36 + s.cell.col * (size + gap) + size / 2} cy={s.cell.row * (size + gap) + size / 2} r={Math.max(3, size / 3)} fill="var(--ink)" stroke="var(--surface)" stroke-width="1.5">
          <title>{s.m.label} ({s.m.year})</title>
        </circle>
      {/each}
    </svg>
  </div>
  <p class="hint" data-testid="lm-hover">{hover || "Hover over a square for its age and date. Dots are the plan's milestones."}</p>

  {#if spots.length}
    <ul class="ms" data-testid="lm-milestones">
      {#each spots as s}<li><strong>{s.m.year}</strong> age {s.cell.age}: {s.m.label}</li>{/each}
    </ul>
  {/if}
</div>

<style>
  .lm { display: grid; gap: 10px; }
  .bar { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .assume { background: var(--selected); border: 1px solid var(--line); border-radius: var(--r-md); padding: 6px 10px; margin: 0; font-size: 12.5px; }
  .edit { display: grid; gap: 6px; }
  .row { display: flex; gap: 8px; align-items: center; }
  .row input[type="number"] { width: 64px; }
  .x { border: none; background: none; color: var(--muted); }
  .past { background: none !important; border: 1px solid var(--muted); }
  .ax { font-size: 10px; fill: var(--muted); }
  .tb-chart { overflow: auto; max-height: 560px; }
  .ms { margin: 0; padding-left: 18px; font-size: 12.5px; }
  .hint { color: var(--muted); margin: 0; font-size: 12px; }
</style>
