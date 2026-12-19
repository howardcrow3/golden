<script lang="ts">
  import type { EventRow, Invoke, PayFrom } from "./api";
  import PlanTag from "./PlanTag.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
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
  const SOURCES: { value: PayFrom | ""; label: string }[] = [
    { value: "", label: "Usual order" },
    { value: "cash", label: "From cash" },
    { value: "taxable", label: "From taxable investments" },
    { value: "traditional", label: "From pre-tax (401k/IRA)" },
    { value: "roth", label: "From Roth" },
  ];
  function setSource(i: number, v: string) {
    const { payFrom: _drop, ...rest } = events[i];
    events[i] = v ? { ...rest, payFrom: v as PayFrom } : rest;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      add();
    } else if (e.key === "Escape") {
      label = year = amount = "";
      error = "";
    }
  }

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

<section class="tb-section" aria-label="Planned costs and windfalls" data-testid="planned-events">
  <TbPanelHead icon="calendar-dots" title="Planned costs and windfalls" />
  <ul>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Enter in any field adds the line) -->
    <li class="blank" data-testid="events-blank" onkeydown={onKey}>
      <input bind:value={label} placeholder="Add one, like New roof" aria-label="Event name" />
      <input bind:value={year} inputmode="numeric" placeholder={String(thisYear + 2)} aria-label="Event year" />
      <input class="num" bind:value={amount} inputmode="numeric" placeholder="25,000" aria-label="Event amount" />
      <select bind:value={kind} aria-label="Event kind"><option value="cost">Cost</option><option value="in">Money in</option></select>
      <span class="muted">{label.trim() ? "Enter to add" : ""}</span>
      <span></span>
    </li>
    {#each events as e, i}
      <li class:off={e.off}>
        <label class="check"><input type="checkbox" checked={!e.off} onchange={(ev) => { events[i] = { ...e, off: !ev.currentTarget.checked || undefined }; }} aria-label={`Count ${e.label} in the plan`} /> {e.label}</label>
        <span>{e.year}</span>
        <span class="num">{e.cents < 0 ? "+" : ""}{formatCents(Math.abs(e.cents), { whole: true })}</span>
        <span>
          {#if e.cents > 0}
            <select value={e.payFrom ?? ""} onchange={(ev) => setSource(i, ev.currentTarget.value)} aria-label={`Pay ${e.label} from`} title="Which account pays for it">
              {#each SOURCES as src}<option value={src.value}>{src.label}</option>{/each}
            </select>
          {/if}
        </span>
        <span><PlanTag {invoke} {plan} {states} {onbase} list="events" id={e.id} label={e.label} /></span>
        <button type="button" class="link" onclick={() => (events = events.filter((_, j) => j !== i))} aria-label={`Remove ${e.label}`}>Remove</button>
      </li>
    {/each}
  </ul>
  {#if events.length === 0}
    <p class="hint">Nothing planned yet. Type a roof, a car, tuition, or an inheritance into the top row and press Enter.</p>
  {:else}
    <p class="hint">Untick one and run the plan to see the difference it makes. A cost normally comes from savings in the usual withdrawal order; pick an account to pay it from that one first (pre-tax money is taxed, Roth is not).</p>
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  ul { list-style: none; padding: 0; margin: 4px 0; }
  li { display: grid; grid-template-columns: 1fr 4em 7em 14em auto auto; gap: 12px; align-items: center; padding: 3px 0; }
  li select { width: 100%; }
  li.off { color: var(--muted); text-decoration: line-through; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); font-size: 12px; }
  .blank { padding-bottom: 6px; }
  .blank input { width: 100%; min-width: 0; box-sizing: border-box; border: none; border-bottom: 1px solid var(--accent, #d4a853); background: transparent; color: inherit; font: inherit; }
  .blank input:focus { outline: none; border-bottom-width: 2px; }
  .hint { color: var(--muted); font-size: 13px; }
  .err { color: var(--bad); }
</style>
