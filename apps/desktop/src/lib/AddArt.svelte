<script lang="ts">
  // Small line drawings for the Add pickers, drawn for Golden: ink strokes over a soft gold
  // blob, so they follow light and dark themes through the turtlebox tokens.
  let { name }: { name: string } = $props();
</script>

<svg class="art" viewBox="0 0 72 56" aria-hidden="true" data-art={name}>
  <ellipse class="blob" cx="40" cy="30" rx="26" ry="20" />
  <g class="ink">
    {#if name === "bank"}
      <path d="M12 22 L30 12 L48 22 Z" />
      <path d="M14 22 H46 M15 44 H45 M12 48 H48" />
      <path d="M18 25 V41 M25 25 V41 M35 25 V41 M42 25 V41" />
      <path d="M54 22 q6 6 0 12 M59 18 q10 10 0 20" />
    {:else if name === "statement"}
      <path d="M18 8 H40 L48 16 V44 H18 Z" />
      <path d="M40 8 V16 H48" />
      <path d="M23 21 H40 M23 26 H43 M23 31 H36" />
      <path d="M55 24 V42 M50 37 L55 42 L60 37" />
      <path d="M46 48 H64" />
    {:else if name === "ticker"}
      <rect x="10" y="10" width="46" height="36" rx="5" />
      <path d="M15 38 L25 29 L32 33 L43 20 L50 24" />
      <path d="M44 16 H51 V23" />
      <circle class="dot" cx="25" cy="29" r="2" />
      <circle class="dot" cx="32" cy="33" r="2" />
      <path d="M60 30 V46 M64 36 V46" />
    {:else if name === "balance"}
      <path d="M20 16 H44 V20 H20 Z" />
      <path d="M22 20 C14 26 14 44 24 46 H40 C50 44 50 26 42 20" />
      <ellipse cx="32" cy="38" rx="7" ry="3" />
      <ellipse cx="32" cy="33" rx="7" ry="3" />
      <path d="M25 33 V38 M39 33 V38" />
      <circle cx="56" cy="14" r="5" />
      <path d="M56 11.5 V16.5" />
    {:else if name === "home"}
      <path d="M8 46 Q36 36 64 46" />
      <path d="M18 40 V26 L32 15 L46 26 V39" />
      <path d="M14 29 L32 13 L50 29" />
      <path d="M28 40 V31 H36 V39" />
      <path d="M40 18 V12 H44 V21" />
      <circle cx="58" cy="13" r="4" />
      <path d="M58 5 V7 M58 19 V21 M50 13 H52 M64 13 H66" />
    {:else if name === "vehicle"}
      <path d="M8 36 V30 L16 28 L24 19 H44 L54 28 L62 30 V36 H56" />
      <path d="M44 36 H24 M14 36 H8" />
      <circle cx="19" cy="37" r="5" />
      <circle cx="50" cy="37" r="5" />
      <path d="M27 22 H34 V28 H21 Z M37 22 H43 L49 28 H37 Z" />
      <path d="M4 46 H68" />
    {:else if name === "valuables"}
      <path d="M14 40 L20 32 H40 L46 40 Z" />
      <path d="M17 40 V44 H43 V40" />
      <path d="M40 10 H54 L60 18 L47 32 L34 18 Z" />
      <path d="M34 18 H60 M44 10 L41 18 L47 32 L53 18 L50 10" />
      <path d="M62 30 L64 34 M66 26 L70 26" />
    {:else if name === "estimate"}
      <path d="M12 26 L30 8 H50 V28 L32 46 Z" />
      <circle cx="43" cy="15" r="3" />
      <path d="M24 30 L32 22 M28 34 L36 26" />
      <path d="M58 32 l2 5 l5 2 l-5 2 l-2 5 l-2 -5 l-5 -2 l5 -2 Z" />
      <path d="M62 10 l1 3 l3 1 l-3 1 l-1 3 l-1 -3 l-3 -1 l3 -1 Z" />
    {:else if name === "other"}
      <path d="M14 22 L36 14 L58 22 L36 30 Z" />
      <path d="M14 22 V40 L36 48 L58 40 V22 M36 30 V48" />
      <path d="M25 18 L47 26 V32" />
    {:else if name === "mortgage"}
      <path d="M10 44 V26 L26 13 L42 26 V44 Z" />
      <path d="M6 29 L26 11 L46 29" />
      <path d="M22 44 V34 H30 V44" />
      <circle cx="54" cy="30" r="6" />
      <path d="M54 36 V50 M54 42 H59 M54 47 H58" />
    {:else if name === "card"}
      <rect x="10" y="14" width="50" height="32" rx="5" />
      <path d="M10 22 H60" />
      <rect x="16" y="29" width="10" height="7" rx="1.5" />
      <path d="M34 39 H54" />
    {:else if name === "student"}
      <path d="M6 22 L36 10 L66 22 L36 34 Z" />
      <path d="M18 27 V38 C26 46 46 46 54 38 V27" />
      <path d="M62 24 V38" />
      <circle class="dot" cx="62" cy="40" r="2.5" />
    {:else if name === "personal"}
      <path d="M10 22 H52 a4 4 0 0 1 4 4 V44 a4 4 0 0 1 -4 4 H14 a4 4 0 0 1 -4 -4 Z" />
      <path d="M10 22 L44 12 L48 22" />
      <path d="M44 32 H60 V40 H44 a4 4 0 0 1 0 -8 Z" />
      <circle class="dot" cx="47" cy="36" r="1.8" />
    {:else if name === "heloc"}
      <path d="M8 44 V27 L24 14 L40 27 V44 Z" />
      <path d="M4 30 L24 12 L44 30" />
      <path d="M20 44 V35 H28 V44" />
      <circle cx="54" cy="24" r="9" />
      <path d="M54 19 V29 M49 24 H59" />
    {:else if name === "medical"}
      <rect x="16" y="12" width="34" height="38" rx="4" />
      <path d="M26 9 H40 V15 H26 Z" />
      <path d="M30 25 H36 V30 H41 V36 H36 V41 H30 V36 H25 V30 H30 Z" />
    {:else if name === "family"}
      <circle cx="22" cy="20" r="6" />
      <circle cx="46" cy="20" r="6" />
      <path d="M10 46 C10 34 34 34 34 46 M34 46 C34 34 58 34 58 46" />
      <path d="M34 15 c-2 -4 -8 -2 -6 3 l6 6 l6 -6 c2 -5 -4 -7 -6 -3 Z" />
    {/if}
  </g>
</svg>

<style>
  .art { width: 72px; height: 56px; display: block; }
  .blob { fill: var(--accent-soft); opacity: 0.75; }
  .ink { fill: none; stroke: var(--ink); stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .dot { fill: var(--accent); stroke: none; }
</style>
