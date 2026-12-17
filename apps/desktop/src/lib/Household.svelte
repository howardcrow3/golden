<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import {
    acceptHouseholdPartner,
    listAccounts,
    chooseHouseholdFolder,
    householdConflicts,
    householdPending,
    householdStatus,
    householdSyncNow,
    joinHousehold,
    leaveHousehold,
    removeHouseholdPartner,
    newHouseholdInvite,
    setAccountVisibility,
    settleHouseholdConflict,
    startHousehold,
    type AccountRow,
    type HouseholdConflict,
    type HouseholdInvite,
    type HouseholdPending,
    type HouseholdStatus,
    type Invoke,
    type Visibility,
  } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();

  let status = $state<HouseholdStatus | null>(null);
  let pending = $state<HouseholdPending[]>([]);
  let conflicts = $state<HouseholdConflict[]>([]);
  let accts = $state<AccountRow[]>([]);
  let invite = $state<HouseholdInvite | null>(null);
  let joinedPhrase = $state("");
  let mode = $state<"" | "start" | "join">("");
  let folder = $state("");
  let code = $state("");
  let note = $state("");
  let error = $state("");
  let busy = $state(false);

  const LEVELS: { value: Visibility; label: string }[] = [
    { value: "shared", label: "Shared" },
    { value: "balance", label: "Balance only" },
    { value: "private", label: "Private" },
  ];

  async function load() {
    try {
      status = await householdStatus(invoke);
      if (status.folder) {
        pending = await householdPending(invoke);
        conflicts = await householdConflicts(invoke);
        accts = await listAccounts(invoke);
      }
    } catch (e) {
      error = message(e);
    }
  }

  $effect(() => {
    track("household", "accounts", "settings");
    load();
  });

  function message(e: unknown) {
    return e instanceof Error ? e.message : String(e);
  }

  async function act(f: () => Promise<void>) {
    error = "";
    note = "";
    busy = true;
    try {
      await f();
    } catch (e) {
      error = message(e);
    } finally {
      busy = false;
    }
  }

  async function pick() {
    const p = await chooseHouseholdFolder(invoke).catch(() => null);
    if (p) folder = p;
  }

  const start = () =>
    act(async () => {
      invite = await startHousehold(folder.trim(), invoke);
      await load();
    });

  const freshCode = () =>
    act(async () => {
      invite = await newHouseholdInvite(invoke);
    });

  const join = () =>
    act(async () => {
      const j = await joinHousehold(folder.trim(), code, invoke);
      joinedPhrase = j.phrase;
      if (j.licenceUsed) note = "Your partner's licence covers this computer too.";
      await load();
    });

  const accept = (device: string) =>
    act(async () => {
      await acceptHouseholdPartner(device, invoke);
      invite = null;
      note = "Paired. Changes now travel through the folder every few minutes.";
      await householdSyncNow(invoke);
      await load();
    });

  const syncNow = () =>
    act(async () => {
      await householdSyncNow(invoke);
      await load();
      note = "Up to date.";
    });

  let confirmLeave = $state(false);
  const leave = () =>
    act(async () => {
      await leaveHousehold(invoke);
      confirmLeave = false;
      invite = null;
      joinedPhrase = "";
      mode = "";
      pending = [];
      conflicts = [];
      accts = [];
      await load();
      note = "You left the household. Everything stays on this computer; your partner keeps their copy.";
    });

  const removePartner = (device: string) =>
    act(async () => {
      await removeHouseholdPartner(device, invoke);
      await load();
      note = "Removed, and the household key changed. You can invite a partner again.";
    });

  const settle = (id: number, useLost: boolean) =>
    act(async () => {
      await settleHouseholdConflict(id, useLost, invoke);
      await load();
    });

  const level = (id: number, v: Visibility) =>
    act(async () => {
      await setAccountVisibility(id, v, invoke);
      await load();
    });

  function show(v: unknown): string {
    if (v === null || v === undefined || v === "") return "(empty)";
    if (typeof v === "string") return v;
    return JSON.stringify(v);
  }

  const FIELD_NAMES: Record<string, string> = {
    category: "category",
    payee: "payee",
    note: "note",
    tags: "tags",
    name: "name",
    day: "date",
    cents: "amount",
  };

  function when(ms: number) {
    return new Date(ms).toLocaleString();
  }
</script>

