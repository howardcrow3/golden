<!-- Turtlebox category picker (docs/CATEGORY-PICKER.md). A quiet field that opens a searchable,
     grouped list: Recent, then Income, Transfers and Spending (the kind that fits the amount's sign
     first), parents with their subcategories, and "Create …" for a name that isn't there yet.
     Keyboard: type to search, ↑ ↓ to move, Enter to choose, Esc to close. Svelte 5.
     Copy this file, tb-category-picker.js (and .d.ts) and TbIcon.svelte (with tb-icon.js, tb-icons.js)
     into one folder, with css/category-picker.css. -->
<script lang="ts">
  import TbIcon from './TbIcon.svelte';
  import {
    edgeActive, loadRecents, moveActive, pathText, pickerRows, pushRecent, saveRecents,
    type PickerItem, type PickerRow, type NewCategory,
  } from './tb-category-picker.js';

  let {
    value = '',
    items = [],
    sign = 0,
    placeholder = 'Choose…',
    label = 'Category',
    recentKey = '',
    allowCreate = true,
    allowClear = false,
    titles = {},
    variant = 'field',
    disabled = false,
    suggested = false,
    testid = 'category-picker',
    onpick,
    oncreate,
  }: {
    /** The chosen category's name, or "" for none. */
    value?: string;
    /** Every category: name, kind (income, transfer, expense), parent, hidden. In display order. */
    items?: PickerItem[];
    /** The amount's sign (+1 money in, -1 money out, 0 unknown): its kind is listed first. */
    sign?: number;
    placeholder?: string;
    /** Accessible name of the field and the list ("Category for Deposit Microsoft"). */
    label?: string;
    /** localStorage key for recent choices; one per app is usual. Empty: no recents. */
    recentKey?: string;
    allowCreate?: boolean;
    /** Offer "No category" when one is set. */
    allowClear?: boolean;
    /** Override section titles: income, transfer, expense, recent. */
    titles?: Partial<Record<'income' | 'transfer' | 'expense' | 'recent', string>>;
    /** 'field' looks like a text box; 'cell' is the quiet in-list editor. */
    variant?: 'field' | 'cell';
    disabled?: boolean;
    /** The value is the app's guess, not the person's choice yet: it shows as chosen with a
     *  quiet "Suggested" tag. Choosing it again (or anything else) calls onpick to confirm. */
    suggested?: boolean;
    testid?: string;
    /** Called with the chosen name ("" when cleared). */
    onpick: (name: string) => void;
    /** Make the category before it is picked. Throw to show an error and keep the list open. */
    oncreate?: (c: NewCategory) => void | Promise<void>;
  } = $props();

  const id = `tbcp-${Math.random().toString(36).slice(2, 9)}`;
  let open = $state(false);
  let query = $state('');
  let active = $state(-1);
  let error = $state('');
  let busy = $state(false);
  let recents = $state<string[]>([]);
  let btn = $state<HTMLButtonElement | null>(null);
  let pop = $state<HTMLElement | null>(null);
  let search = $state<HTMLInputElement | null>(null);
  let pos = $state({ left: 0, top: 0, width: 280, maxH: 360, up: false });

  let view = $derived(open ? pickerRows({ items, query, sign, recents, value, titles, allowCreate }) : { rows: [] as PickerRow[], active: -1 });
  // A new list (typing, opening) puts the highlight on its best row.
  $effect(() => {
    active = view.active;
  });
  $effect(() => {
    if (!open || active < 0 || !pop) return;
    (pop.querySelector(`#${id}-${active}`) as HTMLElement | null)?.scrollIntoView?.({ block: 'nearest' });
  });

  function place() {
    if (!btn) return;
    const r = btn.getBoundingClientRect();
    const vh = window.innerHeight || 800;
    const vw = window.innerWidth || 1200;
    const width = Math.max(r.width, 280);
    const below = vh - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 260 && above > below;
    const maxH = Math.max(160, Math.min(400, up ? above : below));
    pos = { left: Math.max(8, Math.min(r.left, vw - width - 8)), top: up ? r.top - 4 : r.bottom + 4, width, maxH, up };
  }

  function show(start = '') {
    if (disabled || open) return;
    recents = loadRecents(recentKey);
    query = start;
    error = '';
    place();
    open = true;
    queueMicrotask(() => search?.focus());
  }

  function close(refocus = true) {
    if (!open) return;
    open = false;
    query = '';
    error = '';
    if (refocus) btn?.focus();
  }

  function remember(name: string) {
    if (!recentKey || !name) return;
    recents = pushRecent(loadRecents(recentKey), name);
    saveRecents(recentKey, recents);
  }

  async function choose(r: PickerRow | undefined) {
    if (!r || r.type === 'head' || busy) return;
    if (r.type === 'create') {
      if (!oncreate) return;
      busy = true;
      try {
        await oncreate({ name: r.name, kind: r.kind, parent: r.parent });
      } catch (e) {
        error = String((e as Error)?.message ?? e);
        busy = false;
        return;
      }
      busy = false;
    }
    remember(r.name);
    close();
    // Picking the current value again still reports it: a merchant row can file its unsorted lines.
    onpick(r.name);
  }

  function clear() {
    close();
    onpick('');
  }

  function keys(e: KeyboardEvent) {
    const rows = view.rows;
    switch (e.key) {
      case 'ArrowDown':
        active = active < 0 ? edgeActive(rows) : moveActive(rows, active, 1);
        break;
      case 'ArrowUp':
        active = moveActive(rows, active, -1);
        break;
      case 'PageDown':
        for (let i = 0; i < 8; i++) active = moveActive(rows, active, 1);
        break;
      case 'PageUp':
        for (let i = 0; i < 8; i++) active = moveActive(rows, active, -1);
        break;
      case 'Enter':
        void choose(rows[active]);
        break;
      case 'Escape':
        close();
        break;
      case 'Tab':
        close(false);
        return;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  function triggerKeys(e: KeyboardEvent) {
    if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) {
      e.preventDefault();
      e.stopPropagation();
      show();
    } else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      // Typing on the closed field starts a search with that letter.
      e.preventDefault();
      e.stopPropagation();
      show(e.key);
    } else if ((e.key === 'Backspace' || e.key === 'Delete') && allowClear && value) {
      e.preventDefault();
      e.stopPropagation();
      onpick('');
    }
  }

  // Close on a press outside, or when the page scrolls or resizes under it.
  $effect(() => {
    if (!open) return;
    const down = (e: PointerEvent) => {
      const t = e.target as Node;
      if (pop?.contains(t) || btn?.contains(t)) return;
      close(false);
    };
    const moved = (e: Event) => {
      if (pop && e.target instanceof Node && pop.contains(e.target)) return;
      close(false);
    };
    window.addEventListener('pointerdown', down, true);
    window.addEventListener('scroll', moved, true);
    window.addEventListener('resize', moved);
    return () => {
      window.removeEventListener('pointerdown', down, true);
      window.removeEventListener('scroll', moved, true);
      window.removeEventListener('resize', moved);
    };
  });

  /** Render the list at the end of <body>, so tables, sheets and scrolling panels can't clip it. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  let shown = $derived(value ? pathText(value, items) : '');
</script>

<button
  bind:this={btn}
  type="button"
  class="tb-cpick"
  class:tb-cpick-cell={variant === 'cell'}
  class:tb-cpick-empty={!value}
  class:tb-cpick-suggested={suggested && !!value}
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={open ? `${id}-list` : undefined}
  aria-label={label}
  title={shown ? (suggested ? `${shown} (suggested: choose to confirm or change)` : shown) : undefined}
  {disabled}
  data-testid={testid}
  data-value={value}
  data-suggested={suggested && value ? '' : undefined}
  data-plain
  onclick={() => (open ? close() : show())}
  onkeydown={triggerKeys}
>
  <span class="tb-cpick-val">{value || placeholder}</span>
  {#if suggested && value}<span class="tb-cpick-sug">Suggested</span>{/if}
  <TbIcon name="caret-down" size={12} />
</button>

{#if open}
  <div
    class="tb-cpick-pop"
    class:up={pos.up}
    style:left={`${pos.left}px`}
    style:top={pos.up ? undefined : `${pos.top}px`}
    style:bottom={pos.up ? `${(window.innerHeight || 800) - pos.top}px` : undefined}
    style:width={`${pos.width}px`}
    style:max-height={`${pos.maxH}px`}
    bind:this={pop}
    use:portal
    data-testid={`${testid}-pop`}
  >
    <div class="tb-cpick-search">
      <TbIcon name="magnifying-glass" size={14} />
      <input
        bind:this={search}
        bind:value={query}
        type="text"
        role="combobox"
        aria-expanded="true"
        aria-controls={`${id}-list`}
        aria-autocomplete="list"
        aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
        aria-label={`Search ${label.toLowerCase()}`}
        placeholder={allowCreate ? 'Search or create a category' : 'Search categories'}
        autocomplete="off"
        spellcheck="false"
        data-plain
        onkeydown={keys}
      />
    </div>
    {#if error}<p class="tb-cpick-err" role="alert">{error}</p>{/if}
    <ul class="tb-cpick-list" role="listbox" id={`${id}-list`} aria-label={label}>
      {#each view.rows as r, i (r.key)}
        {#if r.type === 'head'}
          <li class="tb-cpick-head" role="presentation">{r.title}</li>
        {:else}
          <!-- svelte-ignore a11y_click_events_have_key_events (keys live on the search box) -->
          <li
            id={`${id}-${i}`}
            role="option"
            aria-selected={i === active}
            class="tb-cpick-opt"
            class:tb-cpick-child={r.type === 'option' && r.depth === 1}
            class:tb-cpick-parent={r.type === 'option' && r.isParent}
            class:tb-cpick-create={r.type === 'create'}
            data-kind={r.kind}
            onpointerdown={(e) => e.preventDefault()}
            onpointermove={() => (active = i)}
            onclick={() => void choose(r)}
          >
            {#if r.type === 'create'}
              <TbIcon name="plus" size={14} /><span class="tb-cpick-name" title="Type Parent > Name to make a subcategory">{r.title}</span>
            {:else}
              <i class="tb-cpick-dot" aria-hidden="true"></i>
              <span class="tb-cpick-name">{r.name}</span>
              {#if r.key.startsWith('r:') && r.parent}<small>{r.parent}</small>{/if}
              {#if r.name === value}<span class="tb-cpick-tick"><TbIcon name="check" size={14} /></span>{/if}
            {/if}
          </li>
        {/if}
      {/each}
      {#if !view.rows.length}<li class="tb-cpick-none" role="presentation">No category matches “{query}”.</li>{/if}
    </ul>
    <div class="tb-cpick-foot">
      <span><kbd>↑</kbd><kbd>↓</kbd> move · <kbd>Enter</kbd> choose · <kbd>Esc</kbd> close</span>
      {#if allowClear && value}<button type="button" class="tb-cpick-clear" onpointerdown={(e) => e.preventDefault()} onclick={clear}>No category</button>{/if}
    </div>
  </div>
{/if}
