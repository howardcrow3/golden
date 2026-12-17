<script lang="ts">
  import Insights from "./Insights.svelte";
  import PlanCheck from "./PlanCheck.svelte";
  import Allocate from "./Allocate.svelte";
  import type { Invoke } from "./api";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
</script>

<h1>Suggestions</h1>
<p class="sub">Ideas Golden finds in your own numbers. They are for learning and planning, not financial advice.</p>
<Insights {invoke} />
<PlanCheck {invoke} {onnavigate} />
<Allocate {invoke} />
<section class="next">
  <span class="tb-icon-tile" data-tone="accent"><TbIcon name="chat-centered-text" weight="duotone" size={18} /></span>
  <p class="empty" data-testid="suggestions-note">Want a second opinion? Ask Golden about any of these, or try one on What if first.</p>
  {#if onnavigate}
    <p class="go">
      <button type="button" onclick={() => onnavigate("Ask")}>Ask Golden</button>
      <button type="button" class="primary" onclick={() => onnavigate("What if")}>Try a what if</button>
    </p>
  {/if}
</section>

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .next { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; margin-top: 20px; padding: 14px 18px; border-radius: 18px; background: var(--sunken); box-shadow: var(--well); }
  .empty { flex: 1; min-width: 220px; color: var(--body); font-size: 13px; margin: 0; }
  .go { display: flex; gap: 8px; margin: 0; }
</style>
