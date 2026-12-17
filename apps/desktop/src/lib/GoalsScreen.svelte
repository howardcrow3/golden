<script lang="ts">
  import Goals from "./Goals.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<Goals {invoke} />
