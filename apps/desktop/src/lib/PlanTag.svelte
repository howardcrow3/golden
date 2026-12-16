<script lang="ts">
  import { useInBase, type Invoke } from "./api";
  import InPlans from "./InPlans.svelte";

  /**
   * Beside a plan item: on the Base plan, the "In plans" control; on an alternate, a tag when
   * the item is changed in it or only in it, with a button to make this version the Base plan's.
   */
  let {
    invoke,
    plan,
    states = {},
    key = "household",
    list,
    id,
    label,
    onbase,
  }: {
    invoke?: Invoke;
    plan: number | null;
    states?: Record<string, string>;
    key?: string;
    list: string;
    id?: string;
    label: string;
    onbase?: () => void;
  } = $props();

  let busy = $state(false);
  let error = $state("");

  async function toBase() {
    if (plan === null || !id) return;
    busy = true;
    error = "";
    try {
      await useInBase(plan, key, list, id, invoke);
      onbase?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if plan === null}
  <InPlans {invoke} {key} {list} {id} {label} />
{:else if id && (states[id] === "changed" || states[id] === "added")}
  <span class="tag" title={states[id] === "changed" ? "Changed in this plan; the Base plan keeps its own figures" : "Only in this plan"}>{states[id] === "changed" ? "Changed in this plan" : "Only in this plan"}</span>
  <button type="button" class="link" disabled={busy} aria-label={`Use this version of ${label} in the Base plan`} title="Put this version in the Base plan too; other plans that didn't change it get it as well" onclick={toBase}>Use in Base plan</button>
  {#if error}<span class="err" role="alert">{error}</span>{/if}
{:else if !id}
  <span class="tag" title="Saved with this plan when you run it">New in this plan</span>
{/if}

<style>
  .tag { font-size: 12px; padding: 2px 8px; border-radius: var(--r-pill); background: var(--accent-soft); color: var(--ink); white-space: nowrap; }
  .link { background: none; border: none; height: auto; padding: 0 0 0 6px; font-size: 12px; color: inherit; text-decoration: underline; cursor: pointer; white-space: nowrap; }
  .err { color: var(--bad); font-size: 12px; padding-left: 6px; }
</style>
