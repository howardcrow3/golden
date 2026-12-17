<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // The composer's chip: where the next answer comes from, switched in one click. Shown only when
  // Turtle AI cloud is turned on; it flips the Ask and What if switch in Settings, AI.
  import { aiSettings, setAiSettings, type AiSettings, type Invoke } from "./api";
  import { engineOf, withEngine } from "./ai";

  let { invoke }: { invoke?: Invoke } = $props();
  let s = $state<AiSettings | null>(null);
  let open = $state(false);
  $effect(() => {
    track("settings");
    aiSettings(invoke)
      .then((v) => (s = v && typeof v.mode === "string" && Array.isArray(v.features) ? v : null))
      .catch(() => (s = null));
  });
  let engine = $derived(s ? engineOf(s, "assistant") : "local");

  async function use(e: "local" | "cloud") {
    open = false;
    if (!s || e === engine) return;
    try {
      s = await setAiSettings({ mode: "cloud", features: withEngine(s, "assistant", e), minimize: s.minimize }, invoke);
    } catch {
      // the chip keeps showing the saved engine
    }
  }
</script>

{#if s?.mode === "cloud"}
  <span class="engine-wrap">
    <button type="button" class="engine" aria-haspopup="menu" aria-expanded={open} onclick={() => (open = !open)} data-testid="engine-chip">
      <span class="dot" class:local={engine === "local"}></span>{engine === "cloud" ? "Turtle AI cloud" : "On this computer"} ▾
    </button>
    {#if open}
      <span class="menu" role="menu">
        <button type="button" role="menuitemradio" aria-checked={engine === "cloud"} onclick={() => use("cloud")}><b>Turtle AI cloud</b><small>Best answers · about 1 credit</small></button>
        <button type="button" role="menuitemradio" aria-checked={engine === "local"} onclick={() => use("local")}><b>On this computer</b><small>Private · free · slower</small></button>
      </span>
    {/if}
  </span>
{/if}

<style>
  .engine-wrap { position: relative; display: inline-flex; }
  .engine { display: inline-flex; align-items: center; gap: 6px; border: 1px solid var(--line); border-radius: var(--r-pill); height: 28px; padding: 0 10px 0 8px; font-size: 12.5px; background: var(--paper); color: var(--ink); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
  .dot.local { background: var(--ok); }
  .menu { position: absolute; bottom: 34px; left: 0; width: 260px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); box-shadow: var(--shadow-pop); padding: 6px; display: grid; gap: 2px; z-index: 5; }
  .menu button { display: grid; gap: 1px; width: 100%; text-align: left; border: 0; background: transparent; padding: 8px 10px; border-radius: var(--r-sm); height: auto; white-space: normal; }
  .menu button[aria-checked="true"], .menu button:hover { background: var(--hover); }
  .menu b { font-weight: 500; font-size: 13px; }
  .menu small { color: var(--muted); font-size: 12px; }
</style>
