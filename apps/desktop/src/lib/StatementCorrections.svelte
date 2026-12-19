<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { forgetStatementCorrection, statementCorrections, type Invoke, type StatementCorrection } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let list = $state<StatementCorrection[]>([]);
  let error = $state("");

  async function load() {
    try {
      list = [...((await statementCorrections(invoke)) ?? [])].reverse();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function forget(last4: string) {
    error = "";
    try {
      await forgetStatementCorrection(last4, invoke);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  load();
</script>

<section class="card" aria-label="Statement corrections">
  <h2>Statement corrections</h2>
  <p class="muted">When you fix a statement's company on <TbGoLink to="Documents">Documents</TbGoLink>, Golden remembers it for that account number and files the account's next statements under it.</p>
  {#if list.length}
    <ul data-testid="corrections">
      {#each list as c (c.last4)}
        <li data-testid="correction">
          <span>Account ending {c.last4} is {c.company}</span>
          <button type="button" class="link" onclick={() => forget(c.last4)} aria-label={`Forget the correction for the account ending ${c.last4}`}>Forget</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted" data-testid="no-corrections">No corrections yet.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  li { display: flex; gap: 8px; align-items: baseline; justify-content: space-between; }
</style>
