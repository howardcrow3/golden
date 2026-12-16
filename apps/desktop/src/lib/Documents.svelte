<script lang="ts">
  // Documents: one place to bring statements, bills, tax forms and receipts into Golden (drop or
  // choose files, scan, take a photo, or let the Inbox and watched folders pick them up), see
  // what happened to each lately, and find everything already filed.
  import {
    fileDocument,
    filingLog,
    clearFilingLog,
    importFile,
    openScannerApp,
    scanInbox,
    vaultDelete,
    vaultExport,
    vaultList,
    vaultReadAgain,
    watchedFolders,
    inboxFolder,
    type FiledDoc,
    type FilingEntry,
    type ImportReport,
    type Invoke,
    type VaultDoc,
    type WatchedFolder,
  } from "./api";
  import { formatCents } from "./money";
  import CameraScan from "./CameraScan.svelte";
  import Logo from "./Logo.svelte";
  import ScannerScan from "./ScannerScan.svelte";
  import ColumnMapper from "./ColumnMapper.svelte";
  import ScannedBills from "./ScannedBills.svelte";
  import Receipts from "./Receipts.svelte";
  import ReceiptFolder from "./ReceiptFolder.svelte";
  import Paystub from "./Paystub.svelte";
  import SsaStatement from "./SsaStatement.svelte";
  import Withholding from "./Withholding.svelte";

  let { invoke, onsettings }: { invoke?: Invoke; onsettings?: () => void } = $props();

  // --- Adding ---
  let busy = $state(false);
  let note = $state("");
  let error = $state("");
  /** CSV files don't say which account they're from. */
  let account = $state("Checking");
  let kind = $state("checking");
  let mapping = $state<{ name: string; bytes: Uint8Array } | null>(null);
  /** Statements brought in this visit whose balance check or categories need a look. */
  let reports = $state<ImportReport[]>([]);
  let dragging = $state(false);
  let picker = $state<HTMLInputElement | undefined>(undefined);
  let bump = $state(0);

  // --- Where files come from on their own ---
  let inbox = $state<string | null>(null);
  let watched = $state<WatchedFolder[]>([]);

  // --- Recent and filed ---
  let recent = $state<FilingEntry[]>([]);
  let showAllRecent = $state(false);
  let docs = $state<VaultDoc[]>([]);
  let query = $state("");
  let version = $state(0);

  async function loadDocs() {
    try {
      docs = await vaultList(query, invoke);
      version += 1;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function loadRecent() {
    recent = await filingLog(invoke).catch(() => recent);
  }
  async function refresh() {
    await Promise.all([loadDocs(), loadRecent()]);
  }
  $effect(() => {
    refresh();
    inboxFolder(invoke).then((p) => (inbox = p)).catch(() => (inbox = null));
    watchedFolders(invoke).then((w) => (watched = w)).catch(() => (watched = []));
    // The Inbox and watched folders file things in the background; keep Recent current.
    const t = setInterval(loadRecent, 30_000);
    return () => clearInterval(t);
  });

  function readBytes(f: File): Promise<Uint8Array> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(new Uint8Array(r.result as ArrayBuffer));
      r.onerror = () => reject(new Error("Couldn't read that file."));
      r.readAsArrayBuffer(f);
    });
  }

  function keep(r: ImportReport | null | undefined) {
    if (r && (r.reconciled != null || r.uncategorized > 0)) reports = [...reports, r];
  }

  async function addFiles(files: File[]) {
    if (files.length === 0) return;
    busy = true;
    note = "";
    error = "";
    let filed = 0;
    const failed: string[] = [];
    for (const f of files) {
      try {
        const bytes = await readBytes(f);
        if (/\.csv$/i.test(f.name)) {
          try {
            keep(await importFile(f.name, bytes, account, kind, invoke));
            filed += 1;
          } catch (err) {
            const msg = err instanceof Error ? err.message : String(err);
            if (/date column|amount column/.test(msg)) mapping = { name: f.name, bytes };
            else throw err;
          }
        } else {
          const done: FiledDoc[] = await fileDocument(f.name, bytes, invoke);
          filed += done.filter((d) => !d.duplicate).length;
          done.forEach((d) => keep(d.imported));
        }
      } catch (err) {
        failed.push(`${f.name}: ${err instanceof Error ? err.message : String(err)}`);
      }
    }
    if (filed > 0) note = `Filed ${filed} ${filed === 1 ? "document" : "documents"}. See Recent below.`;
    else if (failed.length === 0 && !mapping) note = "Already filed, so nothing was added.";
    if (failed.length) error = failed.join(" ");
    busy = false;
    await refresh();
  }

  function onPick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    addFiles(Array.from(input.files ?? [])).then(() => (input.value = ""));
  }
  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    addFiles(Array.from(e.dataTransfer?.files ?? []));
  }

  async function checkInbox() {
    busy = true;
    note = "";
    error = "";
    try {
      const r = await scanInbox(invoke);
      if (!r) error = "Golden can't file documents right now (no Golden folder, or editing is locked).";
      else if (r.filed.length === 0 && r.failed.length === 0) note = "Nothing new in the Inbox.";
      else {
        r.filed.forEach((d) => keep(d.imported));
        note = `Filed ${r.filed.length} from the Inbox${r.failed.length ? `; ${r.failed.length} couldn't be filed` : ""}.${r.more ? " More are waiting; they'll be filed in a moment." : ""}`;
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    busy = false;
    await refresh();
  }

  async function act(fn: () => Promise<unknown>, done: (r: unknown) => string) {
    note = "";
    error = "";
    try {
      note = done(await fn());
      await loadDocs();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const nameOf = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;
  let sources = $derived([
    ...(inbox ? ["Inbox"] : []),
    ...watched.map((w) => `${nameOf(w.path)}${w.paused ? " (paused)" : ""}`),
  ]);

  function result(e: FilingEntry): string {
    if (e.error) return `Couldn't be filed: ${e.error}`;
    if (e.duplicate) return "Already filed, so nothing was added.";
    const parts = [e.filedAs ? `Filed as ${e.filedAs}` : `Kept in the vault as ${e.name || e.original}`];
    if (e.account) {
      parts.push(
        e.added === 0
          ? `no new transactions${e.already ? ` (${e.already} already in Golden)` : ""}`
          : `${e.added} new ${e.added === 1 ? "transaction" : "transactions"} in ${e.account}${e.already ? `, ${e.already} already in Golden` : ""}`,
      );
    }
    return parts.join(" · ");
  }
  let shownRecent = $derived(showAllRecent ? recent : recent.slice(0, 8));

  const size = (n: number) => (n >= 1_048_576 ? `${(n / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);
</script>

<h1>Documents</h1>
<p class="sub">Statements, bills, tax forms, paystubs and receipts. However they arrive, Golden names each one by company and date, files it in your Golden folder, keeps a copy in its encrypted vault and brings in its figures, with one duplicate check so nothing counts twice. Everything stays on this computer.</p>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<section
  class="card add"
  class:dragging
  aria-label="Add"
  ondragover={(e) => { e.preventDefault(); dragging = true; }}
  ondragleave={() => (dragging = false)}
  ondrop={onDrop}
  data-testid="dropzone"
>
  <div class="drop">
    <b>Drop files here</b>
    <span class="muted">PDF, photos, OFX, QFX or CSV. A whole stack scanned in one PDF is cut into one document each.</span>
    <button type="button" class="primary" onclick={() => picker?.click()} disabled={busy}>Choose files…</button>
    <input bind:this={picker} class="hidden" type="file" multiple accept=".pdf,.csv,.ofx,.qfx,.jpg,.jpeg,.png,.heic,.heif,.tif,.tiff,.txt" aria-label="Document files" onchange={onPick} disabled={busy} />
  </div>
  <div class="row">
    <ScannerScan
      {invoke}
      onfiled={(d, stopped) => {
        d.forEach((x) => keep(x.imported));
        error = "";
        note = stopped ? `${stopped} The pages before it were filed; scan the rest when it's clear.` : d.length === 0 ? "Nothing was filed." : `Filed ${d.length} from the scanner.`;
        refresh();
      }}
    />
    <CameraScan {invoke} onfiled={(d) => { d.forEach((x) => keep(x.imported)); note = `Filed ${d.length} from the camera.`; refresh(); }} />
    <button type="button" onclick={() => act(() => openScannerApp(invoke), () => "")}>Open scanner app</button>
    <button type="button" onclick={checkInbox} disabled={busy}>Check Inbox now</button>
  </div>
  <p class="muted small" data-testid="sources">
    {#if sources.length}Also filed on their own from {sources.join(", ")}.{:else}Golden can also pick up downloads by itself.{/if}
    {#if onsettings}<button type="button" class="link" onclick={onsettings}>{watched.length ? "Folder settings" : "Watch your Downloads folder"}</button>{/if}
  </p>
  <details class="csv">
    <summary>CSV files go to account {account}</summary>
    <div class="row">
      <label>Account name <input bind:value={account} aria-label="Account name" /></label>
      <label>Type
        <select bind:value={kind} aria-label="Account type">
          <option value="checking">Checking</option>
          <option value="savings">Savings</option>
          <option value="credit">Credit card</option>
          <option value="investment">Investment</option>
          <option value="retirement">Retirement</option>
          <option value="loan">Loan</option>
        </select>
      </label>
    </div>
    <p class="muted small">OFX, QFX and PDF statements say which account they're from; CSV files don't.</p>
  </details>
</section>

{#if busy}<p class="muted" role="status">Reading and filing…</p>{/if}
{#if note}<p class="tb-notice ok" role="status" data-testid="add-note">{note}</p>{/if}
{#if error}<p class="tb-notice danger" role="alert">{error}</p>{/if}
{#if mapping}
  <ColumnMapper name={mapping.name} bytes={mapping.bytes} {account} {kind} {invoke} ondone={(r) => { keep(r); mapping = null; refresh(); }} oncancel={() => (mapping = null)} />
{/if}

{#each reports as r}
  <section class="card report" data-testid="report">
    <b>{r.account}</b>: {r.added} added, {r.skippedDuplicates} already imported (net {formatCents(r.totalCents)}){#if r.uncategorized > 0}; {r.uncategorized} need a category{/if}.
    {#if r.reconciled === true}
      <span class="ok" data-testid="recon">Balance matches the statement ({formatCents(r.statementBalanceCents ?? 0)}).</span>
    {:else if r.reconciled === false}
      <span class="warn" data-testid="recon" role="status">
        The statement says {formatCents(r.statementBalanceCents ?? 0)} but Golden has {formatCents(r.balanceAfterCents ?? 0)}
        (off by {formatCents(r.differenceCents ?? 0)}). If this is the account's first statement, set its opening balance to fix it; otherwise a statement may be missing.
      </span>
    {/if}
  </section>
{/each}

<section class="block" aria-label="Recent">
  <div class="bar">
    <h2>Recent</h2>
    {#if recent.length}<button type="button" class="link" onclick={() => clearFilingLog(invoke).then(loadRecent)}>Clear</button>{/if}
  </div>
  {#if recent.length === 0}
    <p class="muted" data-testid="recent-empty">Nothing filed yet. Add a statement or a bill above.</p>
  {:else}
    <ul class="list">
      {#each shownRecent as e}
        <li data-testid="recent-row" class:failed={!!e.error}>
          <div class="line1">
            <strong>{e.error ? e.original : e.name || e.original}</strong>
            <span class="tb-badge">{e.source}</span>
            {#if e.kind}<span class="meta">{e.kind}</span>{/if}
            <span class="meta right">{e.at}</span>
          </div>
          <p class="meta">{result(e)}</p>
          {#if e.note}<p class="meta">{e.note}</p>{/if}
        </li>
      {/each}
    </ul>
    {#if recent.length > 8}
      <button type="button" class="link" onclick={() => (showAllRecent = !showAllRecent)}>{showAllRecent ? "Show fewer" : `Show all ${recent.length}`}</button>
    {/if}
  {/if}
</section>

<section class="block" aria-label="Documents">
  <div class="bar">
    <h2>Filed documents</h2>
    <input class="search" bind:value={query} oninput={loadDocs} aria-label="Search documents" placeholder="Search names, types or words inside" />
  </div>
  {#if docs.some((d) => d.hasText === false)}
    <button
      type="button"
      data-testid="read-again"
      disabled={busy}
      onclick={() =>
        act(
          () => vaultReadAgain(invoke),
          (n) => (n === 0 ? "Still no text could be read in those files." : `Read ${n} more ${n === 1 ? "document" : "documents"}.`),
        )}>Try reading unread files again</button
    >
  {/if}
  {#if docs.length === 0}
    <p class="muted" data-testid="docs-empty">{query ? "Nothing matches." : "No documents yet."}</p>
  {:else}
    <ul class="list">
      {#each docs as d (d.id)}
        <li data-testid="doc-row">
          <div class="line1">
            <Logo name={d.name} size={24} /><strong>{d.name}</strong>
            <span class="meta">{d.kind}{d.year ? ` ${d.year}` : ""} · {size(d.size)} · added {d.added}</span>
            <span class="right">
              <button type="button" onclick={() => act(() => vaultExport(d.id, invoke), (p) => `Copied to ${p}`)}>Save a copy</button>
              <button type="button" aria-label={`Delete ${d.name}`} onclick={() => act(() => vaultDelete(d.id, invoke), () => `Deleted ${d.name}.`)}>Delete</button>
            </span>
          </div>
          {#if d.hasText === false}
            <p class="meta" data-testid="doc-unread">Couldn't read any text in this file. It's kept as is, but search won't find words inside it.</p>
          {/if}
          {#if d.fields.length > 0}
            <p class="meta">{d.fields.map((f) => `${f.label}: ${formatCents(f.cents)}`).join(" · ")}</p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<details class="more">
  <summary>Bills and receipts</summary>
  <ScannedBills {invoke} {version} />
  <Receipts {invoke} {version} />
  <ReceiptFolder {invoke} onchange={loadDocs} />
</details>
<details class="more">
  <summary>Paystubs, Social Security and withholding</summary>
  <Paystub {invoke} onapplied={() => bump++} />
  <SsaStatement {invoke} />
  {#key bump}<Withholding {invoke} />{/key}
</details>

<style>
  .sub { color: var(--muted); margin: 0 0 16px; max-width: 760px; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; margin: 6px 0 0; }
  .add { display: grid; gap: 10px; margin-bottom: 12px; }
  .drop { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 16px; border: 1px dashed var(--control); border-radius: var(--r-md); }
  .dragging .drop { border-color: var(--accent); background: var(--accent-soft); }
  .drop .muted { flex: 1; min-width: 200px; font-size: 12.5px; }
  .hidden { display: none; }
  .row { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
  .row :global(button) { margin: 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .csv summary { cursor: pointer; font-size: 12px; color: var(--muted); }
  .csv .row { margin-top: 8px; }
  .link { background: none; border: 0; padding: 0 4px; color: inherit; text-decoration: underline; cursor: pointer; }
  .report { margin-bottom: 8px; }
  .ok { color: var(--ok); }
  .warn { color: var(--ink); border-left: 3px solid var(--accent); padding-left: 6px; }
  .block { margin: 20px 0; }
  .bar { display: flex; align-items: center; gap: 12px; justify-content: space-between; margin-bottom: 6px; }
  h2 { margin: 0; font-size: 15px; }
  .search { width: min(320px, 50%); }
  .list { list-style: none; padding: 0; margin: 0; border-top: 1px solid var(--line); }
  .list li { padding: 8px 0; border-bottom: 1px solid var(--line); }
  .line1 { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .right { margin-left: auto; display: flex; gap: 6px; }
  .meta { color: var(--muted); font-size: 12px; margin: 2px 0 0; }
  li.failed strong { color: var(--danger); }
  .more { margin: 12px 0; border-top: 1px solid var(--line); padding-top: 10px; }
  .more summary { cursor: pointer; font-weight: 600; margin-bottom: 8px; }
</style>
