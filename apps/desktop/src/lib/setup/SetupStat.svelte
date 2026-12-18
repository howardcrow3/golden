<script lang="ts">
  // The gold banner at the top of a setup step: one big number, what it is, and a badge.
  let { value, label, sub = "", badge = "" }: { value: string; label: string; sub?: string; badge?: string } = $props();
</script>

<div class="stat" data-testid="setup-stat">
  <div>
    <p class="v">{value}</p>
    <p class="l">{label}</p>
    {#if sub}<p class="s">{sub}</p>{/if}
  </div>
  {#if badge}<span class="badge">{badge}</span>{/if}
</div>

<style>
  .stat { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 18px 22px; border-radius: 18px; background: linear-gradient(135deg, var(--accent-soft), #f6e7bf); margin-bottom: 14px; }
  .v { margin: 0; font-size: 40px; line-height: 1.05; font-weight: 700; letter-spacing: -.02em; font-variant-numeric: tabular-nums; color: var(--ink); }
  .l { margin: 4px 0 0; font-size: 14px; font-weight: 600; color: var(--ink); }
  .s { margin: 2px 0 0; font-size: 13px; color: var(--body); }
  .badge { flex: none; font-size: 13px; font-weight: 600; padding: 6px 12px; border-radius: 999px; background: var(--ink); color: var(--accent-soft); }
</style>
