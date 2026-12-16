<script lang="ts">
  // Holds a screen's cards and shows a hint when none of them has anything to show yet.
  import type { Snippet } from "svelte";

  let { hint, children }: { hint: string; children: Snippet } = $props();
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
{#if empty}<div class="tb-empty" data-testid="screen-empty"><p>{hint}</p></div>{/if}

<style>
  .body:empty { display: none; }
</style>
