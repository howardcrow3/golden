<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { listTransactions, type Invoke, type TxnRow } from "./api";
  import { buildCommands, type Command, type PaletteContext } from "./paletteCommands";
  import { localToday } from "./localDate";

  /** Ctrl/⌘K: jump to a screen or setting, find a payee, run an action, or ask. */
  let {
    invoke,
    pages,
    settings,
    actions,
    onrun,
    onclose,
  }: {
    invoke?: Invoke;
    pages: readonly string[];
    settings: readonly string[];
    actions: PaletteContext["actions"];
    onrun: (c: Command) => void;
    onclose: () => void;
  } = $props();

  let query = $state("");
  let active = $state(0);
  let txns = $state<TxnRow[]>([]);
  let input: HTMLInputElement | undefined = $state();

  $effect(() => {
    input?.focus();
  });
  // The last year of lines, so a payee can be found by name; the list is capped by the app.
  $effect(() => {
    track("transactions", "accounts");
    const to = localToday();
    const from = new Date(to);
    from.setUTCFullYear(to.getUTCFullYear() - 1);
    listTransactions(from.toISOString().slice(0, 10), to.toISOString().slice(0, 10), false, invoke)
      .then((rows) => (txns = Array.isArray(rows) ? rows : []))
      .catch(() => (txns = []));
  });

  let items = $derived(buildCommands(query, { pages, settings, actions, txns }));
  $effect(() => {
    query;
    active = 0;
  });

  function run(c: Command) {
    onrun(c);
    onclose();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(active + 1, items.length - 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(active - 1, 0);
    } else if (e.key === "Enter" && items[active]) {
      e.preventDefault();
      run(items[active]);
    }
  }
</script>

<div class="scrim" role="presentation" onclick={onclose}></div>
<div class="palette" role="dialog" aria-modal="true" aria-label="Command palette">
  <input
    bind:this={input}
    bind:value={query}
    onkeydown={key}
    placeholder="Go to, find a payee, run an action, or ask…"
    aria-label="Search commands"
    role="combobox"
    aria-expanded="true"
    aria-controls="palette-list"
    aria-activedescendant={items.length ? `palette-${active}` : undefined}
  />
  <ul id="palette-list" role="listbox" data-testid="palette-list">
    {#each items as c, i}
      <li id={`palette-${i}`} role="option" aria-selected={i === active}>
        <button type="button" class:active={i === active} onclick={() => run(c)} onmouseenter={() => (active = i)}>
          <span class="kind">{c.kind === "page" ? "Screen" : c.kind === "settings" ? "Setting" : c.kind === "action" ? "Action" : c.kind === "txn" ? "Payee" : "Ask"}</span>
          {c.label}
          {#if c.kind === "txn"}<span class="detail">{c.detail}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
  <p class="hint">↑↓ to move, Enter to run, Esc to close</p>
</div>

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 50; }
  .palette { position: fixed; top: 12vh; left: 50%; transform: translateX(-50%); width: min(560px, 92vw); z-index: 51; background: var(--raised); color: var(--ink); border: 0; border-radius: 18px; box-shadow: var(--sheen), var(--elev-3); padding: 12px; }
  .palette input { width: 100%; font-size: 15px; padding: 8px 10px; box-sizing: border-box; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; max-height: 50vh; overflow: auto; }
  li button { width: 100%; text-align: left; border: 0; background: transparent; color: var(--ink); padding: 7px 8px; border-radius: 6px; font-size: 13.5px; height: auto; white-space: normal; display: flex; gap: 8px; align-items: baseline; }
  li button.active { background: var(--hover); }
  .kind { font-size: 11px; color: var(--muted); width: 52px; flex: none; }
  .detail { margin-left: auto; font-size: 12px; color: var(--muted); }
  .hint { font-size: 11px; color: var(--muted); margin: 6px 2px 0; }
</style>
