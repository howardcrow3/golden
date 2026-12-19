<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { businessEnabled, listAccounts, setAccountSide, setBusinessEnabled, type AccountRow, type Invoke, type Side } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let on = $state(false);
  let loaded = $state(false);
  let accounts = $state<AccountRow[]>([]);
  let error = $state("");

  function fail(e: unknown) {
    error = e instanceof Error ? e.message : String(e);
  }

  async function load() {
    try {
      on = await businessEnabled(invoke);
      if (on) accounts = await listAccounts(invoke);
      loaded = true;
    } catch (e) {
      fail(e);
    }
  }

  async function toggle(e: Event) {
    error = "";
    const box = e.currentTarget as HTMLInputElement;
    const want = box.checked;
    try {
      await setBusinessEnabled(want, invoke);
      on = want;
      if (on) accounts = await listAccounts(invoke);
    } catch (err) {
      box.checked = on;
      fail(err);
    }
  }

  async function choose(a: AccountRow, side: Side) {
    error = "";
    try {
      await setAccountSide(a.id, side, invoke);
      accounts = accounts.map((x) => (x.id === a.id ? { ...x, side } : x));
    } catch (e) {
      fail(e);
    }
  }

  $effect(() => {
    track("settings", "accounts");
    load();
  });
</script>

<h1>Business</h1>
{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if loaded}
  <label class="switch">
    <input type="checkbox" data-testid="business-switch" checked={on} onchange={toggle} />
    <span>I have a business</span>
  </label>
  <p class="muted">
    Keep business money apart from household money. Each account and transaction counts as Personal or Business, and the two always add up to the household total.
    Turning this off hides the split but keeps everything you set.
  </p>
  {#if on}
    <h3>Accounts</h3>
    <p class="muted">Lines in a business account count as Business unless you move one by hand.</p>
    {#if accounts.length === 0}
      <p class="muted" data-testid="no-accounts"><TbGoLink to="Documents">Import a statement</TbGoLink> first, then choose its side here.</p>
    {:else}
      <ul class="list">
        {#each accounts as a (a.id)}
          <li class="row" data-testid="account-side">
            <span>{a.name}</span>
            <select aria-label={`Side for ${a.name}`} value={a.side} onchange={(e) => choose(a, (e.currentTarget as HTMLSelectElement).value as Side)}>
              <option value="personal">Personal</option>
              <option value="business">Business</option>
            </select>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
{/if}

<style>
  .switch { display: flex; gap: 0.5rem; align-items: center; font-weight: 600; }
  .list { list-style: none; padding: 0; margin: 0; }
  .row { display: flex; justify-content: space-between; align-items: center; padding: 0.4rem 0; border-bottom: 1px solid var(--line); }
  .err { color: var(--danger); }
</style>
