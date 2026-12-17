<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // One plain sentence when Turtle AI cloud couldn't answer (or credits are running low). The work
  // itself was already answered on this computer, so nothing the person typed is lost.
  import { aiNotice, type AiNotice, type Invoke } from "./api";

  let { invoke, refresh = 0 }: { invoke?: Invoke; refresh?: number } = $props();
  let notice = $state<AiNotice | null>(null);
  $effect(() => {
    track("settings");
    void refresh;
    aiNotice(invoke)
      .then((n) => (notice = n && typeof n.kind === "string" && typeof n.message === "string" ? n : null))
      .catch(() => (notice = null));
  });
</script>

{#if notice}
  <p class="ai-banner" class:warn={notice.kind.startsWith("credits") || notice.kind === "no_plan"} role="status" data-testid="ai-notice">{notice.message}</p>
{/if}

<style>
  .ai-banner { margin: 8px 0; padding: 10px 14px; border-radius: var(--r-md); font-size: 13px; background: var(--hover); color: var(--body); }
  .ai-banner.warn { background: var(--accent-soft); color: var(--ink); }
</style>
