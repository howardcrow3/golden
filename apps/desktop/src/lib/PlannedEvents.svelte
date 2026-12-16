<script lang="ts">
  import type { EventRow, Invoke } from "./api";
  import PlanTag from "./PlanTag.svelte";
  import { formatCents, parseDollars } from "./money";

  /** The plan's one-off costs and windfalls; switch one off to see the plan without it. */
  let {
    events = $bindable([]),
    thisYear,
    invoke,
    plan = null,
    states = {},
    onbase,
  }: { events: EventRow[]; thisYear: number; invoke?: Invoke; plan?: number | null; states?: Record<string, string>; onbase?: () => void } = $props();
  let label = $state("");
  let year = $state("");
  let amount = $state("");
  let kind = $state<"cost" | "in">("cost");
  let error = $state("");

  function add() {
    error = "";
    const y = Number(year);
    const c = parseDollars(amount);
    if (!label.trim()) return void (error = "Name it, like New roof.");
    if (!Number.isInteger(y) || y < thisYear || y > thisYear + 80) return void (error = `Enter a year from ${thisYear}.`);
    if (c === null || c <= 0) return void (error = "Enter the amount in dollars.");
    events = [...events, { label: label.trim(), year: y, cents: kind === "cost" ? c : -c }];
    label = "";
    year = "";
    amount = "";
  }
</script>

<section class="card" aria-label="Planned costs and windfalls" data-testid="planned-events">
  <h3>Planned costs and windfalls</h3>
  {#if events.length === 0}
    <p class="hint">Nothing planned yet. Add a roof, a car, tuition, or an inheritance.</p>
  {:else}
    <ul>
      {#each events as e, i}
        <li class:off={e.off}>
          <label class="check"><input type="checkbox" checked={!e.off} onchange={(ev) => { events[i] = { ...e, off: !ev.currentTarget.checked || undefined }; }} aria-label={`Count ${e.label} in the plan`} /> {e.label}</label>
          <span>{e.year}</span>
          <span class="num">{e.cents < 0 ? "+" : ""}{formatCents(Math.abs(e.cents), { whole: true })}</span>
          <span><PlanTag {invoke} {plan} {states} {onbase} list="events" id={e.id} label={e.label} /></span>
          <button type="button" class="link" onclick={() => (events = events.filter((_, j) => j !== i))} aria-label={`Remove ${e.label}`}>Remove</button>
        </li>
      {/each}
    </ul>
    <p class="hint">Untick one and run the plan to see the difference it makes.</p>
  {/if}
  <div class="add">
    <input bind:value={label} placeholder="New roof" aria-label="Event name" />
    <input bind:value={year} size="5" placeholder={String(thisYear + 2)} aria-label="Event year" />
    <select bind:value={kind} aria-label="Event kind"><option value="cost">Cost</option><option value="in">Money in</option></select>
    <input bind:value={amount} inputmode="numeric" placeholder="25,000" aria-label="Event amount" />
    <button type="button" onclick={add}>Add</button>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  ul { list-style: none; padding: 0; margin: 4px 0; }
  li { display: grid; grid-template-columns: 1fr auto auto auto auto; gap: 12px; align-items: center; padding: 3px 0; }
  li.off { color: var(--muted); text-decoration: line-through; }
  .add { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 6px; }
  .hint { color: var(--muted); font-size: 13px; }
  .err { color: var(--bad); }
</style>
