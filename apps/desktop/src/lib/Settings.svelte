<script lang="ts">
  import License from "./License.svelte";
  import Privacy from "./Privacy.svelte";
  import About from "./About.svelte";
  import Feedback from "./Feedback.svelte";
  import Terms from "./Terms.svelte";
  import AiPanel from "./AiPanel.svelte";
  import Business from "./Business.svelte";
  import Backups from "./Backups.svelte";
  import Assistants from "./Assistants.svelte";
  import Folders from "./Folders.svelte";
  import Family from "./Family.svelte";
  import Household from "./Household.svelte";
  import Usage from "./Usage.svelte";

  export type SettingsTab = "Family" | "Household" | "Licence" | "AI" | "Usage" | "Assistants" | "Business" | "Folders" | "Privacy" | "Backups" | "Terms" | "About" | "Feedback";
  let {
    tab = $bindable("Licence"),
    canFeedback = false,
    notice = "",
    onclose,
  }: { tab?: SettingsTab; canFeedback?: boolean; notice?: string; onclose: () => void } = $props();
  let tabs = $derived<SettingsTab[]>(canFeedback ? ["Family", "Household", "Licence", "AI", "Usage", "Assistants", "Business", "Folders", "Privacy", "Backups", "Terms", "About", "Feedback"] : ["Family", "Household", "Licence", "AI", "Usage", "Assistants", "Business", "Folders", "Privacy", "Backups", "Terms", "About"]);

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tb-scrim" onclick={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="tb-modal" role="dialog" aria-modal="true" aria-label="Settings">
    <div class="tb-mtabs" role="tablist" aria-label="Settings sections">
      <div class="ttl">Settings</div>
      {#each tabs as t}
        <button role="tab" aria-selected={tab === t} onclick={() => (tab = t)}>{t}</button>
      {/each}
    </div>
    <div class="tb-mbody">
      <div class="tb-mhead">
        <h2>{tab}</h2>
        <button class="tb-xbtn" aria-label="Close settings" onclick={onclose}>×</button>
      </div>
      <div class="tb-mpanel" role="tabpanel">
        {#if tab === "Family"}<Family />{:else if tab === "Household"}<Household />{:else if tab === "Licence"}<License {notice} />{:else if tab === "AI"}<AiPanel />{:else if tab === "Usage"}<Usage />{:else if tab === "Assistants"}<Assistants />{:else if tab === "Business"}<Business />{:else if tab === "Folders"}<Folders />{:else if tab === "Privacy"}<Privacy />{:else if tab === "Backups"}<Backups />{:else if tab === "Terms"}<Terms />{:else if tab === "About"}<About />{:else}<Feedback />{/if}
      </div>
    </div>
  </div>
</div>

<style>
  /* The modal header already names the tab, so the screen's own title is redundant here. */
  .tb-mpanel :global(h1) { display: none; }
  .tb-mhead h2 { margin: 0; }
</style>
