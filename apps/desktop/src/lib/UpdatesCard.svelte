<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // About page: which update channel this copy follows, the automatic-check switch and "Check for updates".
  import { checkForUpdate, installUpdate, setUpdateAutoCheck, updateSettings, type Invoke, type UpdateInfo, type UpdateSettings } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let s = $state<UpdateSettings | null>(null);
  let checking = $state(false);
  let result = $state("");
  let found = $state<UpdateInfo | null>(null);
  let installing = $state(false);

  $effect(() => {
    track("settings");
    updateSettings(invoke).then((v) => (s = v)).catch(() => (s = null));
  });

  async function toggle(e: Event) {
    const on = (e.currentTarget as HTMLInputElement).checked;
    try {
      s = await setUpdateAutoCheck(on, invoke);
    } catch (err) {
      result = String(err);
    }
  }

  export async function check() {
    checking = true;
    result = "";
    found = null;
    try {
      found = await checkForUpdate(invoke);
      result = found ? `Golden ${found.version} is available.` : "Golden is up to date.";
    } catch (err) {
      result = String(err);
    } finally {
      checking = false;
    }
  }

  async function install() {
    installing = true;
    try {
      await installUpdate(invoke);
    } catch (err) {
      result = String(err);
      installing = false;
    }
  }
</script>

{#if s}
  <section class="card" data-testid="updates">
    <div class="line"><span>Updates</span><b data-testid="updates-channel">{s.channel === "nightly" ? "Nightly builds" : "Stable releases"}</b></div>
    {#if s.available}
      <label class="line"><span>Check for updates automatically</span><input type="checkbox" checked={s.autoCheck} onchange={toggle} data-testid="updates-auto" /></label>
      <div class="actions">
        <button onclick={check} disabled={checking || installing} data-testid="updates-check">{checking ? "Checking…" : "Check for updates"}</button>
        {#if found && !installing}<button class="primary" onclick={install} data-testid="updates-install">Install and restart</button>{/if}
        {#if installing}<span class="muted">Downloading and installing…</span>{/if}
        {#if result}<span class="muted" data-testid="updates-result">{result}</span>{/if}
      </div>
      <p class="muted">Golden asks updates.turtlebox.studio for the newest version when it opens, every hour, and when you come back to it. It sends nothing about you or your finances, works in Private mode, and installs nothing until you press Install. Every update is checked against Golden's signature first.</p>
    {:else}
      <p class="muted" data-testid="updates-unavailable">This copy was built without automatic updates. Download the newest version from turtlebox.studio/golden.</p>
    {/if}
  </section>
{/if}

<style>
  .line { display: flex; justify-content: space-between; align-items: center; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .actions { display: flex; align-items: center; gap: 10px; padding: 10px 0 0; flex-wrap: wrap; }
  .muted { color: var(--muted); }
</style>
