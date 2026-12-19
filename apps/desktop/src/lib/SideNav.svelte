<script lang="ts">
  // The main sidebar: top-level screens and folding sections. The section holding the open screen never folds shut.
  // While setup is under way (stage 1 to 3) screens open stage by stage: a locked one shows greyed with a lock and
  // says which stage opens it, and the ones the last stage opened say "New" until they're visited.
  import { slide } from "svelte/transition";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { NAV, isCurrent, loadClosed, saveClosed, sectionOf, toggleSection, type NavEntry, type NavItem, type Page } from "./navTree";
  import { SETUP_PAGE, isLocked, isNew, loadSeen, markSeen, opensAfter } from "./onboarding";

  let {
    page,
    tab = "",
    nav = NAV,
    stage = 4,
    setup = stage < 4,
    ongo,
  }: { page: Page; tab?: string; nav?: NavEntry[]; stage?: number; setup?: boolean; ongo: (item: NavItem) => void } = $props();
  let closed = $state<string[]>(loadClosed());
  let seen = $state<string[]>(loadSeen());
  let holding = $derived(sectionOf(page, nav));
  // "Set up Golden" stays while anything is left to answer, even after skipping, until the person
  // says they're done with it (it comes back from Settings > About, and is always in the palette).
  let shown = $derived(nav.filter((e) => !(e.kind === "page" && e.item.page === SETUP_PAGE && !setup)));
  const isOpen = (key: string) => key === holding || !closed.includes(key);
  function flip(key: string) {
    if (key === holding && !closed.includes(key)) return;
    closed = toggleSection(closed, key);
    saveClosed(closed);
  }
  function open(i: NavItem) {
    seen = markSeen(seen, i.label);
    ongo(i);
  }
  const STAGE_NAMES = ["", "Add your accounts", "Tidy what came in", "Your household"];
  const why = (i: NavItem) => `Opens after stage ${opensAfter(i.page)}, ${STAGE_NAMES[opensAfter(i.page)]}`;
  // Design 2.0: top-level screens and section heads carry an icon; children keep the thin rule instead.
  const ICONS: Record<string, string> = { "Set up Golden": "flag", Overview: "squares-four", Ask: "chat-centered-text", money: "wallet", reports: "chart-pie-slice", plan: "compass", files: "files" };
  const reduce = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
</script>

{#snippet link(i: NavItem, child: boolean)}
  {@const on = isCurrent(i, page, tab)}
  {@const locked = isLocked(i, stage)}
  {#if locked}
    <button type="button" class="nav locked" class:child disabled title={why(i)} aria-label={`${i.label}, locked`} data-locked="true">{#if !child && ICONS[i.label]}<TbIcon name={ICONS[i.label]} size={16} />{/if}{i.label}<svg class="lock" viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 7V5.2a2.5 2.5 0 0 1 5 0V7" fill="none" stroke="currentColor" stroke-width="1.3" /></svg></button>
  {:else}
    <button type="button" class="nav" class:child class:setup={i.page === SETUP_PAGE} aria-pressed={on} aria-current={on ? "page" : undefined} onclick={() => open(i)}>{#if !child && ICONS[i.label]}<TbIcon name={ICONS[i.label]} weight={on ? "duotone" : "regular"} size={16} />{/if}{i.label}{#if isNew(i, stage, seen) && !on}<span class="new">New</span>{/if}</button>
  {/if}
{/snippet}

{#each shown as e (e.kind === "page" ? e.item.label : e.key)}
  {#if e.kind === "page"}
    {@render link(e.item, false)}
  {:else}
    {@const allLocked = e.items.every((i) => isLocked(i, stage))}
    {#if allLocked}
      <div class="sec" data-section={e.key}>
        <button type="button" class="nav head locked" disabled aria-label={`${e.label}, locked`} title={`Opens after stage ${Math.min(...e.items.map((i) => opensAfter(i.page)))}`} data-locked="true">
          {#if ICONS[e.key]}<TbIcon name={ICONS[e.key]} size={16} />{/if}<span>{e.label}</span><svg class="lock" viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3" /><path d="M5.5 7V5.2a2.5 2.5 0 0 1 5 0V7" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
        </button>
      </div>
    {:else}
      {@const open = isOpen(e.key)}
      <div class="sec" data-section={e.key}>
        <button type="button" class="nav head" class:holds={holding === e.key} aria-expanded={open} aria-controls={`nav-${e.key}`} onclick={() => flip(e.key)}>
          <svg class="chev" class:open viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 3 7.5 6 4.5 9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
          {#if ICONS[e.key]}<TbIcon name={ICONS[e.key]} size={16} />{/if}<span>{e.label}</span>
        </button>
        {#if open}
          <div class="items" id={`nav-${e.key}`} role="group" aria-label={e.label} transition:slide={{ duration: reduce ? 0 : 160 }}>
            {#each e.items as i (i.label)}{@render link(i, true)}{/each}
          </div>
        {/if}
      </div>
    {/if}
  {/if}
{/each}

<style>
  .sec { display: flex; flex-direction: column; gap: 2px; margin-top: 6px; }
  .items { display: flex; flex-direction: column; gap: 2px; overflow: hidden; }
  .head { color: var(--muted); font-size: 12px; font-weight: 500; gap: 8px; height: 26px; }
  .head .chev { order: 3; margin-left: auto; }
  .head.holds { color: var(--body); }
  .chev { width: 12px; height: 12px; flex: none; transition: transform 160ms ease; }
  .chev.open { transform: rotate(90deg); }
  .nav.child { padding-left: 34px; position: relative; }
  /* A thin rule shows which items belong to the section. */
  .nav.child::before { content: ""; position: absolute; left: 15px; top: 4px; bottom: 4px; width: 1px; background: var(--line); }
  .nav.child[aria-pressed="true"]::before { background: var(--accent); width: 2px; left: 14px; }
  .nav[aria-pressed="true"] :global(.tb-icon) { color: var(--accent); }
  /* Locked screens: greyed, with a lock, and say which stage opens them. */
  .nav.locked { color: var(--muted); opacity: .6; cursor: default; }
  .lock { width: 13px; height: 13px; flex: none; margin-left: auto; }
  .new { margin-left: auto; font-size: 10.5px; font-weight: 600; padding: 1px 7px; border-radius: 999px; background: var(--accent); color: #1c1c1c; }
  .nav.setup { font-weight: 600; }
  @media (prefers-reduced-motion: reduce) { .chev { transition: none; } }
</style>
