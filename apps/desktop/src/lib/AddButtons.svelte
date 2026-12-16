<script lang="ts">
  // The buttons that open the Add pickers, for screen headers.
  import { openAddPicker } from "./addPickerState.svelte";

  let { asset = true, debt = true }: { asset?: boolean; debt?: boolean } = $props();
</script>

<span class="add-buttons">
  {#if asset}<button type="button" class="primary" onclick={() => openAddPicker("asset")} data-testid="open-add-asset">+ Add account or asset</button>{/if}
  {#if debt}<button type="button" class:primary={!asset} onclick={() => openAddPicker("debt")} data-testid="open-add-debt">+ Add debt</button>{/if}
</span>

<style>
  .add-buttons { display: inline-flex; gap: 8px; flex-wrap: wrap; }
</style>
