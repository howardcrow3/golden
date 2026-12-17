<script lang="ts">
  import Goals from "./Goals.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
</script>

<h1>Goals</h1>
<p class="sub">What you are saving up for, and every card and loan you are paying down.</p>
<Goals {invoke} />

<style>
  .sub { color: var(--muted); margin: 0 0 16px; }
</style>
