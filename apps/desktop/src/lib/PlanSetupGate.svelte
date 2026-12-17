<script lang="ts">
  // Shown in place of a plan-based screen until the person has entered a plan of their own.
  // Golden never projects an invented household as theirs: it asks for the real one instead.
  import type { Snippet } from "svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  let {
    needsSetup,
    what,
    why = "Golden doesn't know your savings, income or ages yet, so there is nothing real to show.",
    children,
  }: { needsSetup: boolean; what: string; why?: string; children?: Snippet } = $props();

  function setUp() {
    window.dispatchEvent(new CustomEvent("golden:navigate", { detail: "Retirement" }));
  }
</script>

{#if needsSetup}
  <div class="tb-empty setup" data-testid="plan-setup-gate" role="note">
    <span class="tb-icon-tile" data-tone="accent"><TbIcon name="compass" weight="duotone" size={18} /></span>
    <b>{what} needs your plan.</b>
    <p>{why}</p>
    <button type="button" class="primary" onclick={setUp}>Set up your plan</button>
  </div>
{:else}
  {@render children?.()}
{/if}

<style>
  .setup { justify-items: start; gap: 10px; max-width: 560px; }
  .setup p { margin: 0; }
</style>
