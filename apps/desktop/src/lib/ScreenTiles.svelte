<script lang="ts" module>
  export type TileTone = "neutral" | "accent" | "ok" | "warn" | "danger" | "info";
  /** One headline number across the top of a screen (Design 2.0 stat tile). */
  export interface ScreenTile {
    key: string;
    /** Phosphor icon name (turtlebox-ui icons/names.txt). */
    icon: string;
    tone?: TileTone;
    value: string;
    label: string;
    note?: string;
    noteTone?: TileTone;
    /** The one dark accent tile on the screen. Use at most once. */
    inverse?: boolean;
    /** Makes the tile a button, such as "Review" on Needs a category. */
    onclick?: () => void;
    /** Words for the button's accessible name, such as "Show them". */
    action?: string;
  }
</script>

<script lang="ts">
  import TbIcon from "../turtlebox/TbIcon.svelte";

  let { tiles, label = "Headline numbers", testid = "screen-tiles" }: { tiles: ScreenTile[]; label?: string; testid?: string } = $props();
</script>

{#if tiles.length}
  <section class="s-tiles" aria-label={label} data-testid={testid}>
    {#each tiles as t (t.key)}
      {#if t.onclick}
        <button type="button" class="s-tile" class:inverse={t.inverse} onclick={t.onclick} data-testid={`tile-${t.key}`} aria-label={`${t.label}: ${t.value}${t.note ? `, ${t.note}` : ""}${t.action ? `. ${t.action}` : ""}`}>
          {@render body(t)}
        </button>
      {:else}
        <div class="s-tile" class:inverse={t.inverse} data-testid={`tile-${t.key}`}>{@render body(t)}</div>
      {/if}
    {/each}
  </section>
{/if}

{#snippet body(t: ScreenTile)}
  <span class="tb-icon-tile" data-tone={t.inverse ? undefined : t.tone}><TbIcon name={t.icon} weight="duotone" size={18} /></span>
  <b class="val">{t.value}</b>
  <span class="lbl">{t.label}</span>
  {#if t.note}<span class="note" data-tone={t.noteTone}>{t.note}</span>{/if}
  {#if t.action}<span class="act" aria-hidden="true">{t.action}</span>{/if}
{/snippet}

<style>
  .s-tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 16px; margin-bottom: 18px; }
  .s-tile {
    all: unset; box-sizing: border-box; position: relative; display: grid; gap: 4px; align-content: start; padding: 18px; border-radius: 18px; min-width: 0;
    background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1);
    transition: box-shadow 0.18s ease, transform 0.18s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  button.s-tile { cursor: pointer; }
  button.s-tile:hover { box-shadow: var(--sheen), var(--elev-2); transform: translateY(-1px); }
  button.s-tile:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .val { font-size: 26px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; margin-top: 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
  .lbl { font-size: 13px; color: var(--body); font-weight: 500; }
  .note { font-size: 12px; color: var(--muted); }
  .note[data-tone="ok"] { color: var(--ok); }
  .note[data-tone="warn"] { color: var(--warn); }
  .note[data-tone="danger"] { color: var(--danger); }
  .act { position: absolute; top: 16px; right: 16px; font-size: 12px; font-weight: 600; color: var(--ink); padding: 4px 10px; border-radius: 999px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .s-tile.inverse {
    background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse));
    --ink: var(--on-inverse); --body: var(--on-inverse); --muted: color-mix(in srgb, var(--on-inverse) 65%, var(--inverse));
    box-shadow: var(--elev-2);
  }
  .s-tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; color: var(--accent); }
  @media (prefers-reduced-motion: reduce) { .s-tile { transition: none; } button.s-tile:hover { transform: none; } }
</style>
