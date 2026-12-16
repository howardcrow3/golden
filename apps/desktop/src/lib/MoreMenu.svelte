<script lang="ts">
  import type { Snippet } from "svelte";

  /** A "More" button that opens a small menu of less-used actions. Any click inside the menu closes it. */
  let { label = "More", children }: { label?: string; children: Snippet } = $props();
  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();

  function onWindowClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function onKey(e: KeyboardEvent) {
    if (open && e.key === "Escape") open = false;
  }
  function onMenuClick(e: MouseEvent) {
    // A checkbox row stays open so its tick can be seen; every other choice closes the menu.
    if ((e.target as HTMLElement).closest("[role='menuitem']")) open = false;
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={onKey} />

<div class="more" bind:this={root}>
  <button type="button" aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)}>{label}<span class="caret" aria-hidden="true">▾</span></button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="menu" role="menu" aria-label={label} tabindex="-1" onclick={onMenuClick}>
      {@render children()}
    </div>
  {/if}
</div>

<style>
  .more { position: relative; }
  .caret { margin-left: 6px; font-size: 10px; color: var(--muted); }
  .menu {
    position: absolute; right: 0; top: calc(100% + 4px); z-index: 20; min-width: 230px;
    display: grid; gap: 1px; padding: 4px;
    background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.12);
  }
  .menu :global(.grp) { padding: 6px 8px 2px; font-size: 11px; color: var(--muted); }
  .menu :global(hr) { border: 0; border-top: 1px solid var(--line); margin: 4px 2px; width: auto; }
  .menu :global([role="menuitem"]), .menu :global([role="menuitemcheckbox"]) {
    display: flex; align-items: center; gap: 8px; width: 100%; height: 28px; padding: 0 8px;
    border: 0; border-radius: var(--r-sm); background: transparent; color: var(--ink);
    font: 450 12.5px var(--sans); text-align: left; white-space: nowrap; cursor: pointer;
  }
  .menu :global([role="menuitem"]:hover:not(:disabled)), .menu :global([role="menuitemcheckbox"]:hover) { background: var(--hover); }
  .menu :global([role="menuitemcheckbox"] input) { margin: 0; }
</style>
