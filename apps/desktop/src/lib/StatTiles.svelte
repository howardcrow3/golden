<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import { getNetWorthSeries, planSummary, spendingPace, type Invoke, type NetWorthSeries, type PlanSummary, type SpendingPace } from "./api";
  import { localIso } from "./localDate";
  import { statTiles } from "./statTiles";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  /** The headline numbers across the top of Overview (Design 2.0 stat tiles). */
  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let nw = $state<NetWorthSeries | null>(null);
  let pace = $state<SpendingPace | null>(null);
  let plan = $state<PlanSummary | null>(null);
  let ready = $state(false);

  $effect(() => {
    track(...PLAN, "categories");
    Promise.all([
      getNetWorthSeries("month", 12, null, "all", invoke).then((s) => (s && Array.isArray(s.periods) ? s : null)).catch(() => null),
      spendingPace(localIso(), invoke).catch(() => null),
      planSummary(invoke).catch(() => null),
    ]).then(([a, b, c]) => {
      nw = a;
      pace = b;
      plan = c;
      ready = true;
    });
  });
  let tiles = $derived(ready ? statTiles(nw, pace, plan) : []);
</script>

{#if tiles.length}
  <section class="tiles" aria-label="Headline numbers" data-testid="stat-tiles">
    {#each tiles as t (t.key)}
      <button type="button" class="tile" class:inverse={t.inverse} onclick={() => onnavigate?.(t.page)} data-testid={`tile-${t.key}`} aria-label={`${t.label}: ${t.value}, ${t.note}. Open ${t.page}`}>
        <span class="tb-icon-tile" data-tone={t.tone}><TbIcon name={t.icon} weight="duotone" /></span>
        <b class="val num">{t.value}</b>
        <span class="lbl">{t.label}</span>
        <span class="note" data-tone={t.noteTone}>{t.note}</span>
      </button>
    {/each}
  </section>
{/if}

<style>
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 16px; margin-bottom: 18px; }
  .tile {
    all: unset; box-sizing: border-box; cursor: pointer; display: grid; gap: 4px; align-content: start; padding: 18px; border-radius: 18px;
    background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1);
    transition: box-shadow 0.18s ease, transform 0.18s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .tile:hover { box-shadow: var(--sheen), var(--elev-2); transform: translateY(-1px); }
  .tile:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .val { font-size: 26px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; white-space: nowrap; }
  .num { font-variant-numeric: tabular-nums; }
  .lbl { font-size: 13px; color: var(--body); font-weight: 500; }
  .note { font-size: 12px; color: var(--muted); }
  .note[data-tone="ok"] { color: var(--ok); }
  .note[data-tone="warn"] { color: var(--warn); }
  .note[data-tone="danger"] { color: var(--danger); }
  .tile.inverse {
    background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse));
    --ink: var(--on-inverse); --body: var(--on-inverse); --muted: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse));
    box-shadow: var(--elev-2);
  }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  @media (prefers-reduced-motion: reduce) { .tile { transition: none; } .tile:hover { transform: none; } }
</style>
