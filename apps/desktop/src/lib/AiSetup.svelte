<script lang="ts">
  // First-run setup: choose where Golden's AI runs. Shown once, after the terms, until a choice is
  // saved; Settings, AI keeps the same choice afterwards.
  import AiChoice from "./AiChoice.svelte";
  import CloudConsent from "./CloudConsent.svelte";
  import { modelDownload } from "./downloads.svelte";
  import { setAiSettings, type Invoke } from "./api";

  let { invoke, ondone }: { invoke?: Invoke; ondone: () => void } = $props();
  let choice = $state<"local" | "cloud" | "off">("local");
  let consent = $state(false);
  let busy = $state(false);
  let error = $state("");
  // svelte-ignore state_referenced_locally
  const md = modelDownload(invoke);
  $effect(() => {
    md.load();
  });
  let modelNote = $derived(
    md.status ? (md.status.installed ? "Free · installed" : `Free · ${(md.status.sizeMb / 1000).toFixed(1)} GB download`) : "Free",
  );

  async function save(mode: "local" | "cloud" | "off", extra: { consent?: boolean; minimize?: boolean } = {}) {
    busy = true;
    error = "";
    try {
      await setAiSettings({ mode, ...extra }, invoke);
      // On this computer needs the model: start its download now, in the background.
      if (mode === "local" && md.status && !md.status.installed) await md.start();
      ondone();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function next() {
    if (choice === "cloud") consent = true;
    else save(choice);
  }
</script>

<div class="tb-scrim">
  <div class="tb-modal setup" role="dialog" aria-modal="true" aria-labelledby="ai-setup-title">
    <div class="tb-mbody">
      <p class="step">Setup · AI assistant</p>
      <h2 id="ai-setup-title">How should Golden's AI work?</h2>
      <p class="lead">Golden can answer questions about your money, sort new transactions and explain your retirement plan. Choose where that happens.</p>
      <AiChoice bind:value={choice} {modelNote} />
      {#if error}<p class="err" role="alert">{error}</p>{/if}
      <div class="foot">
        <small>You can change this any time in Settings, AI.</small>
        <button type="button" class="primary" onclick={next} disabled={busy}>Continue</button>
      </div>
    </div>
  </div>
</div>

{#if consent}
  <CloudConsent
    onaccept={(minimize) => {
      consent = false;
      save("cloud", { consent: true, minimize });
    }}
    oncancel={() => {
      consent = false;
      choice = "local";
    }}
  />
{/if}

<style>
  .setup { grid-template-columns: 1fr; width: min(720px, 100%); height: auto; max-height: 100%; }
  .setup .tb-mbody { padding: 28px; display: grid; gap: 16px; overflow: auto; }
  .step { margin: 0; font-size: 12.5px; color: var(--muted); }
  h2 { margin: 0; font-size: 22px; }
  .lead { margin: -6px 0 0; color: var(--body); }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: 12px; border-top: 1px solid var(--line); padding-top: 14px; flex-wrap: wrap; }
  .foot small { color: var(--muted); }
  .err { color: var(--danger); margin: 0; }
</style>
