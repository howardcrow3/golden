<script lang="ts">
  // A ring of slices with the total in the middle. Hovering a slice or its legend row lifts it; clicking picks it.
  import { formatCents, formatPercent } from "./money";
  import { arcs, type Slice } from "./reportsData";

  let { slices, label, picked = $bindable(""), }: { slices: Slice[]; label: string; picked?: string } = $props();
  let hover = $state("");
  const S = 220;
  let parts = $derived(arcs(slices, S / 2, S / 2, S / 2 - 6, S / 2 - 34));
  let total = $derived(slices.reduce((n, s) => n + s.cents, 0));
  let focus = $derived(slices.find((s) => s.category === (hover || picked)) ?? null);
  const pick = (c: string) => (picked = picked === c ? "" : c);
</script>

<div class="donut">
  <svg viewBox={`0 0 ${S} ${S}`} role="img" aria-label={`${label} by category`}>
    {#each parts as a, i (a.slice.category)}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <path
        d={a.path}
        fill={a.slice.color}
        class:dim={(hover || picked) && (hover || picked) !== a.slice.category}
        class:lift={(hover || picked) === a.slice.category}
        style={`animation-delay:${i * 40}ms`}
        onmouseenter={() => (hover = a.slice.category)}
        onmouseleave={() => (hover = "")}
        onclick={() => pick(a.slice.category)}
      />
    {/each}
    <text x={S / 2} y={S / 2 - 4} text-anchor="middle" class="big num">{formatCents(focus ? focus.cents : total, { whole: true })}</text>
    <text x={S / 2} y={S / 2 + 16} text-anchor="middle" class="small">{focus ? focus.category : "Total"}</text>
  </svg>
  <ul class="legend" aria-label={`${label} categories`}>
    {#each slices as s (s.category)}
      <li>
        <button type="button" aria-pressed={picked === s.category} class:hot={hover === s.category} onmouseenter={() => (hover = s.category)} onmouseleave={() => (hover = "")} onclick={() => pick(s.category)}>
          <i style={`background:${s.color}`}></i>
          <span class="name">{s.category}</span>
          <span class="num amt">{formatCents(s.cents, { whole: true })}</span>
          <span class="num pct">{formatPercent(s.share)}</span>
        </button>
      </li>
    {/each}
  </ul>
</div>

<style>
  .donut { display: grid; grid-template-columns: 220px 1fr; gap: 28px; align-items: center; }
  svg { width: 220px; height: 220px; overflow: visible; }
  path { transform-origin: 110px 110px; transition: opacity 140ms ease, transform 140ms ease; cursor: pointer; animation: grow 420ms cubic-bezier(.2,.8,.2,1) both; }
  path.dim { opacity: .35; }
  path.lift { transform: scale(1.04); }
  @keyframes grow { from { opacity: 0; transform: scale(.86) rotate(-12deg); } to { opacity: 1; transform: none; } }
  .big { font-size: 20px; font-weight: 600; fill: var(--ink); }
  .small { font-size: 12px; fill: var(--muted); }
  .legend { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 2px 16px; }
  .legend button { display: grid; grid-template-columns: 10px 1fr auto 48px; gap: 8px; align-items: center; width: 100%; height: 28px; padding: 0 8px; border: 0; background: transparent; border-radius: var(--r-sm); text-align: left; font-size: 13px; color: var(--body); }
  .legend button:hover, .legend button.hot { background: var(--hover); }
  .legend button[aria-pressed="true"] { background: var(--selected); color: var(--ink); }
  .legend i { width: 10px; height: 10px; border-radius: 3px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pct { color: var(--muted); text-align: right; }
  @media (max-width: 760px) { .donut { grid-template-columns: 1fr; } }
  @media (prefers-reduced-motion: reduce) { path { animation: none; transition: none; } }
</style>
