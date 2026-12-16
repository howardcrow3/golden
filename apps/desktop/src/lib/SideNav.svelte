<script lang="ts">
  // The main sidebar: top-level screens and folding sections. The section holding the open screen never folds shut.
  import { slide } from "svelte/transition";
  import { NAV, isCurrent, loadClosed, saveClosed, sectionOf, toggleSection, type NavEntry, type NavItem, type Page } from "./navTree";

  let { page, tab = "", nav = NAV, ongo }: { page: Page; tab?: string; nav?: NavEntry[]; ongo: (item: NavItem) => void } = $props();
  let closed = $state<string[]>(loadClosed());
  let holding = $derived(sectionOf(page, nav));
  const isOpen = (key: string) => key === holding || !closed.includes(key);
  function flip(key: string) {
    if (key === holding && !closed.includes(key)) return;
    closed = toggleSection(closed, key);
    saveClosed(closed);
  }
  const reduce = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
</script>

{#snippet link(i: NavItem, child: boolean)}
  {@const on = isCurrent(i, page, tab)}
  <button type="button" class="nav" class:child aria-pressed={on} aria-current={on ? "page" : undefined} onclick={() => ongo(i)}>{i.label}</button>
{/snippet}

{#each nav as e (e.kind === "page" ? e.item.label : e.key)}
  {#if e.kind === "page"}
    {@render link(e.item, false)}
  {:else}
    {@const open = isOpen(e.key)}
    <div class="sec" data-section={e.key}>
      <button type="button" class="nav head" class:holds={holding === e.key} aria-expanded={open} aria-controls={`nav-${e.key}`} onclick={() => flip(e.key)}>
        <svg class="chev" class:open viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 3 7.5 6 4.5 9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
        <span>{e.label}</span>
      </button>
      {#if open}
        <div class="items" id={`nav-${e.key}`} role="group" aria-label={e.label} transition:slide={{ duration: reduce ? 0 : 160 }}>
          {#each e.items as i (i.label)}{@render link(i, true)}{/each}
        </div>
      {/if}
    </div>
  {/if}
{/each}

<style>
  .sec { display: flex; flex-direction: column; gap: 2px; margin-top: 6px; }
  .items { display: flex; flex-direction: column; gap: 2px; overflow: hidden; }
  .head { color: var(--muted); font-size: 12px; font-weight: 500; gap: 4px; height: 24px; }
  .head.holds { color: var(--body); }
  .chev { width: 12px; height: 12px; flex: none; transition: transform 160ms ease; }
  .chev.open { transform: rotate(90deg); }
  .nav.child { padding-left: 24px; position: relative; }
  /* A thin rule shows which items belong to the section. */
  .nav.child::before { content: ""; position: absolute; left: 13px; top: 4px; bottom: 4px; width: 1px; background: var(--line); }
  .nav.child[aria-pressed="true"]::before { background: var(--accent); width: 2px; left: 12px; }
  @media (prefers-reduced-motion: reduce) { .chev { transition: none; } }
</style>
