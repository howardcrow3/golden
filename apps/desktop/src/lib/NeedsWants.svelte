<script lang="ts">
  import { MONEY, track } from "./dataChanges.svelte";
  import { needsWants, setCategoryNeed, type Invoke, type NeedsWants } from "./api";
  import { formatCents } from "./money";

  let { day, invoke, onuse }: { day: string; invoke?: Invoke; onuse?: (cents: number) => void } = $props();
  let data = $state<NeedsWants | null>(null);
  let open = $state(false);
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    const d = day;
    (async () => {
      try {
        const r = await needsWants(d, invoke);
        data = r && Array.isArray(r.rows) ? r : null;
      } catch {
        data = null;
      }
    })();
  });

  async function flip(category: string, need: boolean) {
    error = "";
    try {
      await setCategoryNeed(category, need, invoke);
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if data && data.months > 0 && data.rows.length > 0}
  <div class="nw" data-testid="needs-wants">
    <p>
      From your last {data.months} {data.months === 1 ? "month" : "months"} of spending: needs about
      <strong>{formatCents(data.needsCents, { whole: true })}</strong> a year, wants about
      <strong>{formatCents(data.wantsCents, { whole: true })}</strong>.
      {#if onuse}<button type="button" onclick={() => onuse?.(data!.needsCents)}>Never cut below my needs</button>{/if}
      <button type="button" class="link" onclick={() => (open = !open)} aria-expanded={open}>{open ? "Hide" : "Change"} which are needs</button>
    </p>
    {#if open}
      <ul>
        {#each data.rows as r}
          <li>
            <label><input type="checkbox" checked={r.need} onchange={(e) => flip(r.category, e.currentTarget.checked)} aria-label={`${r.category} is a need`} /> {r.category}</label>
            <span class="muted">{formatCents(r.annualCents, { whole: true })} a year{r.guessed ? " · guessed" : ""}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if error}<p role="alert" class="err">{error}</p>{/if}
  </div>
{/if}

<style>
  .nw { font-size: 13px; margin: 4px 0 8px; }
  ul { list-style: none; padding: 0; margin: 4px 0; columns: 2; }
  li { display: flex; gap: 8px; justify-content: space-between; break-inside: avoid; }
  .muted { color: var(--muted); }
  .err { color: var(--bad); }
</style>
