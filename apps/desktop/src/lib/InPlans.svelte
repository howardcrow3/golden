<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { itemPlans, setItemPlans, type Invoke, type ItemInPlan } from "./api";

  /**
   * "In plans" for one Base plan item: which alternate plans have it. Shown only when there are
   * alternate plans and the item has been saved (so it has an id).
   */
  let { invoke, key, list, id, label = "this item" }: { invoke?: Invoke; key: string; list: string; id?: string; label?: string } = $props();

  let rows = $state<ItemInPlan[]>([]);
  let open = $state(false);
  let error = $state("");

  $effect(() => {
    track("plans");
    if (!id) return;
    itemPlans(key, list, id, invoke)
      .then((r) => (rows = Array.isArray(r) ? r : []))
      .catch(() => (rows = []));
  });

  let summary = $derived.by(() => {
    const out = rows.filter((r) => !r.included).length;
    if (out === 0) return "All plans";
    if (out === rows.length) return "Base plan only";
    return `Base + ${rows.length - out} of ${rows.length} alternates`;
  });

  async function toggle(plan: number, on: boolean) {
    if (!id) return;
    error = "";
    const include = rows.filter((r) => (r.plan === plan ? on : r.included)).map((r) => r.plan);
    try {
      rows = await setItemPlans(key, list, id, include, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if id && rows.length > 0}
  <span class="inplans">
    <button type="button" class="chip" aria-expanded={open} aria-label={`In plans for ${label}: ${summary}`} onclick={() => (open = !open)}>In plans: {summary}</button>
    {#if open}
      <span class="menu" role="group" aria-label={`Plans that include ${label}`}>
        <label class="row"><input type="checkbox" checked disabled /> Base plan</label>
        {#each rows as r (r.plan)}
          <label class="row">
            <input type="checkbox" checked={r.included} onchange={(e) => toggle(r.plan, (e.currentTarget as HTMLInputElement).checked)} />
            {r.name}{#if r.changed && r.included}<small> (changed there)</small>{/if}
          </label>
        {/each}
        {#if error}<small class="error" role="alert">{error}</small>{/if}
      </span>
    {/if}
  </span>
{/if}

<style>
  .inplans { position: relative; display: inline-flex; flex-direction: column; gap: 4px; }
  .chip { font-size: 12px; padding: 2px 10px; border-radius: var(--r-pill); }
  .menu { position: absolute; top: calc(100% + 4px); right: 0; z-index: 5; min-width: 200px; box-shadow: 0 4px 16px rgba(0,0,0,.08); display: grid; gap: 4px; padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--surface); font-size: 13px; }
  .row { display: flex; flex-direction: row; align-items: center; gap: 6px; color: var(--ink); font-size: 13px; }
  small { color: var(--muted); }
</style>
