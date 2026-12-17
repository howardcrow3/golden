<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import { newPlan, planCards, setActivePlan, type Invoke, type PlanCard } from "./api";

  /**
   * The Base plan and its alternate plans, each with its chance of working. Picking one makes
   * every projection follow it; edits saved on Retirement then change that plan only.
   */
  let {
    invoke,
    version = 0,
    onswitch,
    oncompare,
  }: { invoke?: Invoke; version?: number; onswitch?: (card: PlanCard) => void; oncompare?: () => void } = $props();

  let cards = $state<PlanCard[]>([]);
  let error = $state("");
  let naming = $state(false);
  let name = $state("");
  let busy = $state(false);

  async function load() {
    try {
      const got = await planCards(300, invoke);
      cards = Array.isArray(got) ? got : [];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track(...PLAN);
    version;
    void load();
  });

  async function view(card: PlanCard) {
    if (card.viewing) return;
    error = "";
    try {
      await setActivePlan(card.id, invoke);
      cards = cards.map((c) => ({ ...c, viewing: c.id === card.id }));
      onswitch?.(card);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function create() {
    busy = true;
    error = "";
    try {
      const p = await newPlan(name, invoke);
      naming = false;
      name = "";
      await load();
      const card = cards.find((c) => c.id === p.id);
      if (card) onswitch?.(card);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const pct = (r: number | null) => (r === null ? "–" : String(Math.round(r * 100)));
  function when(d: string): string {
    if (!d) return "";
    const [y, m, day] = d.split("-").map(Number);
    return y && m && day ? `Updated ${m}/${day}/${String(y).slice(2)}` : "";
  }
  let base = $derived(cards.find((c) => c.id === null) ?? null);
  let alternates = $derived(cards.filter((c) => c.id !== null));
</script>

<nav class="plans" aria-label="Plans">
  <div class="head"><span>★ Base plan</span><span>Success rate</span></div>
  {#if base}
    {@render row(base)}
  {/if}
  <div class="head"><span>Alternate plans</span></div>
  {#if alternates.length === 0}
    <p class="hint">None yet. Start one to try a different retirement date, selling the house or a move, and compare it with your Base plan.</p>
  {/if}
  {#each alternates as c (c.id)}
    {@render row(c)}
  {/each}
  <div class="actions">
    {#if naming}
      <form onsubmit={(e) => { e.preventDefault(); create(); }}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={name} placeholder="Retire at 60" aria-label="New plan name" maxlength="60" autofocus />
        <button type="submit" disabled={busy || !name.trim()}>Start</button>
        <button type="button" onclick={() => { naming = false; name = ""; }}>Cancel</button>
      </form>
    {:else}
      <button type="button" onclick={() => (naming = true)}>New plan</button>
      <button type="button" onclick={() => oncompare?.()} disabled={alternates.length === 0}>Compare plans</button>
    {/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</nav>

{#snippet row(c: PlanCard)}
  <button
    type="button"
    class="plan"
    class:viewing={c.viewing}
    aria-pressed={c.viewing}
    aria-label={`${c.name}${c.successRate === null ? "" : `, ${pct(c.successRate)}% success`}`}
    onclick={() => view(c)}
  >
    <span class="name">
      <strong>{c.name}</strong>
      {#if c.problem}<small title={c.problem}>Can't run: {c.problem}</small>{:else if when(c.updated)}<small>{when(c.updated)}</small>{/if}
    </span>
    <span class="badge" aria-hidden="true">{pct(c.successRate)}</span>
  </button>
{/snippet}

<style>
  .plans { display: grid; gap: 4px; border: 0; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); box-shadow: var(--sheen), var(--elev-1); padding: 10px 8px; min-width: 240px; }
  .head { display: flex; justify-content: space-between; padding: 6px 10px; font-size: 12px; font-weight: 600; color: var(--muted); }
  .plan { display: flex; align-items: center; justify-content: space-between; gap: 12px; width: 100%; height: auto; min-height: 60px; justify-self: stretch; padding: 10px 12px; border: 0; border-radius: 12px; background: transparent; box-shadow: none; text-align: left; color: inherit; cursor: pointer; white-space: normal; }
  .plan:hover:not(:disabled) { background: var(--hover); box-shadow: none; }
  .plan.viewing, .plan.viewing:hover:not(:disabled) { background: var(--sunken); box-shadow: var(--well); }
  .plan.viewing .badge { color: var(--accent); }
  .name { display: grid; gap: 2px; }
  small { font-size: 12px; opacity: 0.8; }
  .badge { display: inline-grid; place-items: center; width: 40px; height: 40px; flex: none; border-radius: 50%; border: 2px solid currentColor; font-weight: 600; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; padding: 8px 10px 4px; }
  .actions form { display: flex; gap: 6px; flex-wrap: wrap; }
  .hint { margin: 0; padding: 0 10px; color: var(--muted); font-size: 13px; }
  .error { padding: 0 10px; }
</style>