<div class="hh" data-testid="household">
  <h1>Household</h1>
  <p class="lead">
    Share one set of books with your partner. Each of you keeps your own Golden; changes travel, sealed, through a folder you both can see (iCloud Drive, Google Drive or Dropbox). The folder's service can't read them.
  </p>

  {#if status && !status.folder}
    {#if mode === ""}
      <div class="choices">
        <button type="button" onclick={() => (mode = "start")}>Start a household</button>
        <button type="button" onclick={() => (mode = "join")}>Join my partner</button>
      </div>
    {:else}
      <label for="hh-folder">Shared folder</label>
      <div class="row">
        <input id="hh-folder" bind:value={folder} placeholder="/Users/me/Library/Mobile Documents/com~apple~CloudDocs" />
        <button type="button" onclick={pick}>Choose…</button>
      </div>
      {#if mode === "start"}
        <p class="hint">Golden makes a "Golden Household" folder inside it.</p>
        <button type="button" disabled={busy || !folder.trim()} onclick={start}>Start and make an invite code</button>
      {:else}
        <p class="hint">Choose the same cloud folder your partner chose.</p>
        <label for="hh-code">Invite code</label>
        <input id="hh-code" bind:value={code} placeholder="XXXXX-XXXXX-XXXXX-XXXXX-XXXXXX" autocomplete="off" />
        <button type="button" disabled={busy || !folder.trim() || !code.trim()} onclick={join}>Join</button>
      {/if}
      <button type="button" class="link" onclick={() => (mode = "")}>Back</button>
    {/if}
  {/if}

  {#if invite}
    <div class="card" data-testid="hh-invite">
      <h3>Invite code</h3>
      <p class="code">{invite.code}</p>
      <p class="hint">On your partner's computer: Settings, Household, Join my partner, choose the same folder and type this code. It works for 7 days and is shown only now.</p>
    </div>
  {/if}

  {#if joinedPhrase}
    <div class="card" data-testid="hh-joined">
      <h3>Check these words with your partner</h3>
      <p class="phrase">{joinedPhrase}</p>
      <p class="hint">Your partner's Golden shows the same six words. Once they confirm, sharing starts.</p>
    </div>
  {/if}

  {#if status?.folder}
    {#each pending as p (p.device)}
      <div class="card" data-testid="hh-pending">
        <h3>Your partner's computer answered</h3>
        <p>Does their screen show these words?</p>
        <p class="phrase">{p.phrase}</p>
        <button type="button" disabled={busy} onclick={() => accept(p.device)}>The words match</button>
        <p class="hint">If they don't, don't confirm: make a new code instead.</p>
      </div>
    {/each}

    {#if status.paired}
      <div class="card">
        <h3>Paired</h3>
        <p>Safety words: <span class="phrase">{status.phrase}</span></p>
        <p class="hint">Folder: <code>{status.folder}</code></p>
        {#if status.last}
          {#if status.last.error}
            <p class="err">Last sync {when(status.last.atMs)} failed: {status.last.error}</p>
          {:else}
            <p class="hint" data-testid="hh-last">Last sync {when(status.last.atMs)}: sent {status.last.sent}, received {status.last.received}.</p>
          {/if}
          {#each status.last.problems as pr}<p class="err">{pr}</p>{/each}
        {/if}
        <button type="button" disabled={busy} onclick={syncNow}>Sync now</button>
      </div>
    {:else if !invite && pending.length === 0}
      <div class="card">
        <p>Waiting for your partner to join.</p>
        <button type="button" disabled={busy} onclick={freshCode}>Make a new code</button>
      </div>
    {/if}

    {#each status.partnersGone ?? [] as d (d)}
      <div class="card" data-testid="hh-gone">
        <p>Your partner's computer left the household.</p>
        <button type="button" disabled={busy} onclick={() => removePartner(d)}>Remove it and change the key</button>
      </div>
    {/each}

    {#if conflicts.length}
      <div class="card" data-testid="hh-conflicts">
        <h3>Changed on both computers</h3>
        <p class="hint">You both changed these at about the same time. The newer change is showing; you can switch back.</p>
        {#each conflicts as c (c.id)}
          <div class="conflict">
            <span>The {FIELD_NAMES[c.field] ?? c.field} is now <b>{show(c.kept)}</b>, replacing <b>{show(c.lost)}</b>.</span>
            <button type="button" disabled={busy} onclick={() => settle(c.id, false)}>Keep</button>
            <button type="button" disabled={busy} onclick={() => settle(c.id, true)}>Switch back</button>
          </div>
        {/each}
      </div>
    {/if}

    {#if accts.length}
      <div class="card">
        <h3>What your partner sees</h3>
        <p class="hint">Shared sends everything. Balance only sends the balance and no transactions. Private sends nothing. Totals on this computer don't change.</p>
        {#each accts as a (a.id)}
          <div class="acct">
            <label for={`vis-${a.id}`}>{a.name}</label>
            <select id={`vis-${a.id}`} value={a.visibility ?? "shared"} disabled={busy} onchange={(e) => level(a.id, (e.currentTarget as HTMLSelectElement).value as Visibility)}>
              {#each LEVELS as l}<option value={l.value}>{l.label}</option>{/each}
            </select>
          </div>
        {/each}
      </div>
    {/if}
    <div class="leave">
      {#if confirmLeave}
        <p>Stop sharing? Everything stays on this computer, and your partner keeps what they already have.</p>
        <button type="button" disabled={busy} onclick={leave}>Leave the household</button>
        <button type="button" class="link" onclick={() => (confirmLeave = false)}>Cancel</button>
      {:else}
        <button type="button" class="link" onclick={() => (confirmLeave = true)}>Leave the household…</button>
      {/if}
    </div>
  {/if}

  {#if note}<p role="status">{note}</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>

<style>
  .hh { display: grid; gap: 0.75rem; max-width: 40rem; }
  .choices, .row, .acct, .conflict { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  .row input { flex: 1; }
  .acct label { flex: 1; }
  .card { border: 1px solid var(--line); border-radius: 8px; padding: 0.75rem 1rem; }
  .card h3 { margin: 0 0 0.4rem; }
  .code { font-family: var(--tb-mono, monospace); font-size: 1.3rem; letter-spacing: 0.05em; user-select: all; }
  .phrase { font-weight: 600; }
  .hint { color: var(--muted); font-size: 0.9rem; }
  .err { color: var(--danger); }
  .link { background: none; border: none; text-decoration: underline; cursor: pointer; justify-self: start; }
</style>
