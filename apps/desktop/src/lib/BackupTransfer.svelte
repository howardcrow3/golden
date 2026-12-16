<script lang="ts">
  import { exportBackup, restoreBackup, type Invoke } from "./api";

  /** A portable backup file: moves Golden's data to another computer, or brings it back. */
  let { invoke }: { invoke?: Invoke } = $props();
  let note = $state("");
  let error = $state("");

  async function backup() {
    note = "";
    try {
      note = `Backup saved to ${await exportBackup(invoke)}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function readBytes(f: File): Promise<Uint8Array> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(new Uint8Array(r.result as ArrayBuffer));
      r.onerror = () => reject(new Error("Couldn't read that file."));
      r.readAsArrayBuffer(f);
    });
  }

  /** "Ana", "Ana and Ben", "Ana, Ben and Cy". */
  function listNames(names: string[]): string {
    return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  }

  async function restore(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    note = "";
    error = "";
    try {
      const r = await restoreBackup(await readBytes(f), invoke);
      note = `Restored ${r.added} transactions (${r.skippedDuplicates} were already here` +
        (r.skippedClosed ? `, ${r.skippedClosed} left out because their month is closed` : "") + `)` +
        (r.settingsRestored.length ? ` and your ${r.settingsRestored.join(", ").replace("user_rules", "category rules")}.` : ".") +
        (r.documentsRestored ? ` ${r.documentsRestored} document${r.documentsRestored === 1 ? "" : "s"} added to the vault.` : "") +
        (r.unmatchedPeople?.length
          ? ` No one in this household matches ${listNames(r.unmatchedPeople)} from the backup, so what they owned was restored as joint.`
          : "");
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      input.value = "";
    }
  }

</script>

<section class="card">
  <h2>Move to another computer</h2>
  <p class="muted">A backup file holds your transactions, categories, rules, budgets, plan and documents. It opens in Golden on any computer. The file is not encrypted, so keep it somewhere private.</p>
  <div class="actions">
    <button type="button" onclick={backup}>Back up everything to a file</button>
    <label class="file">Restore from a backup file <input type="file" accept=".json" aria-label="Backup file" onchange={restore} /></label>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p role="status">{note}</p>{/if}
</section>

<style>
  section { margin-bottom: 16px; }
  h2 { margin: 0 0 8px; font-size: 15px; }
  .actions { display: flex; align-items: center; gap: 16px; padding: 6px 0 0; flex-wrap: wrap; }
  .file { display: flex; gap: 8px; align-items: center; }
  .muted { color: var(--muted); margin: 0; }
  .err { color: var(--bad); }
</style>
