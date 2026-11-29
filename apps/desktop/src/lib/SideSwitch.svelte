<script lang="ts">
  import type { SideFilter } from "./api";

  let { value = $bindable("all"), onchange }: { value?: SideFilter; onchange?: (v: SideFilter) => void } = $props();
  const OPTIONS: [SideFilter, string][] = [["all", "All"], ["personal", "Personal"], ["business", "Business"]];
</script>

<div class="tb-seg" role="group" aria-label="Side">
  {#each OPTIONS as [v, label]}
    <button type="button" aria-pressed={value === v} onclick={() => { value = v; onchange?.(v); }}>{label}</button>
  {/each}
</div>
