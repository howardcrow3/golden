<script lang="ts">
  // The side sheet (docs/DATA-ENTRY.md in turtlebox-ui): one thing up close, sliding in from the
  // right while the screen beside it stays usable. Title is the thing's name, the save state sits
  // beside it, Esc or ✕ closes. Everything inside autosaves; there is no Save button.
  import type { Snippet } from "svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import type { SaveState } from "./autosave.svelte";

  let {
    title,
    sub = "",
    icon = "",
    saveState = "idle",
    error = "",
    onretry,
    onclose,
    testid = "side-sheet",
    children,
    footer,
  }: {
    title: string;
    sub?: string;
    /** A TbIcon name for the tile beside the title. */
    icon?: string;
    saveState?: SaveState;
    error?: string;
    onretry?: () => void;
    onclose: () => void;
    testid?: string;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  let el = $state<HTMLElement | null>(null);
  $effect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      // Esc inside an open suggestion list or menu belongs to that first.
      const t = e.target as HTMLElement | null;
      if (t?.closest("[role='listbox'],[role='menu']")) return;
      onclose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  // Focus the first field when it opens.
  $effect(() => {
    el?.querySelector<HTMLElement>("input,select,textarea")?.focus();
  });
</script>

<div class="ss" role="dialog" aria-modal="false" aria-labelledby={`${testid}-title`} data-testid={testid} bind:this={el}>
  <header>
    {#if icon}<span class="tile"><TbIcon name={icon} size={18} /></span>{/if}
    <div class="t">
      <b id={`${testid}-title`}>{title}</b>
      {#if sub}<small>{sub}</small>{/if}
    </div>
    <span class="tag" data-state={saveState} role="status" data-testid={`${testid}-state`}>
      {#if saveState === "draft"}Draft{:else if saveState === "saving"}Saving…{:else if saveState === "saved"}✓ Saved{:else if saveState === "error"}Not saved{/if}
    </span>
    <button type="button" class="x" aria-label="Close" onclick={onclose}><TbIcon name="x" size={16} /></button>
  </header>
  {#if saveState === "error" && error}
    <p class="err" role="alert">{error}{#if onretry} <button type="button" class="link" onclick={onretry}>Try again</button>{/if}</p>
  {/if}
  <div class="body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</div>

<style>
  .ss { position: fixed; top: 12px; right: 12px; bottom: 12px; width: min(420px, calc(100vw - 24px)); z-index: 61; display: flex; flex-direction: column; gap: 12px; padding: 16px; border-radius: 20px; background: var(--canvas); box-shadow: var(--sheen), var(--elev-3); animation: slide 0.22s cubic-bezier(0.2, 0.8, 0.2, 1); overflow: hidden; }
  @keyframes slide { from { transform: translateX(24px); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .ss { animation: none; } }
  header { display: flex; align-items: center; gap: 10px; }
  .tile { flex: none; width: 36px; height: 36px; border-radius: 11px; display: grid; place-items: center; background: var(--accent-soft); color: var(--ink); }
  .t { flex: 1; min-width: 0; display: grid; }
  .t b { font-size: 17px; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .t small { font-size: 12px; color: var(--muted); }
  .tag { font-size: 12px; font-weight: 600; padding: 2px 9px; border-radius: 999px; background: var(--sunken); box-shadow: var(--well); color: var(--muted); white-space: nowrap; }
  .tag:empty { display: none; }
  .tag[data-state="saved"] { color: var(--ok); }
  .tag[data-state="error"] { color: var(--danger); }
  .x { appearance: none; border: 0; width: 32px; height: 32px; border-radius: 10px; display: grid; place-items: center; background: var(--raised); box-shadow: var(--sheen), var(--elev-1); color: var(--body); cursor: pointer; padding: 0; }
  .body :global(input:not([type="checkbox"]):not([type="radio"])), .body :global(select), .body :global(textarea) { width: 100%; min-width: 0; box-sizing: border-box; }
  .body { flex: 1; overflow-y: auto; display: grid; align-content: start; gap: 12px; padding: 2px; }
  footer { display: flex; justify-content: space-between; align-items: center; font-size: 12px; color: var(--muted); }
  .err { margin: 0; font-size: 13px; color: var(--danger); }
</style>
