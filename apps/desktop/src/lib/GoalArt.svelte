<script lang="ts">
  // A goal's picture: a person's own image, or one of Golden's drawings on a softly lit tile.
  import { isPhoto, picture, suggestPicture } from "./goalArt";

  let { image = "", name = "", payDown = false, group = "", size = 56 }: { image?: string; name?: string; payDown?: boolean; group?: string; size?: number } = $props();
  let id = $derived(image && !isPhoto(image) ? image : suggestPicture(name, payDown, group));
  let p = $derived(picture(id) ?? picture("jar")!);
</script>

{#if isPhoto(image)}
  <span class="tile photo" style={`--size:${size}px;background-image:url("${image}")`} aria-hidden="true" data-art="photo"></span>
{:else}
  <span class="tile" style={`--size:${size}px;--a:${p.light[0]};--b:${p.light[1]};--da:${p.dark[0]};--db:${p.dark[1]}`} aria-hidden="true" data-art={p.id}>
    <svg viewBox="0 0 64 64">
      <g class="ink">
        {#if p.id === "umbrella"}
          <path d="M12 32 C12 20 22 13 32 13 C42 13 52 20 52 32 C49 29 45 29 42 32 C39 29 35 29 32 32 C29 29 25 29 22 32 C19 29 15 29 12 32 Z" class="fill" />
          <path d="M32 32 V48 C32 52 26 52 26 48" />
          <path d="M18 44 l-2 4 M46 40 l-2 4 M50 48 l-2 4" class="soft" />
        {:else if p.id === "trip"}
          <path d="M10 40 L28 34 L44 20 C47 17 52 18 50 22 L38 38 L34 54 L30 52 L31 40 L20 44 L18 49 L15 48 Z" class="fill" />
          <circle cx="48" cy="44" r="5" class="sun" />
          <path d="M8 54 Q20 50 32 54 T56 54" class="soft" />
        {:else if p.id === "home"}
          <path d="M14 30 L32 15 L50 30 V50 H14 Z" class="fill" />
          <path d="M10 33 L32 13 L54 33" />
          <path d="M27 50 V38 H37 V50" />
          <path d="M42 22 V14 H47 V26" />
        {:else if p.id === "car"}
          <path d="M8 40 V34 L16 31 L23 22 H41 L50 31 L57 33 V40 Z" class="fill" />
          <path d="M24 25 H31 V31 H19 Z M34 25 H40 L45 31 H34 Z" />
          <circle cx="19" cy="41" r="5" class="wheel" />
          <circle cx="46" cy="41" r="5" class="wheel" />
          <path d="M6 50 H58" class="soft" />
        {:else if p.id === "rings"}
          <circle cx="25" cy="38" r="11" />
          <circle cx="39" cy="38" r="11" />
          <path d="M34 20 L39 14 L44 20 L39 26 Z" class="sun" />
          <path d="M50 16 l2 -4 M54 22 l4 -1" class="soft" />
        {:else if p.id === "baby"}
          <path d="M12 34 H46 C46 44 40 50 29 50 C18 50 12 44 12 34 Z" class="fill" />
          <path d="M46 34 C46 22 38 15 29 15 V34" />
          <path d="M20 54 L22 50 M38 54 L36 50" />
          <path d="M50 22 l4 -2 M52 30 h5" class="soft" />
        {:else if p.id === "cap"}
          <path d="M6 26 L32 15 L58 26 L32 37 Z" class="fill" />
          <path d="M18 31 V42 C18 47 46 47 46 42 V31" />
          <path d="M54 28 V40" />
          <circle cx="54" cy="42" r="2" class="sun" />
        {:else if p.id === "chair"}
          <path d="M18 22 L28 44 H48" />
          <path d="M22 30 L40 30 L46 44" class="fill" />
          <path d="M28 44 L24 52 M48 44 L52 52" />
          <circle cx="48" cy="16" r="6" class="sun" />
          <path d="M6 54 Q22 49 34 54 T60 53" class="soft" />
        {:else if p.id === "gift"}
          <rect x="14" y="26" width="36" height="26" rx="3" class="fill" />
          <path d="M12 20 H52 V27 H12 Z" />
          <path d="M32 20 V52" />
          <path d="M32 20 C26 10 16 14 22 20 M32 20 C38 10 48 14 42 20" />
        {:else if p.id === "paw"}
          <path d="M22 44 C22 35 42 35 42 44 C42 51 22 51 22 44 Z" class="fill" />
          <ellipse cx="20" cy="30" rx="4" ry="5" />
          <ellipse cx="28" cy="23" rx="4" ry="5" />
          <ellipse cx="36" cy="23" rx="4" ry="5" />
          <ellipse cx="44" cy="30" rx="4" ry="5" />
        {:else if p.id === "tools"}
          <path d="M14 48 L36 26" />
          <path d="M32 18 L44 14 L50 20 L46 32 L36 26 Z" class="fill" />
          <path d="M44 48 L28 32 M22 22 C18 18 20 12 26 12 L24 18 L28 20 L32 18 C32 24 26 26 22 22" />
        {:else if p.id === "laptop"}
          <rect x="16" y="16" width="32" height="22" rx="2" class="fill" />
          <path d="M10 44 H54 L50 38 H14 Z" />
          <path d="M22 24 H34 M22 29 H40" class="soft" />
        {:else if p.id === "jar"}
          <path d="M20 22 H44 V18 H20 Z" />
          <path d="M22 22 C14 28 14 50 24 52 H40 C50 50 50 28 42 22" class="fill" />
          <circle cx="32" cy="38" r="6" class="sun" />
          <path d="M32 35 V41" />
          <path d="M50 12 l2 -4 M54 18 l4 -1" class="soft" />
        {:else if p.id === "card"}
          <rect x="10" y="18" width="42" height="28" rx="4" class="fill" />
          <path d="M10 26 H52" />
          <rect x="16" y="33" width="9" height="6" rx="1" class="sun" />
          <path d="M34 38 H46" class="soft" />
        {:else if p.id === "loan"}
          <path d="M18 10 H38 L46 18 V54 H18 Z" class="fill" />
          <path d="M38 10 V18 H46" />
          <path d="M24 26 H40 M24 32 H40 M24 38 H33" class="soft" />
          <path d="M28 46 C30 43 34 49 38 45" />
        {:else if p.id === "key"}
          <circle cx="22" cy="32" r="9" class="fill" />
          <circle cx="22" cy="32" r="3" />
          <path d="M31 32 H54 M46 32 V39 M52 32 V37" />
          <path d="M40 16 L46 11 L52 16" class="soft" />
        {:else if p.id === "chain"}
          <rect x="8" y="26" width="20" height="12" rx="6" class="fill" />
          <rect x="36" y="26" width="20" height="12" rx="6" class="fill" />
          <path d="M30 22 l-2 -5 M34 22 l2 -5 M30 42 l-2 5 M34 42 l2 5" />
          <circle cx="50" cy="14" r="4" class="sun" />
        {/if}
      </g>
    </svg>
  </span>
{/if}

<style>
  .tile {
    --size: 56px;
    width: var(--size);
    height: var(--size);
    flex: none;
    display: block;
    border-radius: calc(var(--size) * 0.24);
    background: radial-gradient(120% 90% at 30% 15%, rgba(255, 255, 255, 0.55), transparent 55%), linear-gradient(160deg, var(--a), var(--b));
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.6), inset 0 -2px 6px rgba(28, 24, 18, 0.08), 0 1px 2px rgba(28, 24, 18, 0.12), 0 4px 10px -4px rgba(28, 24, 18, 0.18);
    overflow: hidden;
  }
  :global([data-theme="dark"]) .tile:not(.photo), :global(.tb-dark) .tile:not(.photo) {
    background: radial-gradient(120% 90% at 30% 15%, rgba(255, 255, 255, 0.08), transparent 55%), linear-gradient(160deg, var(--da), var(--db));
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08), 0 1px 2px rgba(0, 0, 0, 0.4), 0 4px 10px -4px rgba(0, 0, 0, 0.5);
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme="light"])) .tile:not(.photo) {
      background: radial-gradient(120% 90% at 30% 15%, rgba(255, 255, 255, 0.08), transparent 55%), linear-gradient(160deg, var(--da), var(--db));
      box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08), 0 1px 2px rgba(0, 0, 0, 0.4), 0 4px 10px -4px rgba(0, 0, 0, 0.5);
    }
  }
  .photo { background-size: cover; background-position: center; }
  svg { width: 100%; height: 100%; display: block; }
  .ink { fill: none; stroke: var(--ink); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .fill { fill: rgba(255, 253, 248, 0.55); }
  .sun { fill: var(--accent); stroke: var(--ink); }
  .wheel { fill: var(--surface); }
  .soft { opacity: 0.45; }
</style>
