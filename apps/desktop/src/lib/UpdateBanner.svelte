<script lang="ts">
  // Shown at the top of every page when a newer Golden is ready. Nothing is installed until the
  // person presses Install; "Later" hides it until the next check finds it again.
  import { installUpdate, onUpdateEvents, pendingUpdate, progressLabel, type Invoke, type UpdateInfo, type UpdateListen, type UpdateProgress } from "./api";

  let { invoke, listen }: { invoke?: Invoke; listen?: UpdateListen } = $props();
  let update = $state<UpdateInfo | null>(null);
  let dismissed = $state(false);
  let showNotes = $state(false);
  let installing = $state(false);
  let progress = $state<UpdateProgress | null>(null);
  let error = $state("");

  $effect(() => {
    pendingUpdate(invoke).then((u) => (update = u)).catch(() => {});
    let stop = () => {};
    let gone = false;
    onUpdateEvents(
      (u) => {
        update = u;
        dismissed = false;
      },
      (p) => (progress = p),
      listen,
    ).then((s) => (gone ? s() : (stop = s)));
    return () => {
      gone = true;
      stop();
    };
  });

  async function install() {
    installing = true;
    error = "";
    try {
      await installUpdate(invoke);
    } catch (e) {
      error = String(e);
      installing = false;
    }
  }
</script>

{#if update && !dismissed}
  <section class="upd" role="status" data-testid="update-banner">
    <div class="row">
      <span>Golden {update.version} is ready to install.</span>
      <span class="grow"></span>
      {#if update.notes}<button class="link" onclick={() => (showNotes = !showNotes)} data-testid="update-notes-toggle">{showNotes ? "Hide what's new" : "What's new"}</button>{/if}
      {#if !installing}
        <button onclick={() => (dismissed = true)} data-testid="update-later">Later</button>
        <button class="primary" onclick={install} data-testid="update-install">Install and restart</button>
      {:else}
        <span class="muted" data-testid="update-progress">Downloading {progressLabel(progress)}…</span>
      {/if}
    </div>
    {#if showNotes && update.notes}<pre class="notes" data-testid="update-notes">{update.notes}</pre>{/if}
    {#if error}<p class="err" data-testid="update-error">{error}</p>{/if}
    <p class="muted small">Your data stays where it is. Golden closes, installs the update and opens again.</p>
  </section>
{/if}

<style>
  .upd { margin: 0 0 16px; padding: 10px 14px; background: var(--accent-soft); border: 1px solid var(--line); }
  .row { display: flex; align-items: center; gap: 8px; }
  .grow { flex: 1; }
  .link { border-color: transparent; background: transparent; text-decoration: underline; }
  .notes { white-space: pre-wrap; font: inherit; font-size: 13px; margin: 8px 0 0; }
  .muted { color: var(--muted); }
  .small { font-size: 12px; margin: 6px 0 0; }
  .err { color: var(--ink); margin: 6px 0 0; }
</style>
