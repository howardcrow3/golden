<script lang="ts">
  import type { Snippet } from "svelte";
  import type { WidgetChoice } from "./dashboard";

  /** The frame every Overview widget sits in: a title, an optional headline figure, an
   *  optional picker (such as a range), and a link to the widget's full screen. */
  let {
    title,
    headline = "",
    sub = "",
    tone = "",
    page,
    onnavigate,
    choices,
    choice = "",
    onchoice,
    testid,
    children,
  }: {
    title: string;
    headline?: string;
    sub?: string;
    /** "up" or "down" colours `sub` as good or bad news. */
    tone?: "" | "up" | "down";
    page?: string;
    onnavigate?: (page: string) => void;
    choices?: WidgetChoice[];
    choice?: string;
    onchoice?: (value: string) => void;
    testid?: string;
    children?: Snippet;
  } = $props();
</script>

<section class="widget" data-testid={testid} aria-label={title}>
  <header>
    <div class="titles">
      <h2>
        {#if page && onnavigate}
          <button type="button" class="open" onclick={() => onnavigate?.(page!)} aria-label={`Open ${page}`}>{title}<span aria-hidden="true">›</span></button>
        {:else}{title}{/if}
        {#if headline}<span class="headline">{headline}</span>{/if}
      </h2>
      {#if sub}<p class="sub" class:up={tone === "up"} class:down={tone === "down"}>{sub}</p>{/if}
    </div>
    {#if choices && onchoice}
      <select aria-label={`${title} range`} value={choice} onchange={(e) => onchoice?.((e.currentTarget as HTMLSelectElement).value)}>
        {#each choices as c (c.value)}<option value={c.value}>{c.label}</option>{/each}
      </select>
    {/if}
  </header>
  {@render children?.()}
</section>

<style>
  .widget { background: linear-gradient(180deg, var(--raised-2), var(--raised) 80px); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); padding: 18px 20px; min-width: 0; }
  header { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; margin-bottom: 10px; }
  .titles { min-width: 0; }
  h2 { margin: 0; font-size: 15px; font-weight: 600; color: var(--ink); letter-spacing: -0.01em; text-transform: none; display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
  .open { all: unset; cursor: pointer; display: inline-flex; gap: 4px; align-items: baseline; border-radius: var(--r-sm); }
  .open span { color: var(--muted); transition: transform 0.12s ease-out; }
  .open:hover span { transform: translateX(2px); color: var(--ink); }
  .open:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .headline { font-weight: 500; color: var(--body); font-variant-numeric: tabular-nums; }
  .sub { margin: 2px 0 0; font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .sub.up { color: var(--ok); }
  .sub.down { color: var(--danger); }
  select { height: 28px; font-size: 12px; flex: none; border: none; border-radius: 9px; padding: 0 8px; background: var(--sunken); box-shadow: var(--well); color: var(--ink); }
</style>
