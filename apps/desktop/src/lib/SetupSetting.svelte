<script lang="ts">
  // Settings > About: put Set up Golden back in the sidebar after "I'm done with setup", or take it out.
  import { hideOnboarding, onboarding, type Invoke } from "./api";
  import { track } from "./dataChanges.svelte";

  let { invoke }: { invoke?: Invoke } = $props();
  let shown = $state<boolean | null>(null);
  let error = $state("");
  $effect(() => {
    track("settings");
    onboarding(invoke)
      .then((o) => (shown = o.inSidebar ?? o.stage < 4))
      .catch(() => (shown = null));
  });
  async function set(on: boolean) {
    try {
      const o = await hideOnboarding(!on, invoke);
      shown = o.inSidebar ?? on;
      error = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if shown !== null}
  <section class="card" data-testid="setup-setting">
    <label class="line"><span>Show Set up Golden in the sidebar</span><input type="checkbox" checked={shown} onchange={(e) => set(e.currentTarget.checked)} aria-label="Show Set up Golden in the sidebar" /></label>
    <p class="muted">Your setup answers are kept. Turn this on to pick up what's left, or off once you're done with setup.</p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </section>
{/if}
