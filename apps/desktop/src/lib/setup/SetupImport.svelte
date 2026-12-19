<script lang="ts">
  // Setup, stage 1: add your accounts, as in the onboarding mock. Connect your banks (a search and
  // a few common banks, which open Banks), drop statements for older history or banks that can't
  // connect, and a switch to watch the Downloads folder. Once anything is in, "Found so far" counts it.
  import { MONEY, track } from "../dataChanges.svelte";
  import {
    addWatchedFolder,
    downloadsFolder,
    fileDocument,
    getRecurring,
    importFile,
    listAccounts,
    removeWatchedFolder,
    watchedFolders,
    type AccountRow,
    type Invoke,
    type Recurring,
  } from "../api";
  import { recurringWindow, payRows } from "./setupData";

  let {
    invoke,
    onnavigate,
    count = $bindable(0),
  }: { invoke?: Invoke; onsettings?: () => void; onfamily?: () => void; onnavigate?: (page: string) => void; count?: number } = $props();

  const BANKS: [string, string][] = [
    ["Chase", "Bank"],
    ["Fidelity", "Investing"],
    ["American Express", "Card"],
    ["Vanguard", "Investing"],
  ];
  let find = $state("");
  let accounts = $state<AccountRow[]>([]);
  let rec = $state<Recurring[]>([]);
  let downloads = $state<string | null>(null);
  let watching = $state(false);
  let busy = $state(false);
  let dragging = $state(false);
  let note = $state("");
  let error = $state("");
  let picker = $state<HTMLInputElement | null>(null);

  $effect(() => {
    track(...MONEY);
    listAccounts(invoke)
      .then((a) => {
        accounts = Array.isArray(a) ? a : [];
        count = accounts.length;
      })
      .catch(() => (accounts = []));
    getRecurring(...recurringWindow(), invoke)
      .then((r) => (rec = Array.isArray(r) ? r : []))
      .catch(() => (rec = []));
  });
  $effect(() => {
    track("documents");
    Promise.all([downloadsFolder(invoke).catch(() => null), watchedFolders(invoke).catch(() => [])]).then(([d, w]) => {
      downloads = d;
      watching = !!d && (Array.isArray(w) ? w : []).some((f) => f.path === d && !f.paused);
    });
  });

  let loans = $derived(accounts.filter((a) => /loan|mortgage/i.test(a.kind)).length);
  let pay = $derived(payRows(rec).length);

  function readBytes(f: File): Promise<Uint8Array> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(new Uint8Array(r.result as ArrayBuffer));
      r.onerror = () => reject(new Error("Couldn't read that file."));
      r.readAsArrayBuffer(f);
    });
  }
  async function addFiles(files: File[]) {
    if (!files.length) return;
    busy = true;
    note = "";
    error = "";
    let filed = 0;
    const failed: string[] = [];
    for (const f of files) {
      try {
        const bytes = await readBytes(f);
        if (/\.csv$/i.test(f.name)) {
          await importFile(f.name, bytes, "Checking", "checking", invoke);
          filed += 1;
        } else {
          filed += (await fileDocument(f.name, bytes, invoke)).filter((d) => !d.duplicate).length;
        }
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        failed.push(/date column|amount column/.test(msg) ? `${f.name}: Golden needs to be shown its columns. Add it from Documents.` : `${f.name}: ${msg}`);
      }
    }
    note = filed ? `Read ${filed} ${filed === 1 ? "statement" : "statements"}.` : failed.length ? "" : "Already in Golden, so nothing was added.";
    error = failed.join(" ");
    busy = false;
  }
  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    addFiles(Array.from(e.dataTransfer?.files ?? []));
  }
  async function toggleWatch() {
    if (!downloads) return;
    error = "";
    try {
      if (watching) await removeWatchedFolder(downloads, invoke);
      else await addWatchedFolder(downloads, "copy", true, invoke);
      watching = !watching;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const connect = () => onnavigate?.("Banks");
</script>

{#if accounts.length}
  <div class="found" data-testid="found-so-far">
    <p class="k">Found so far</p>
    <div class="nums">
      <span><b>{accounts.length}</b>{accounts.length === 1 ? "account" : "accounts"}</span>
      <span><b>{pay}</b>{pay === 1 ? "paycheck" : "paychecks"}</span>
      <span><b>{loans}</b>{loans === 1 ? "loan" : "loans"} so far</span>
    </div>
  </div>
{/if}

<div class="banks">
  <div class="bh">
    <div>
      <h2>Connect your banks</h2>
      <p class="sub">Golden keeps connected accounts up to date by itself. About a minute per bank. New transactions arrive every day.</p>
    </div>
  </div>
  <label class="findl">Find your bank
    <input type="search" bind:value={find} placeholder="Chase, Fidelity, Amex..." aria-label="Find your bank" onkeydown={(e) => e.key === "Enter" && connect()} />
  </label>
  <div class="tiles">
    {#each BANKS as [name, kind] (name)}
      <button type="button" class="tile" onclick={connect} aria-label={`Connect ${name}`}><span>{name}</span><small>{kind}</small></button>
    {/each}
  </div>
</div>

<div class="pair">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="drop" class:dragging ondragover={(e) => { e.preventDefault(); dragging = true; }} ondragleave={() => (dragging = false)} ondrop={onDrop} data-testid="dropzone">
    <svg class="up" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15V4M7.5 8.5 12 4l4.5 4.5M5 14v5h14v-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
    <div class="dt">
      <b>Drop statements here</b>
      <span>For older history or a bank that won't connect. PDF, CSV, OFX or QFX, or a whole folder.</span>
    </div>
    <button type="button" class="plus" disabled={busy} onclick={() => picker?.click()} aria-label="Choose statement files">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /></svg>
    </button>
    <input bind:this={picker} class="hidden" type="file" multiple accept=".pdf,.csv,.ofx,.qfx,.jpg,.jpeg,.png,.heic,.heif" aria-label="Statement files" onchange={(e) => { const i = e.currentTarget; addFiles(Array.from(i.files ?? [])).then(() => (i.value = "")); }} />
  </div>
  <div class="watch">
    <div>
      <b>Watch my Downloads folder</b>
      <span>Picks up each statement you download, for accounts you don't connect. Turn it off any time in Settings.</span>
    </div>
    <button type="button" class="sw" role="switch" aria-checked={watching} aria-label="Watch my Downloads folder" disabled={!downloads} onclick={toggleWatch}><span></span></button>
  </div>
</div>
{#if busy}<p class="note" role="status">Reading your statements on this computer. Nothing is sent anywhere.</p>{/if}
{#if note}<p class="note" role="status">{note}</p>{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .found { padding: 2px 0 4px; }
  .k { margin: 0 0 8px; font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  .nums { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .nums span { display: flex; flex-direction: column; font-size: 13px; color: var(--body); }
  .nums b { font-size: 30px; line-height: 1.1; font-weight: 700; color: var(--ink); font-variant-numeric: tabular-nums; }
  .banks { display: flex; flex-direction: column; gap: 12px; }
  .bh { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  h2 { margin: 0; font-size: 18px; font-weight: 700; text-transform: none; letter-spacing: 0; color: var(--ink); }
  .sub { margin: 4px 0 0; font-size: 13px; color: var(--body); }
  .findl { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--body); }
  .findl input { height: 48px; font-size: 15px; border-radius: 12px; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
  .tile { width: 100%; box-sizing: border-box; display: flex; align-items: center; justify-content: space-between; gap: 8px; height: 48px; padding: 0 14px; border-radius: 12px; background: var(--raised); box-shadow: inset 0 0 0 1px var(--line); font-size: 14px; font-weight: 500; color: var(--ink); }
  .tile small { font-size: 12px; font-weight: 400; color: var(--muted); }
  .tile:hover { box-shadow: inset 0 0 0 1px var(--accent); }
  @container (max-width: 620px) { .tiles { grid-template-columns: repeat(2, minmax(0, 1fr)); } .pair { grid-template-columns: 1fr; } }
  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 8px; }
  .drop { display: flex; align-items: center; gap: 16px; padding: 22px; border-radius: 16px; border: 2px dashed color-mix(in srgb, var(--accent) 45%, var(--line)); background: color-mix(in srgb, var(--sunken) 50%, var(--raised)); }
  .drop.dragging { border-color: var(--accent); background: var(--accent-soft); }
  .up { width: 26px; height: 26px; flex: none; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  .dt { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 0; }
  .dt b, .watch b { font-size: 15px; color: var(--ink); }
  .dt span, .watch span { font-size: 13px; line-height: 1.5; color: var(--body); }
  .plus { flex: none; width: 50px; height: 50px; padding: 0; border-radius: 50%; display: grid; place-items: center; background: var(--raised); box-shadow: inset 0 0 0 1px var(--line); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  .plus svg { width: 20px; height: 20px; }
  .watch { display: flex; align-items: center; gap: 16px; padding: 22px; border-radius: 16px; background: var(--raised); box-shadow: inset 0 0 0 1px var(--line); }
  .watch > div { display: flex; flex-direction: column; gap: 4px; flex: 1; }
  .sw { position: relative; flex: none; width: 46px; height: 28px; padding: 0; border-radius: 999px; border: 0; background: var(--line); box-shadow: none; }
  .sw span { position: absolute; top: 3px; left: 3px; width: 22px; height: 22px; border-radius: 50%; background: var(--raised-2); box-shadow: 0 1px 2px rgba(0, 0, 0, .2); transition: transform .15s; }
  .sw[aria-checked="true"] { background: var(--ok); }
  .sw[aria-checked="true"] span { transform: translateX(18px); }
  .hidden { display: none; }
  .note { margin: 0; font-size: 13px; color: var(--body); }
  .err { margin: 0; color: var(--danger); font-size: 13px; }
  @media (prefers-reduced-motion: reduce) { .sw span { transition: none; } }
</style>
