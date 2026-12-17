<script lang="ts">
  // Shown in place of a plan-based screen until the person has entered a plan of their own.
  // Golden never projects an invented household as theirs: it asks for the real one instead.
  // Pass `needsSetup` when the screen already knows; leave it out and the gate asks the app
  // (and asks again whenever the household is saved).
  import type { Snippet } from "svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { planNeedsSetup, type Invoke } from "./api";
  import { PLAN, track } from "./dataChanges.svelte";

  let {
    needsSetup,
    what,
    title,
    why = "Golden doesn't know your savings, income or ages yet, so there is nothing real to show.",
    invoke,
    children,
  }: { needsSetup?: boolean; what: string; title?: string; why?: string; invoke?: Invoke; children?: Snippet } = $props();

  let asked = $state<boolean | null>(null);
  $effect(() => {
    if (needsSetup !== undefined) return;
    track(...PLAN);
    const load = () =>
      planNeedsSetup(invoke)
        .then((v) => (asked = v))
        // If the app can't say, show the screen: it carries its own example notes.
        .catch(() => (asked = false));
    load();
    window.addEventListener("golden:household-saved", load);
    return () => window.removeEventListener("golden:household-saved", load);
  });
  let blocked = $derived(needsSetup ?? asked);

  function setUp() {
    window.dispatchEvent(new CustomEvent("golden:navigate", { detail: "Retirement" }));
  }
</script>

{#if blocked === null}
  <!-- Checking: show nothing rather than a flash of figures. -->
{:else if blocked}
  <section class="gate-page" aria-label={title ?? what}>
    {#if title}<header><h1>{title}</h1></header>{/if}
    <div class="tb-empty setup" data-testid="plan-setup-gate" role="note">
      <span class="tb-icon-tile" data-tone="accent"><TbIcon name="compass" weight="duotone" size={18} /></span>
      <b>{what} needs your plan.</b>
      <p>{why}</p>
      <button type="button" class="primary" onclick={setUp}>Set up your plan</button>
    </div>
  </section>
{:else}
  {@render children?.()}
{/if}

<style>
  .gate-page { padding: 0; }
  .gate-page header { margin: 0 0 16px; }
  .setup { justify-items: start; gap: 10px; max-width: 560px; }
  .setup p { margin: 0; }
</style>
