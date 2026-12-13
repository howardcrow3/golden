<script lang="ts">
  import { recapNotice, setRecapNotice, type Invoke, type RecapNotice } from "./api";

  /** "Email me on Mondays": an opt-in email that says only that the recap is ready. */
  let { invoke }: { invoke?: Invoke } = $props();
  let n = $state<RecapNotice | null>(null);
  let email = $state("");
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    recapNotice(invoke)
      .then((got) => {
        if (got && typeof got.on === "boolean") {
          n = got;
          email = got.email;
        }
      })
      .catch(() => (n = null));
  });

  async function save(on: boolean) {
    busy = true;
    error = "";
    try {
      n = await setRecapNotice(on, email, invoke);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if n}
  <div class="email" data-testid="recap-email">
    {#if n.on}
      <p>
        {#if n.confirmed}
          Golden emails {n.email} on Mondays when your recap is ready.
        {:else}
          Check {n.email} for a confirmation email. Monday emails start once you click its link.
        {/if}
        <button type="button" class="link" disabled={busy} onclick={() => save(false)}>Stop Monday emails</button>
      </p>
    {:else}
      <label>
        Email me on Mondays
        <input type="email" placeholder="you@example.com" bind:value={email} aria-label="Email address for Monday emails" />
      </label>
      <button type="button" disabled={busy || !email.includes("@")} onclick={() => save(true)}>Turn on</button>
      <p class="muted">The email says only that your recap is ready. It never includes figures. Your address goes to Turtlebox's email service, so Golden leaves Private mode while this is on.</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .email { margin-top: 10px; font-size: 12.5px; }
  .email input { margin: 0 6px; width: 200px; }
  .muted { color: var(--muted); margin: 4px 0 0; }
  .error { color: var(--danger, #b00020); }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
</style>
