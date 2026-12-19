<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import { tick } from "svelte";
  import { planCheck, type Invoke, type PlanCheck, type PlanGap } from "./api";

  let { invoke, onnavigate, version = 0 }: { invoke?: Invoke; onnavigate?: (page: string) => void; version?: number } = $props();
  let check = $state<PlanCheck | null>(null);
  let asked = $state(false);
  let error = $state("");

  async function ask() {
    asked = true;
    error = "";
    try {
      const c = await planCheck(invoke);
      check = c && Array.isArray(c.gaps) ? c : null;
    } catch (e) {
      check = null;
      error = e instanceof Error ? e.message : String(e);
    }
  }
  // Ask again after the plan is saved, once the person has asked.
  $effect(() => {
    track(...PLAN);
    void version;
    if (asked) ask();
  });

  async function go(g: PlanGap) {
    if (onnavigate) onnavigate(g.page);
    await tick();
    if (!g.field) return;
    const el = document.querySelector<HTMLElement>(`[aria-label="${g.field}"]`);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
    el?.focus();
  }
</script>

<section class="tb-section" aria-label="Is my plan complete?" data-testid="plan-check">
  {#if !check}
    <button type="button" onclick={ask}>Is my plan complete?</button>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  {:else}
    <TbPanelHead icon="list-checks" title="Is my plan complete?" />
    <p class:done={check.complete}>{check.summary}</p>
    {#each check.gaps as g (g.key)}
      <div class="gap" data-testid="plan-gap">
        <div><b>{g.title}</b>{#if g.weight === "high"} <span class="badge">matters most</span>{/if}<div class="muted small">{g.detail}</div></div>
        <button type="button" onclick={() => go(g)} aria-label={`Fix ${g.title}`}>Go</button>
      </div>
    {/each}
    {#if check.looksGood.length}<p class="muted small">Looks good: {check.looksGood.join(", ")}.</p>{/if}
    <button type="button" class="link" onclick={ask}>Check again</button>
  {/if}
</section>

<style>
  .gap { display: flex; justify-content: space-between; align-items: center; gap: 16px; padding: 10px 12px; margin: 8px 0; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .muted { color: var(--muted); }
  .small { font-size: 12px; }
  .done { color: var(--good, var(--accent)); }
  .err { color: var(--bad); }
</style>
