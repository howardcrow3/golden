<script lang="ts">
  import type { Invoke } from "./api";
  import InPlans from "./InPlans.svelte";

  /**
   * Beside a plan item: on the Base plan, the "In plans" control; on an alternate, a tag when
   * the item is changed in it or only in it.
   */
  let {
    invoke,
    plan,
    states = {},
    key = "household",
    list,
    id,
    label,
  }: { invoke?: Invoke; plan: number | null; states?: Record<string, string>; key?: string; list: string; id?: string; label: string } = $props();
</script>

{#if plan === null}
  <InPlans {invoke} {key} {list} {id} {label} />
{:else if id && states[id] === "changed"}
  <span class="tag" title="Changed in this plan; the Base plan keeps its own figures">Changed in this plan</span>
{:else if id && states[id] === "added"}
  <span class="tag" title="Only in this plan">Only in this plan</span>
{:else if !id}
  <span class="tag" title="Saved with this plan when you run it">New in this plan</span>
{/if}

<style>
  .tag { font-size: 12px; padding: 2px 8px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); white-space: nowrap; }
</style>
