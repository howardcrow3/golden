<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import StatementCorrections from "./StatementCorrections.svelte";
  // Settings, Folders: where Golden files documents (the Golden folder and its Inbox), and the
  // folders it watches, such as Downloads. Each watched folder can copy or move what it files,
  // pick up only statements and bills or everything, and be paused.
  import {
    addWatchedFolder,
    chooseFolder,
    downloadsFolder,
    inboxFolder,
    inTauri,
    libraryFolder,
    openGoldenFolder,
    removeWatchedFolder,
    scanWatchedFolders,
    setLibraryFolder,
    updateWatchedFolder,
    watchedFolders,
    type Invoke,
    type WatchedFolder,
  } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let golden = $state<string | null>(null);
  let inbox = $state<string | null>(null);
  let folders = $state<WatchedFolder[]>([]);
  let downloads = $state<string | null>(null);
  let loaded = $state(false);
  let error = $state("");
  let note = $state("");
  let busy = $state(false);
  /** Typed path, for when there's no folder picker (or the person prefers typing). */
  let typed = $state("");
  let editingGolden = $state(false);
  let goldenDraft = $state("");
  let canPick = $derived(!!invoke || inTauri());

  async function load() {
    try {
      [golden, inbox, folders, downloads] = await Promise.all([
        libraryFolder(invoke).catch(() => null),
        inboxFolder(invoke).catch(() => null),
        watchedFolders(invoke),
        downloadsFolder(invoke).catch(() => null),
      ]);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    loaded = true;
  }
  $effect(() => {
    track("documents");
    load();
  });

  async function run(fn: () => Promise<unknown>, done?: string) {
    error = "";
    note = "";
    try {
      await fn();
      if (done) note = done;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const nameOf = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;
  const same = (a: string, b: string) => a.replace(/[\\/]+$/, "").toLowerCase() === b.replace(/[\\/]+$/, "").toLowerCase();
  let suggestDownloads = $derived(!!downloads && !folders.some((f) => same(f.path, downloads!)));

  async function add(path: string) {
    if (!path.trim()) return;
    busy = true;
    await run(async () => {
      folders = await addWatchedFolder(path.trim(), "copy", true, invoke);
      typed = "";
    }, `Watching ${nameOf(path.trim())}. Statements and bills saved there are filed and imported.`);
    busy = false;
  }
  async function pick() {
    await run(async () => {
      const p = await chooseFolder("watch", invoke);
      if (p) await add(p);
    });
  }
  async function change(f: WatchedFolder, patch: Partial<WatchedFolder>) {
    await run(async () => {
      folders = await updateWatchedFolder({ ...f, ...patch }, invoke);
    });
  }
  async function remove(f: WatchedFolder) {
    await run(async () => {
      folders = await removeWatchedFolder(f.path, invoke);
    }, `Stopped watching ${nameOf(f.path)}. What was filed from it stays filed.`);
  }
  async function checkNow() {
    busy = true;
    await run(async () => {
      const scans = await scanWatchedFolders(invoke);
      const filed = scans.reduce((n, s) => n + s.filed.filter((d) => !d.duplicate).length, 0);
      const failed = scans.reduce((n, s) => n + s.failed.length, 0);
      folders = await watchedFolders(invoke);
      note =
        filed === 0 && failed === 0
          ? "Nothing new in your watched folders."
          : `Filed ${filed} ${filed === 1 ? "document" : "documents"}${failed ? `; ${failed} couldn't be filed` : ""}. See Recent on the Documents page.`;
    });
    busy = false;
  }

  async function saveGolden(path: string) {
    await run(async () => {
      golden = await setLibraryFolder(path, invoke);
      inbox = await inboxFolder(invoke).catch(() => null);
      editingGolden = false;
    }, path.trim() ? "New documents will be filed here. Files already filed stay where they are." : "Back to the Golden folder in Documents.");
  }
  async function pickGolden() {
    await run(async () => {
      const p = await chooseFolder("golden", invoke);
      if (p) await saveGolden(p);
    });
  }
</script>

<h1>Folders</h1>
{#if error}<p class="tb-notice danger" role="alert">{error}</p>{/if}
{#if note}<p class="tb-notice ok" role="status" data-testid="folders-note">{note}</p>{/if}

<section class="card" aria-label="Watched folders">
  <h2>Watched folders</h2>
  <p class="muted">
    Golden looks in these folders every minute while it's open and files new statements, bills, tax forms, paystubs and receipts, then brings in their figures. Everything goes through the same duplicate check as the Inbox and your bank links, so nothing is counted twice. Each file is looked at once.
  </p>

  {#if suggestDownloads}
    <div class="suggest" data-testid="suggest-downloads">
      <span>Most statements land in <b>Downloads</b>. Watch it?</span>
      <button type="button" class="primary" disabled={busy} onclick={() => add(downloads!)}>Watch Downloads</button>
    </div>
  {/if}

  {#if folders.length === 0 && loaded}
    <p class="muted" data-testid="no-watched">No folders watched yet.</p>
  {/if}
  <ul class="watched">
    {#each folders as f (f.path)}
      <li data-testid="watched-row" class:paused={f.paused}>
        <div class="head">
          <b>{nameOf(f.path)}</b>
          {#if f.paused}<span class="tb-badge" data-testid="paused-badge">Paused</span>{:else}<span class="tb-badge ok">Watching</span>{/if}
          <span class="muted small">{f.lastScan ? `Last looked ${f.lastScan}${f.lastFiled ? `, filed ${f.lastFiled}` : ""}` : "Not looked at yet"}</span>
        </div>
        <p class="path">{f.path}</p>
        <div class="opts">
          <div class="tb-seg" role="group" aria-label={`When filing from ${nameOf(f.path)}`}>
            <button type="button" aria-pressed={f.mode === "copy"} onclick={() => change(f, { mode: "copy" })}>Copy</button>
            <button type="button" aria-pressed={f.mode === "move"} onclick={() => change(f, { mode: "move" })}>Move</button>
          </div>
          <span class="muted small">{f.mode === "copy" ? "The original stays here too." : "Taken out of this folder once it's filed."}</span>
        </div>
        <label class="check">
          <input type="checkbox" checked={f.onlyFinancial} onchange={(e) => change(f, { onlyFinancial: (e.currentTarget as HTMLInputElement).checked })} aria-label={`Only statements and bills from ${nameOf(f.path)}`} />
          Only statements, bills and other financial papers
        </label>
        {#if !f.onlyFinancial}<p class="muted small">Every PDF and picture here is kept in the vault and filed under Other.</p>{/if}
        <label class="check">
          CSV files go to account
          <input class="acct" value={f.account} placeholder="leave CSV files alone" onchange={(e) => change(f, { account: (e.currentTarget as HTMLInputElement).value })} aria-label={`CSV account for ${nameOf(f.path)}`} />
        </label>
        <div class="actions">
          <button type="button" onclick={() => change(f, { paused: !f.paused })}>{f.paused ? "Resume" : "Pause"}</button>
          <button type="button" onclick={() => remove(f)} aria-label={`Stop watching ${nameOf(f.path)}`}>Stop watching</button>
        </div>
      </li>
    {/each}
  </ul>

  <div class="actions">
    {#if canPick}<button type="button" onclick={pick} disabled={busy} data-testid="add-watched">Add a folder…</button>{/if}
    <input class="grow" bind:value={typed} aria-label="Folder to watch" placeholder="or type a folder path" />
    <button type="button" onclick={() => add(typed)} disabled={busy || !typed.trim()}>Watch</button>
  </div>
  {#if folders.length}
    <div class="actions"><button type="button" onclick={checkNow} disabled={busy} data-testid="check-watched">{busy ? "Looking…" : "Check folders now"}</button></div>
  {/if}
</section>

<section class="card">
  <h2>Golden folder</h2>
  <p class="muted">Golden names each statement, bill and tax form by company and date and files it here, in Statements, Bills, Receipts, Paystubs and Tax folders by year.</p>
  {#if golden}
    <p class="path" data-testid="golden-path">{golden}</p>
    <div class="actions">
      <button type="button" onclick={() => run(() => openGoldenFolder("root", invoke))}>Show in folder</button>
      {#if canPick}<button type="button" onclick={pickGolden} data-testid="golden-choose">Choose folder…</button>{/if}
      <button type="button" class="link" onclick={() => { goldenDraft = golden ?? ""; editingGolden = !editingGolden; }}>Type a path</button>
    </div>
    {#if editingGolden}
      <div class="actions">
        <input class="grow" bind:value={goldenDraft} aria-label="Golden folder location" />
        <button type="button" onclick={() => saveGolden(goldenDraft)}>Use this folder</button>
        <button type="button" onclick={() => saveGolden("")}>Use the default</button>
      </div>
    {/if}
  {:else if loaded}
    <p class="muted">No Golden folder yet. Documents are still kept in Golden's encrypted vault.</p>
  {/if}
  {#if inbox}
    <h3>Inbox</h3>
    <p class="muted">Have your scanner or phone app save into the Inbox. Golden checks it every 30 seconds while open, and each file leaves the Inbox once it's filed.</p>
    <p class="path" data-testid="inbox-path">{inbox}</p>
    <div class="actions"><button type="button" onclick={() => run(() => openGoldenFolder("inbox", invoke))}>Show Inbox</button></div>
  {/if}
</section>

<StatementCorrections {invoke} />

<style>
  section { margin-bottom: 16px; }
  h2 { margin: 0 0 8px; font-size: 15px; }
  h3 { margin: 14px 0 4px; font-size: 13px; }
  .muted { color: var(--muted); margin: 0 0 8px; }
  .small { font-size: 12px; margin: 0; }
  .path { font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; margin: 0 0 6px; }
  .actions { display: flex; align-items: center; gap: 10px; padding: 8px 0 0; flex-wrap: wrap; }
  .grow { flex: 1; min-width: 200px; }
  .link { background: none; border: 0; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; }
  .suggest { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 12px; margin: 0 0 10px; border: 1px solid var(--accent); background: var(--accent-soft); border-radius: var(--r-sm); }
  .watched { list-style: none; padding: 0; margin: 0; }
  .watched li { padding: 12px 0; border-bottom: 1px solid var(--line); display: grid; gap: 6px; }
  .watched li.paused { opacity: 0.75; }
  .head { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .opts { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .acct { width: 200px; height: 26px; border: 1px solid var(--control); border-radius: var(--r-sm); padding: 0 8px; background: var(--surface); }
</style>
