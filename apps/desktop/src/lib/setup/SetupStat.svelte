<script lang="ts">
  // The gold banner at the top of a setup step, as in the onboarding mocks: what Golden found, one
  // big number with its unit beside it, a sentence, and a round badge with a count.
  let {
    value,
    unit = "",
    sub = "",
    badge = "",
    badgeLabel = "",
    kicker = "Found in your statements",
  }: { value: string; unit?: string; sub?: string; badge?: string; badgeLabel?: string; kicker?: string } = $props();
</script>

<div class="stat" data-testid="setup-stat">
  <div class="words">
    <p class="k">{kicker}</p>
    <p class="vrow"><span class="v">{value}</span>{#if unit}<span class="u">{unit}</span>{/if}</p>
    {#if sub}<p class="s">{sub}</p>{/if}
  </div>
  {#if badge}<span class="badge" aria-label={`${badge} ${badgeLabel}`.trim()}><span class="bn">{badge}</span>{#if badgeLabel}<span class="bl">{badgeLabel}</span>{/if}</span>{/if}
</div>

<style>
  .stat { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 18px 22px; border-radius: 16px; background: linear-gradient(110deg, var(--accent-soft) 0%, color-mix(in srgb, var(--accent-soft) 60%, var(--raised)) 100%); animation: shine 2.4s ease-out 1; }
  .words { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .k { margin: 0; font-size: 12px; font-weight: 600; letter-spacing: .12em; text-transform: uppercase; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  .vrow { margin: 0; display: flex; align-items: baseline; flex-wrap: wrap; gap: 8px; animation: pop .7s cubic-bezier(.2, .8, .2, 1) both; transform-origin: left center; }
  .v { font-size: 52px; line-height: 1; font-weight: 700; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; color: var(--ink); }
  .u { font-size: 18px; font-weight: 600; color: var(--body); }
  .s { margin: 0; font-size: 13.5px; color: var(--body); }
  .badge { flex: none; width: 72px; height: 72px; border-radius: 50%; background: #1c1c1c; color: #d4a853; display: flex; flex-direction: column; align-items: center; justify-content: center; line-height: 1; }
  .bn { font-weight: 700; font-size: 24px; }
  .bl { font-size: 10px; font-weight: 600; margin-top: 3px; color: #f1e3bd; }
  @keyframes pop { 0% { opacity: 0; transform: scale(.85); } 60% { opacity: 1; transform: scale(1.04); } 100% { transform: scale(1); } }
  @keyframes shine { from { filter: brightness(1.04); } to { filter: none; } }
  @media (prefers-reduced-motion: reduce) { .stat, .vrow { animation: none; } }
</style>
