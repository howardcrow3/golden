<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Shown at the top of every page when an AI assistant has suggested changes that wait for the
  // person's OK. Checks every 15 seconds while Golden is open; Review opens Settings, Assistants.
  import { pendingSuggestions, type Invoke } from "./api";

  let { invoke, onreview, every = 15_000 }: { invoke?: Invoke; onreview: () => void; every?: number } = $props();
  let count = $state(0);

  $effect(() => {
    track("settings");
    const check = () => pendingSuggestions(invoke).then((n) => (count = n)).catch(() => {});
    check();
    const t = setInterval(check, every);
    return () => clearInterval(t);
  });
</script>

{#if count > 0}
  <section class="sug" role="status" data-testid="suggestion-banner">
    <span>An AI assistant suggested {count === 1 ? "a change" : `${count} changes`}. Nothing changes until you approve.</span>
    <span class="grow"></span>
    <button class="primary" onclick={onreview} data-testid="suggestion-review">Review</button>
  </section>
{/if}

<style>
  .sug { display: flex; align-items: center; gap: 8px; margin: 0 0 16px; padding: 10px 14px; background: var(--accent-soft); border: 1px solid var(--line); }
  .grow { flex: 1; }
</style>
