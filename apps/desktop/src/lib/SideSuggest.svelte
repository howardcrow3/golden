<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { setTxnSide, sideSuggestions, type Invoke, type Side, type SideSuggestion } from "./api";
  import { formatCents } from "./money";

  let { invoke, ondone }: { invoke?: Invoke; ondone?: () => void } = $props();
  let items = $state<SideSuggestion[]>([]);
  let error = $state("");

  async function load() {
    try {
      items = await sideSuggestions(invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("transactions", "accounts");
    load();
  });

  // A yes files the line as Business; a no files it as Personal, so it isn't asked again.
  async function answer(s: SideSuggestion, side: Side) {
    error = "";
    try {
      await setTxnSide(s.id, side, false, invoke);
      items = items.filter((x) => x.id !== s.id);
      ondone?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if items.length > 0 || error}
  <section class="card suggest" aria-label="Business suggestions">
    <b>Business?</b>
    <span class="muted">These look like business money but count as Personal until you say.</span>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <ul>
      {#each items as s (s.id)}
        <li data-testid="side-suggestion">
          <span class="payee">{s.payee}</span>
          <span class="num">{formatCents(s.amountCents)}</span>
          <span class="muted">{s.day} · {s.account} · {s.reason}</span>
          <button type="button" onclick={() => answer(s, "business")} aria-label={`Business: ${s.payee} on ${s.day}`}>Business</button>
          <button type="button" onclick={() => answer(s, "personal")} aria-label={`Personal: ${s.payee} on ${s.day}`}>Personal</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .suggest { margin: 12px 0; }
  .muted { color: var(--muted); margin-left: 8px; }
  .err { color: var(--bad); }
  ul { list-style: none; padding: 0; margin: 6px 0 0; }
  li { margin: 6px 0; display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
</style>
