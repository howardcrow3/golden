<script lang="ts">
  import Insights from "./Insights.svelte";
  import PlanCheck from "./PlanCheck.svelte";
  import Allocate from "./Allocate.svelte";
  import type { Invoke } from "./api";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
</script>

<h1>Suggestions</h1>
<p class="sub">Ideas Golden finds in your own numbers. They are for learning and planning, not financial advice.</p>
<Insights {invoke} />
<PlanCheck {invoke} {onnavigate} />
<Allocate {invoke} />
<p class="empty" data-testid="suggestions-note">Want a second opinion? Ask Golden about any of these, or try one on What if first.</p>
{#if onnavigate}
  <p class="go">
    <button type="button" onclick={() => onnavigate("Ask")}>Ask Golden</button>
    <button type="button" onclick={() => onnavigate("What if")}>Try a what if</button>
  </p>
{/if}

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .empty { color: var(--muted); font-size: 13px; margin-top: 20px; }
  .go { display: flex; gap: 8px; }
</style>
