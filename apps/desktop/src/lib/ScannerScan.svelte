<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { listScanners, scannerChoice, scanWithScanner, type FiledDoc, type Invoke, type ScanOptions, type Scanner } from "./api";

  let {
    invoke,
    onfiled,
  }: {
    invoke?: Invoke;
    /** Called with what was filed, and why the scanner stopped early when it did. */
    onfiled?: (d: FiledDoc[], stopped: string | null) => void;
  } = $props();

  let scanners = $state<Scanner[]>([]);
  let chosen = $state("");
  let source = $state<ScanOptions["source"]>("auto");
  let duplex = $state(false);
  let color = $state(true);
  let looking = $state(false);
  let looked = $state(false);
  let scanning = $state(false);
  let error = $state("");

  const current = $derived(scanners.find((s) => s.id === chosen) ?? null);
  const usingFeeder = $derived(!!current && (source === "feeder" || (source === "auto" && (current.feeder || !current.glass))));

  async function remembered() {
    try {
      const last = await scannerChoice(invoke);
      if (last?.scanner && !scanners.some((s) => s.id === last.scanner.id)) {
        scanners = [last.scanner, ...scanners];
        chosen = last.scanner.id;
        source = last.options?.source ?? "auto";
        duplex = !!last.options?.duplex;
        color = last.options?.color ?? true;
      }
    } catch {
      /* nothing remembered */
    }
  }
  $effect(() => {
    track("settings");
    remembered();
  });

  async function find() {
    looking = true;
    error = "";
    try {
      const found = await listScanners(invoke);
      const keep = scanners.filter((s) => s.id === chosen && !found.some((f) => f.id === s.id));
      scanners = [...keep, ...found];
      if (!scanners.some((s) => s.id === chosen)) chosen = scanners[0]?.id ?? "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    looked = true;
    looking = false;
  }

  const two = (n: number) => String(n).padStart(2, "0");
  function stamp(d = new Date()) {
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}${two(d.getMinutes())}`;
  }

  async function scan() {
    if (!current) return;
    scanning = true;
    error = "";
    try {
      const options: ScanOptions = { source, duplex: duplex && usingFeeder, color, dpi: 300 };
      const r = await scanWithScanner($state.snapshot(current), options, stamp(), invoke);
      onfiled?.(r.filed, r.stopped);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    scanning = false;
  }
</script>

<div class="scanner" aria-label="Scan from a scanner">
  {#if scanners.length}
    <label>
      Scanner
      <select bind:value={chosen} aria-label="Scanner" disabled={scanning}>
        {#each scanners as s}
          <option value={s.id}>{s.name} ({s.connection})</option>
        {/each}
      </select>
    </label>
    {#if current && current.feeder && current.glass}
      <label>
        Paper in
        <select bind:value={source} aria-label="Paper in" disabled={scanning}>
          <option value="auto">Feeder</option>
          <option value="glass">Glass</option>
        </select>
      </label>
    {/if}
    {#if current?.duplex && usingFeeder}
      <label class="check"><input type="checkbox" bind:checked={duplex} disabled={scanning} /> Both sides</label>
    {/if}
    <label class="check"><input type="checkbox" bind:checked={color} disabled={scanning} /> Colour</label>
    <button type="button" class="primary" onclick={scan} disabled={scanning || !current}>{scanning ? "Scanning…" : "Scan"}</button>
  {/if}
  <button type="button" onclick={find} disabled={looking || scanning}>{looking ? "Looking for scanners…" : scanners.length ? "Find scanners again" : "Find scanners"}</button>
</div>
{#if scanning}
  <p class="hint" role="status">
    {usingFeeder ? "Scanning the whole stack. Golden cuts it into one document per bill or statement when it's done." : "Scanning the page on the glass."}
  </p>
{/if}
{#if looked && !looking && scanners.length === 0}
  <p class="hint" data-testid="no-scanners">
    No scanners found. Check the scanner is on, and either plugged into this computer or on the same Wi-Fi or network. Scanners that come with their own app (such as ScanSnap) can save into the Inbox folder instead.
  </p>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .scanner { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-end; margin: 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  label.check { flex-direction: row; align-items: center; }
  .hint { color: var(--muted); font-size: 13px; }
  .err { color: var(--danger); }
</style>
