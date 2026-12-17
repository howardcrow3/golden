<script lang="ts" module>
  /** "Sun, Dec 13, 2:00 AM" from a local "YYYY-MM-DDTHH:MM:SS". */
  export function whenLabel(local: string | null): string {
    if (!local) return "";
    const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(local);
    if (!m) return local;
    const d = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]);
    return d.toLocaleString("en-US", { weekday: "short", month: "short", day: "numeric", year: "numeric", hour: "numeric", minute: "2-digit" });
  }

  export function sizeLabel(bytes: number | null): string {
    if (bytes == null) return "";
    if (bytes < 1024) return `${bytes} bytes`;
    if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  /** "Every Sunday at 2:00 AM" and the like. */
  export function scheduleLabel(s: { frequency: string; weekday: number; dayOfMonth: number; hour: number; minute: number }): string {
    const time = new Date(2000, 0, 1, s.hour, s.minute).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
    if (s.frequency === "off") return "Off. Golden backs up only when you press Back up now.";
    if (s.frequency === "daily") return `Every day at ${time}`;
    if (s.frequency === "monthly") return `On day ${s.dayOfMonth} of every month at ${time}`;
    return `Every ${WEEKDAYS[s.weekday] ?? "Sunday"} at ${time}`;
  }

  export const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
</script>

<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import BackupTransfer from "./BackupTransfer.svelte";
  // Settings, Backups: an encrypted copy of the database on a schedule (weekly on Sunday at
  // 2 AM by default, keeping 10), when it last ran and whether it worked, and Back up now.
  import { backUpNow, backupOverview, chooseBackupFolder, openBackupFolder, setBackupSettings, type BackupOverview, type BackupSettings, type Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let o = $state<BackupOverview | null>(null);
  let error = $state("");
  let saved = $state("");
  let busy = $state(false);

  $effect(() => {
    track("settings");
    backupOverview(invoke)
      .then((v) => (o = v))
      .catch((e) => (error = String(e instanceof Error ? e.message : e)));
  });

  async function save(change: Partial<BackupSettings>) {
    if (!o) return;
    error = "";
    saved = "";
    try {
      o = await setBackupSettings({ ...o.settings, ...change }, invoke);
      saved = "Saved.";
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    }
  }

  async function now() {
    busy = true;
    error = "";
    saved = "";
    try {
      o = await backUpNow(invoke);
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
      // The page still shows the failure in the status line.
      o = await backupOverview(invoke).catch(() => o);
    } finally {
      busy = false;
    }
  }

  async function choose() {
    try {
      const picked = await chooseBackupFolder(invoke);
      if (picked) await save({ folder: picked });
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    }
  }

  async function reveal() {
    try {
      await openBackupFolder(invoke);
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    }
  }

  function time(e: Event) {
    const [h, m] = (e.currentTarget as HTMLInputElement).value.split(":").map(Number);
    if (Number.isInteger(h) && Number.isInteger(m)) save({ hour: h, minute: m });
  }

  function keep(e: Event) {
    const n = Number((e.currentTarget as HTMLInputElement).value);
    if (Number.isInteger(n)) save({ keep: n });
  }

  const pad = (n: number) => String(n).padStart(2, "0");
</script>

<h1>Backups</h1>
{#if error}<p class="err" role="alert" data-testid="backup-error">{error}</p>{/if}
{#if o}
  {@const s = o.settings}
  <section class="card" data-testid="backup-status">
    <div class="line">
      <span>Last backup</span>
      {#if o.status.lastSuccess}
        <b data-testid="backup-last">{whenLabel(o.status.lastSuccess)}{o.status.lastBytes != null ? ` · ${sizeLabel(o.status.lastBytes)}` : ""}</b>
      {:else}
        <b data-testid="backup-last">Not backed up yet</b>
      {/if}
    </div>
    {#if o.status.lastError}
      <p class="err" data-testid="backup-failed">The backup on {whenLabel(o.status.lastAttempt)} didn't work: {o.status.lastError}{s.frequency !== "off" ? " Golden will try again within the hour." : ""}</p>
    {:else if o.status.lastSuccess}
      <p class="ok" data-testid="backup-ok">It worked.</p>
    {/if}
    <div class="line"><span>Next backup</span><b data-testid="backup-next">{o.nextRun ? whenLabel(o.nextRun) : "Not scheduled"}</b></div>
    <div class="actions">
      <button class="primary" onclick={now} disabled={busy} data-testid="backup-now">{busy ? "Backing up…" : "Back up now"}</button>
      <span class="muted">{scheduleLabel(s)}</span>
    </div>
  </section>

  <section class="card">
    <h2>Schedule</h2>
    <label class="line"><span>How often</span>
      <select value={s.frequency} onchange={(e) => save({ frequency: (e.currentTarget as HTMLSelectElement).value as BackupSettings["frequency"] })} data-testid="backup-frequency">
        <option value="daily">Every day</option>
        <option value="weekly">Every week</option>
        <option value="monthly">Every month</option>
        <option value="off">Off (only when I press Back up now)</option>
      </select>
    </label>
    {#if s.frequency === "weekly"}
      <label class="line"><span>Day</span>
        <select value={String(s.weekday)} onchange={(e) => save({ weekday: Number((e.currentTarget as HTMLSelectElement).value) })} data-testid="backup-weekday">
          {#each WEEKDAYS as d, i}<option value={String(i)}>{d}</option>{/each}
        </select>
      </label>
    {:else if s.frequency === "monthly"}
      <label class="line"><span>Day of the month</span>
        <select value={String(s.dayOfMonth)} onchange={(e) => save({ dayOfMonth: Number((e.currentTarget as HTMLSelectElement).value) })} data-testid="backup-day">
          {#each Array.from({ length: 28 }, (_, i) => i + 1) as d}<option value={String(d)}>{d}</option>{/each}
        </select>
      </label>
    {/if}
    {#if s.frequency !== "off"}
      <label class="line"><span>Time</span><input type="time" value={`${pad(s.hour)}:${pad(s.minute)}`} onchange={time} data-testid="backup-time" /></label>
    {/if}
    <label class="line"><span>Backups to keep</span><input type="number" min="1" max="100" value={s.keep} onchange={keep} data-testid="backup-keep" /></label>
    <p class="muted">If your computer is off or Golden is closed at backup time, Golden backs up the next time it opens. Once there are more backups than you keep, the oldest are deleted.</p>
    {#if saved}<p class="muted" role="status" data-testid="backup-saved">{saved}</p>{/if}
  </section>

  <section class="card">
    <h2>Folder</h2>
    <p class="path" data-testid="backup-folder">{o.folder}</p>
    <div class="actions">
      <button onclick={choose} data-testid="backup-choose">Choose folder…</button>
      {#if s.folder}<button onclick={() => save({ folder: null })} data-testid="backup-default">Use Golden's folder</button>{/if}
      <button onclick={reveal} data-testid="backup-open">Show in folder</button>
    </div>
    {#if o.cloudService}
      <p class="warn" data-testid="backup-cloud">This folder is synced by {o.cloudService}, so your backups leave this computer and Golden is no longer in Private mode. They stay encrypted, and {o.cloudService} can't read them. Choose a folder on this computer or an external drive to stay private.</p>
    {/if}
    <p class="muted">Each backup is a full copy of your Golden database, encrypted with the key in this computer's keychain, so it only opens in Golden on this computer. To move your data to another computer, use Move to another computer below. An external drive keeps your backups safe if this computer's disk fails.</p>
  </section>

  {#if o.backups.length}
    <section class="card">
      <h2>Backups in the folder</h2>
      <ul class="files" data-testid="backup-list">
        {#each o.backups as f}
          <li><span>{whenLabel(f.taken)}</span><span class="muted">{sizeLabel(f.bytes)}</span></li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

<BackupTransfer {invoke} />

<style>
  section { margin-bottom: 16px; }
  h2 { margin: 0 0 8px; font-size: 15px; }
  .line { display: flex; justify-content: space-between; align-items: center; padding: 8px 0; border-bottom: 1px solid var(--line); gap: 12px; }
  .actions { display: flex; align-items: center; gap: 10px; padding: 10px 0 0; flex-wrap: wrap; }
  .muted { color: var(--muted); }
  .path { font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; margin: 0; }
  .files { list-style: none; padding: 0; margin: 0; }
  .files li { display: flex; justify-content: space-between; padding: 4px 0; border-bottom: 1px solid var(--line); }
  .warn { border-left: 3px solid var(--accent, currentColor); padding-left: 8px; }
  .ok { margin: 4px 0; }
  input[type="number"] { width: 72px; }
</style>
