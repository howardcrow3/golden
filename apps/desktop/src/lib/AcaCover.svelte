<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { acaEstimate, type AcaEstimate, type Invoke } from "./api";
  import { acaAges, type AcaPerson } from "./acaAges";
  import { formatCents, parseDollars } from "./money";

  let { people, householdSize, income, invoke, onuse }: { people: AcaPerson[]; householdSize: number; income: string; invoke?: Invoke; onuse?: (perPersonDollars: string) => void } = $props();
  let who = $derived(acaAges(people));
  let typed = $state<string | null>(null);
  let incomeText = $derived(typed ?? income);
  let est = $state<AcaEstimate | null>(null);
  let error = $state("");

  $effect(() => {
    track("household", "plans");
    const w = who;
    const cents = parseDollars(incomeText ?? "");
    const size = householdSize;
    if (!w || cents === null) {
      est = null;
      return;
    }
    (async () => {
      try {
        const e = await acaEstimate(w.ages, Math.max(size, w.ages.length), cents, invoke);
        est = e && typeof e.netCents === "number" ? e : null;
        error = "";
      } catch (e) {
        est = null;
        error = String(e);
      }
    })();
  });
</script>

{#if who}
  <div class="aca" data-testid="aca-cover">
    <h4>Cover before Medicare ({who.year}, {who.ages.length === 1 ? `age ${who.ages[0]}` : `ages ${who.ages.join(" and ")}`})</h4>
    <label>Income that year (for the premium credit) <input value={incomeText} oninput={(e) => (typed = e.currentTarget.value)} aria-label="Income before Medicare" inputmode="numeric" /></label>
    {#if est}
      <p>
        A benchmark silver plan costs about <strong>{formatCents(est.benchmarkCents, { whole: true })}</strong> a year.
        {#if est.creditCents > 0}
          At {Math.round(est.fplPercent)}% of the poverty line the premium credit pays {formatCents(est.creditCents, { whole: true })}, so you pay about <strong>{formatCents(est.netCents, { whole: true })}</strong>.
        {:else if est.fplPercent > 400}
          Income is above {formatCents(est.cliffCents, { whole: true })} (400% of the poverty line), so there is no credit in 2026.
        {:else}
          Your expected share already covers it, so there is no credit.
        {/if}
      </p>
      {#if est.medicaidLikely}<p class="muted">At this income Medicaid is likely in states that expanded it.</p>{/if}
      {#if est.creditCents > 0 && est.fplPercent > 350}<p class="muted">You are close to the 400% cliff: a little more income loses the whole credit.</p>{/if}
      {#if onuse}<button type="button" onclick={() => onuse?.(String(Math.round(est!.netPerPersonCents / 100)))}>Use {formatCents(est.netPerPersonCents, { whole: true })} a person before 65</button>{/if}
      <p class="muted small">2026 rules and the US average benchmark premium. Prices vary by county; check HealthCare.gov or your state's marketplace for a quote. Out-of-pocket bills come on top.</p>
    {/if}
    {#if error}<p role="alert" class="err">{error}</p>{/if}
  </div>
{/if}

<style>
  .aca { margin: 8px 0; font-size: 13px; }
  h4 { margin: 4px 0; font-size: 14px; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .err { color: var(--bad); }
</style>
