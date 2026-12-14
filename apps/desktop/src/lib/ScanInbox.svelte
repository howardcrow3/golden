<script lang="ts">
  import {
    fileDocument,
    inboxFolder,
    libraryFolder,
    openGoldenFolder,
    openScannerApp,
    scanInbox,
    setLibraryFolder,
    type FiledDoc,
    type Invoke,
  } from "./api";
  import CameraScan from "./CameraScan.svelte";
  import ScannerScan from "./ScannerScan.svelte";

  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let golden = $state<string | null>(null);
  let inbox = $state<string | null>(null);
  let results = $state<FiledDoc[]>([]);
  let failed = $state<[string, string][]>([]);
  let note = $state("");
  let error = $state("");
  let busy = $state(false);
  let editing = $state(false);
  let draft = $state("");

  async function loadFolders() {
    try {
      golden = await libraryFolder(invoke);
      inbox = await inboxFolder(invoke);
    } catch {
      golden = null;
      inbox = null;
    }
  }
  $effect(() => {
    loadFolders();
  });

  function readBytes(f: File): Promise<Uint8Array> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(new Uint8Array(r.result as ArrayBuffer));
      r.onerror = () => reject(new Error("Couldn't read that file."));
      r.readAsArrayBuffer(f);
    });
  }

  function start() {
    busy = true;
    note = "";
    error = "";
    results = [];
    failed = [];
  }

  async function onFiles(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = Array.from(input.files ?? []);
    if (files.length === 0) return;
    start();
    for (const f of files) {
      try {
        results = [...results, ...(await fileDocument(f.name, await readBytes(f), invoke))];
      } catch (err) {
        failed = [...failed, [f.name, err instanceof Error ? err.message : String(err)]];
      }
    }
    input.value = "";
    busy = false;
    onchange?.();
  }

  async function checkInbox() {
    start();
    try {
      const r = await scanInbox(invoke);
      if (!r) {
        error = "Golden can't file documents right now (no Golden folder, or editing is locked).";
      } else {
        results = r.filed;
        failed = r.failed;
        if (r.filed.length === 0 && r.failed.length === 0) note = "Nothing new in the Inbox.";
        if (r.more) note = "More files are waiting; they'll be filed in a moment.";
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    busy = false;
    onchange?.();
  }

  async function act(fn: () => Promise<unknown>) {
    error = "";
    try {
      await fn();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function saveFolder(path: string) {
    error = "";
    try {
      golden = await setLibraryFolder(path, invoke);
      inbox = await inboxFolder(invoke);
      editing = false;
      note = path.trim() ? "New documents will be filed here. Files already filed stay where they are." : "Back to the Golden folder in Documents.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function summary(d: FiledDoc): string {
    if (d.duplicate) return "Already filed, so nothing was added.";
    const parts: string[] = [];
    if (d.filedAs) parts.push(`Filed as ${d.filedAs}`);
    else parts.push(`Kept in the vault as ${d.name}`);
    const r = d.imported;
    if (r) {
      parts.push(
        r.added === 0
          ? `no new transactions (${r.skippedDuplicates} already in Golden)`
          : `${r.added} new ${r.added === 1 ? "transaction" : "transactions"} in ${r.account}${r.skippedDuplicates ? `, ${r.skippedDuplicates} already in Golden` : ""}`,
      );
    }
    return parts.join(" · ");
  }
</script>

<section class="scan" aria-label="Scan and file">
  <h3>Scan and file</h3>
  <p class="hint">
    Scan bills and statements (a whole stack in one pass is fine: Golden cuts it into one document per bill or statement), or add files you downloaded. Golden names each one with the company and the statement date, files it in your Golden folder, keeps a copy in the vault and brings its figures in.
    Statements add their transactions through the same duplicate check as bank links and downloads, and bills are matched to the payment that settled them, so nothing is counted twice. Everything stays on this computer.
  </p>
  <ScannerScan
    {invoke}
    onfiled={(d, stopped) => {
      results = d;
      failed = [];
      error = "";
      note = stopped ? `${stopped} The pages before it were filed; scan the rest when it's clear.` : d.length === 0 ? "Nothing was filed." : "";
      onchange?.();
    }}
  />
  <div class="row">
    <label class="pick">Add scanned or downloaded files <input type="file" multiple aria-label="Scanned or downloaded files" onchange={onFiles} disabled={busy} /></label>
    <CameraScan {invoke} onfiled={(d) => { results = d; failed = []; onchange?.(); }} />
    <button type="button" onclick={() => act(() => openScannerApp(invoke))}>Open scanner app</button>
    {#if inbox}<button type="button" onclick={() => act(() => openGoldenFolder("inbox", invoke))}>Open Inbox folder</button>{/if}
    <button type="button" onclick={checkInbox} disabled={busy}>Check Inbox now</button>
  </div>
  {#if inbox}
    <p class="hint" data-testid="inbox-path">
      Have your scanner or phone app save into <strong>{inbox}</strong>, or drop downloads there. Golden checks it every 30 seconds while open.
    </p>
  {/if}
  {#if golden}
    <p class="hint">
      Golden folder: <span data-testid="golden-path">{golden}</span>
      <button type="button" class="link" onclick={() => act(() => openGoldenFolder("root", invoke))}>Show</button>
      <button type="button" class="link" onclick={() => { draft = golden ?? ""; editing = true; }}>Change</button>
    </p>
    {#if editing}
      <div class="row">
        <label>Golden folder (full path) <input bind:value={draft} aria-label="Golden folder location" /></label>
        <button type="button" onclick={() => saveFolder(draft)}>Use this folder</button>
        <button type="button" onclick={() => saveFolder("")}>Use the default</button>
        <button type="button" onclick={() => (editing = false)}>Cancel</button>
      </div>
    {/if}
  {/if}
  {#if busy}<p class="hint" role="status">Reading and filing…</p>{/if}
  {#if note}<p class="ok" role="status">{note}</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if results.length || failed.length}
    <ul data-testid="filed-list">
      {#each results as d}
        <li data-testid="filed-row">
          <strong>{d.duplicate ? d.original : d.name}</strong>
          <span class="meta">{d.kind}{d.pages ? ` · ${d.pages} of ${d.original.replace(/ part \d+\.pdf$/, "")}` : ""}</span>
          <p class="hint">{summary(d)}</p>
          {#if d.note}<p class="hint">{d.note}</p>{/if}
        </li>
      {/each}
      {#each failed as [name, why]}
        <li data-testid="failed-row">
          <strong>{name}</strong>
          <p class="err">{why}</p>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .scan { padding: 12px 0; border-bottom: 1px solid var(--line); margin-bottom: 12px; }
  h3 { margin: 0 0 6px; }
  .hint { color: var(--muted); font-size: 13px; }
  .row { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-end; margin: 8px 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  ul { list-style: none; padding: 0; }
  li { padding: 6px 0; border-bottom: 1px solid var(--line); }
  .meta { color: var(--muted); font-size: 12px; margin-left: 8px; }
  .link { background: none; border: 0; color: var(--accent); cursor: pointer; padding: 0 4px; }
  .err { color: var(--danger); }
</style>
