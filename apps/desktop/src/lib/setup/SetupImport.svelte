<script lang="ts">
  // Setup, stage 1: connect a bank or bring in statements. The adding part of the Documents screen,
  // so everything it can read (statements, scans, a watched folder) works here too.
  import Documents from "../Documents.svelte";
  import type { Invoke } from "../api";

  let {
    invoke,
    onsettings,
    onfamily,
    onnavigate,
  }: { invoke?: Invoke; onsettings?: () => void; onfamily?: () => void; onnavigate?: (page: string) => void } = $props();
</script>

<div class="bank">
  <div>
    <b>Connect your banks</b>
    <span>Balances and transactions arrive on their own and stay current.</span>
  </div>
  <button type="button" onclick={() => onnavigate?.("Banks")}>Connect a bank</button>
</div>
<p class="or">Or add statements. Drop a whole year at once; Golden sorts out which account each belongs to.</p>
<Documents {invoke} {onsettings} {onfamily} compact />

<style>
  .bank { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 14px 18px; border-radius: 14px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); margin-bottom: 12px; }
  .bank b { display: block; color: var(--ink); }
  .bank span { font-size: 13px; color: var(--muted); }
  .or { margin: 0 0 10px; font-size: 13px; color: var(--body); }
</style>
