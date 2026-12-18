<script lang="ts">
  // Holds a screen's cards and shows a hint when none of them has anything to show yet.
  import type { Snippet } from "svelte";
  import { goTo, type GoTarget } from "./goTo";

  /** `actions` are buttons for every step the hint names, so none of them is plain text. */
  let { hint, actions = [], children }: { hint: string; actions?: { label: string; to: GoTarget }[]; children: Snippet } = $props();
  let box = $state<HTMLDivElement | null>(null);
  let empty = $state(false);
  $effect(() => {
    const el = box;
    if (!el) return;
    const check = () => (empty = el.childElementCount === 0);
    check();
    const mo = new MutationObserver(check);
    mo.observe(el, { childList: true });
    return () => mo.disconnect();
  });
</script>

<div bind:this={box} class="body">{@render children()}</div>
{#if empty}
  <div class="tb-empty" data-testid="screen-empty">
    <p>{hint}</p>
    {#if actions.length}
      <p class="acts">{#each actions as a, i (a.to)}<button type="button" class:primary={i === 0} data-goto={a.to} onclick={() => goTo(a.to)}>{a.label}</button>{/each}</p>
    {/if}
  </div>
{/if}

<style>
  .body:empty { display: none; }
  .acts { display: flex; gap: 8px; justify-content: center; flex-wrap: wrap; margin-top: 12px; }
</style>
