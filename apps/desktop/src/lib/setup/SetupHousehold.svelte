<script lang="ts">
  // Setup, stage 3: who's in the household (Settings > Family, started from the names on the pay),
  // how you file taxes and where you live.
  import Family from "../Family.svelte";
  import { queueFamilyPerson } from "../familyPrefill";
  import { getHousehold, onboarding, saveHousehold, type Household, type Invoke } from "../api";

  let { invoke }: { invoke?: Invoke } = $props();
  let h = $state<Household | null>(null);
  let loaded: Household | null = null;
  let ready = $state(false);
  let error = $state("");
  let saved = $state("");

  $effect(() => {
    (async () => {
      try {
        // The names chosen for each paycheck become adults in the household, once.
        const o = await onboarding(invoke).catch(() => null);
        for (const n of new Set(Object.values(o?.payNames ?? {}))) queueFamilyPerson({ name: n, role: "owner", accounts: [] });
        loaded = await getHousehold(invoke);
        h = structuredClone(loaded);
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      } finally {
        ready = true;
      }
    })();
  });
  async function save() {
    if (!h) return;
    error = "";
    try {
      await saveHousehold($state.snapshot(h), invoke, loaded);
      loaded = structuredClone($state.snapshot(h));
      saved = "Saved";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const FILINGS: [Household["filing"], string][] = [
    ["married_joint", "Married filing jointly"],
    ["single", "Single"],
    ["head_of_household", "Head of household"],
    ["married_separate", "Married filing separately"],
  ];
</script>

{#if ready}
  <div class="tax">
    {#if h}
      <label>How you file taxes
        <select bind:value={h.filing} onchange={save} aria-label="How you file taxes">
          {#each FILINGS as [v, l] (v)}<option value={v}>{l}</option>{/each}
        </select>
      </label>
      <label>Where you live
        <input bind:value={h.state} onchange={save} maxlength="2" placeholder="CA" aria-label="State you live in, two letters" data-plain />
      </label>
      {#if saved}<span class="ok" role="status">{saved}</span>{/if}
    {/if}
  </div>
  <div class="family"><Family {invoke} /></div>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .tax { display: flex; flex-wrap: wrap; align-items: end; gap: 16px; margin-bottom: 14px; }
  .tax label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .tax select { min-width: 220px; }
  .tax input { width: 80px; text-transform: uppercase; }
  .ok { font-size: 12.5px; color: var(--ok); }
  /* Family is a full screen elsewhere; here its own title would repeat the step's. */
  .family :global(h1) { display: none; }
  .err { color: var(--danger); }
</style>
