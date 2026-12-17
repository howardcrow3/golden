<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { dismissLookalike, merchantLookalikes, mergeMerchants, type Invoke, type LookalikeGroup } from "./api";

  /** Look-alike merchants: merge names that are the same shop, or say they aren't. */
  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let groups = $state<LookalikeGroup[] | null>(null);
  /** Per group: the name to keep, and the names ticked to merge. */
  let keep = $state<Record<string, string>>({});
  let picked = $state<Record<string, string[]>>({});
  let note = $state("");
  let error = $state("");

  async function load() {
    try {
      const got = await merchantLookalikes(invoke);
      groups = Array.isArray(got) ? got : [];
      for (const g of groups) {
        keep[g.key] ??= g.suggested;
        picked[g.key] ??= g.names.map((n) => n.name);
      }
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    track("transactions");
    load();
  });

  function toggle(key: string, name: string, on: boolean) {
    const s = new Set(picked[key] ?? []);
    if (on) s.add(name);
    else s.delete(name);
    picked[key] = [...s];
  }

  async function merge(g: LookalikeGroup) {
    error = "";
    try {
      const into = (keep[g.key] ?? g.suggested).trim();
      const n = await mergeMerchants(picked[g.key] ?? [], into, invoke);
      note = `${n} line${n === 1 ? "" : "s"} now show as ${into}. New lines from these names will too.`;
      await load();
      onchange?.();
    } catch (e) {
      error = String(e);
    }
  }

  async function notSame(g: LookalikeGroup) {
    await dismissLookalike(g.key, invoke).catch((e) => (error = String(e)));
    await load();
  }
</script>

<section class="card" data-testid="merchant-merge">
  <h3>Look-alike merchants</h3>
  <p class="muted">Names that look like the same shop. Merging shows them under one name, now and on future imports. Categories and budgets don't change.</p>
  {#if groups && groups.length === 0}<p class="muted">No look-alike names right now.</p>{/if}
  {#each groups ?? [] as g (g.key)}
    <div class="group">
      {#each g.names as n}
        <label class="check"><input type="checkbox" checked={(picked[g.key] ?? []).includes(n.name)} onchange={(e) => toggle(g.key, n.name, e.currentTarget.checked)} /> {n.name} <span class="muted">({n.lines})</span></label>
      {/each}
      <label>Show as <input bind:value={keep[g.key]} aria-label={`Name to keep for ${g.suggested}`} /></label>
      <button type="button" disabled={!(picked[g.key] ?? []).some((x) => x !== (keep[g.key] ?? "").trim())} onclick={() => merge(g)}>Merge</button>
      <button type="button" class="link" onclick={() => notSame(g)}>Not the same</button>
    </div>
  {/each}
  {#if note}<p role="status">{note}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .muted { color: var(--muted); font-size: 12.5px; }
  .group { border-top: 1px solid var(--line, #eee); padding: 8px 0; display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; font-size: 13px; }
  .check { display: inline-flex; gap: 4px; align-items: center; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .error { color: var(--danger, #b00020); }
</style>
