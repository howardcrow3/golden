<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { listAccounts, ownerChoices, setAccountOwner, type AccountRow, type Invoke, type OwnerChoice } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let owners = $state<OwnerChoice[]>([]);
  let accounts = $state<AccountRow[]>([]);
  let error = $state("");

  async function load() {
    try {
      owners = await ownerChoices(invoke);
      accounts = await listAccounts(invoke);
    } catch {
      owners = [];
    }
  }
  $effect(() => {
    track("household", "accounts");
    load();
  });

  async function choose(a: AccountRow, owner: string) {
    error = "";
    try {
      await setAccountOwner(a.id, owner, invoke);
      accounts = accounts.map((x) => (x.id === a.id ? { ...x, owner } : x));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if owners.length > 2 && accounts.length > 0}
  <div class="card" data-testid="account-owners">
    <h2>Whose accounts</h2>
    <p class="muted">Mark each account as one person's or joint. Its transactions follow it unless you change one by hand, and the household workbook splits money into mine, yours and ours.</p>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#each accounts as a (a.id)}
      <div class="row">
        <span>{a.name}</span>
        <select aria-label={`Whose is ${a.name}`} value={a.owner ?? "joint"} onchange={(e) => choose(a, e.currentTarget.value)}>
          {#each owners as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </select>
      </div>
    {/each}
  </div>
{/if}

<style>
  .row { display: flex; justify-content: space-between; align-items: center; padding: 6px 0; border-bottom: 1px solid var(--line); }
</style>
