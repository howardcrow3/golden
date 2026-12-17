<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { receiptFolder, stopWatchingReceipts, watchReceipts, type Invoke, type ReceiptFolder } from "./api";

  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let folder = $state<ReceiptFolder | null>(null);
  let ready = $state(false);
  let path = $state("");
  let note = $state("");
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    track("documents");
    receiptFolder(invoke)
      .then((f) => {
        folder = f && typeof f.path === "string" ? f : null;
        ready = true;
      })
      .catch(() => (ready = false));
  });

  async function watch() {
    error = "";
    note = "";
    busy = true;
    try {
      const r = await watchReceipts(path, invoke);
      folder = { path: path.trim(), lastAdded: r.added, lastMatched: r.matched };
      note =
        r.added === 0
          ? "Watching. Nothing new in the folder yet."
          : `Filed ${r.added} ${r.added === 1 ? "receipt" : "receipts"} and matched ${r.matched} to ${r.matched === 1 ? "its charge" : "their charges"}.${r.more ? " More will follow in a few minutes." : ""}`;
      if (r.skipped.length) note += ` Couldn't take: ${r.skipped.join(", ")}.`;
      path = "";
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    error = "";
    try {
      await stopWatchingReceipts(invoke);
      folder = null;
      note = "Stopped. Receipts already filed stay in the vault.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if ready}
  <div class="rf" data-testid="receipt-folder">
    <h3>Receipts folder</h3>
    {#if folder}
      <p>Watching <code data-testid="receipt-folder-path">{folder.path}</code>. Save or scan a receipt there and Golden files it here and matches it to its charge within a few minutes. Your files stay where they are.</p>
      {#if folder.lastScan}<p class="hint">Last looked {folder.lastScan}: {folder.lastAdded} new, {folder.lastMatched} matched.</p>{/if}
      <button type="button" onclick={stop}>Stop watching</button>
    {:else}
      <p class="hint">Pick a folder for receipts (PDFs or photos) and Golden files and matches new ones on its own. A receipt never adds an expense: it's attached to the charge already on your statement.</p>
      <div class="row">
        <label>Folder <input aria-label="Receipts folder" bind:value={path} placeholder="/Users/me/Receipts" /></label>
        <button type="button" disabled={busy || !path.trim()} onclick={watch}>{busy ? "Looking…" : "Watch this folder"}</button>
      </div>
    {/if}
    {#if note}<p class="ok" role="status">{note}</p>{/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .rf { margin-top: 16px; border-top: 1px solid var(--line); padding-top: 12px; }
  h3 { margin: 0 0 4px; font-size: 15px; }
  .hint { color: var(--muted); font-size: 13px; }
  .row { display: flex; gap: 8px; align-items: end; flex-wrap: wrap; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .err { color: var(--bad); }
  code { font-size: 12px; }
</style>
