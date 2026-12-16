<script lang="ts">
  import Goals from "./Goals.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Goals</h1>
<p class="sub">Things you are saving for, and how close each one is.</p>
<Goals {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
</style>
