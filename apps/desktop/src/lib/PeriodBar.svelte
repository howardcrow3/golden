<script lang="ts">
  // Week / month / quarter / year, and Personal / Business / All once "I have a business" is on.
  import { GRAINS, GRAIN_LABEL, type Grain } from "./grain";
  import SideSwitch from "./SideSwitch.svelte";
  import { businessEnabled, type Invoke, type SideFilter } from "./api";
  import { loadSideView, saveSideView } from "./sideView";

  let { grain = $bindable("month"), side = $bindable("all"), business = $bindable(false), grains = true, invoke }: { grain?: Grain; side?: SideFilter; business?: boolean; grains?: boolean; invoke?: Invoke } = $props();
  let chosen = $state<SideFilter>(loadSideView());
  $effect(() => {
    businessEnabled(invoke)
      .then((on) => (business = on))
      .catch(() => (business = false));
  });
  $effect(() => {
    side = business ? chosen : "all";
  });
</script>

{#if grains || business}<div class="bar">
  {#if grains}
    <div class="tb-seg" role="group" aria-label="Time grain">
      {#each GRAINS as g}
        <button type="button" aria-pressed={grain === g} onclick={() => (grain = g)}>{GRAIN_LABEL[g]}</button>
      {/each}
    </div>
  {/if}
  {#if business}<SideSwitch bind:value={chosen} onchange={saveSideView} />{/if}
</div>{/if}

<style>
  .bar { display: flex; gap: 12px; flex-wrap: wrap; align-items: center; margin-bottom: 20px; }
</style>
