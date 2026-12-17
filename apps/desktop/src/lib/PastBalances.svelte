<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Past net worth: paste month-end totals from a spreadsheet for the years before your statements,
  // and copy the whole history back out as CSV.
  import { getNetWorthHistory, importPastBalances, pastBalances, removePastBalance, type Invoke, type NetWorthPoint, type PastBalance, type PastImport } from "./api";
  import { formatCents } from "./money";
  import { linePoints } from "./chart";
  import { historyCsv } from "./netWorthCsv";

  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let list = $state<PastBalance[]>([]);
  let history = $state<NetWorthPoint[]>([]);
  let text = $state("");
  let result = $state<PastImport | null>(null);
  let note = $state("");
  let error = $state("");
  let busy = $state(false);

  async function load() {
    try {
      list = await pastBalances(invoke);
      history = await getNetWorthHistory(120, invoke).catch(() => []);
      const first = history.findIndex((p) => p.netWorthCents !== 0 || p.recorded);
      history = first > 0 ? history.slice(first) : history;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("accounts");
    void load();
  });

  async function add() {
    busy = true;
    error = "";
    try {
      result = await importPastBalances(text, invoke);
      list = result.entries;
      if (result.added + result.replaced > 0) text = "";
      await load();
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  async function remove(month: string) {
    list = await removePastBalance(month, invoke);
    await load();
    onchange?.();
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(historyCsv(history));
      note = `Copied ${history.length} months as CSV.`;
    } catch {
      note = "Could not reach the clipboard.";
    }
  }
  const W = 520;
  const H = 70;
  let line = $derived(history.length > 1 ? linePoints(history.map((p) => p.netWorthCents), W, H) : "");
</script>

<div class="pb" data-testid="past-balances">
  <p class="hint">Have net worth figures from before your statements, say from a spreadsheet? Paste them here, one month per line: the month (2019-06, 6/2019 or Jun 2019), then the amount. A recorded month replaces the figure rebuilt from statements.</p>
  <textarea rows="5" bind:value={text} aria-label="Past net worth to add" placeholder={"2019-06, 150000\n2019-07, 152300\nAug 2019\t$154,100"}></textarea>
  <div class="row">
    <button type="button" disabled={busy || !text.trim()} onclick={add}>Add these months</button>
    <button type="button" disabled={!history.length} onclick={copy}>Copy history as CSV</button>
    {#if note}<span class="hint" role="status">{note}</span>{/if}
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if result}
    <p data-testid="pb-result">Added {result.added} month{result.added === 1 ? "" : "s"}{#if result.replaced}, updated {result.replaced}{/if}.</p>
    {#if result.problems.length}
      <ul class="problems" data-testid="pb-problems">{#each result.problems as p}<li>{p}</li>{/each}</ul>
    {/if}
  {/if}
  {#if line}
    <svg viewBox={`0 0 ${W} ${H}`} class="spark" role="img" aria-label="Net worth history including recorded months">
      <polyline points={line} fill="none" stroke="var(--s1)" stroke-width="1.5" />
    </svg>
    <p class="hint">{history[0].month} to {history[history.length - 1].month}{#if history.some((p) => p.recorded)}, including {history.filter((p) => p.recorded).length} recorded month{history.filter((p) => p.recorded).length === 1 ? "" : "s"}{/if}.</p>
  {/if}
  {#if list.length}
    <details>
      <summary>{list.length} recorded month{list.length === 1 ? "" : "s"} ({list[0].month} to {list[list.length - 1].month})</summary>
      <table class="tb-table" data-testid="pb-list">
        <tbody>
          {#each [...list].reverse() as b}
            <tr><td>{b.month}</td><td>{formatCents(b.netWorthCents, { whole: true })}</td><td><button type="button" class="link" aria-label={`Remove ${b.month}`} onclick={() => remove(b.month)}>Remove</button></td></tr>
          {/each}
        </tbody>
      </table>
    </details>
  {/if}
</div>

<style>
  .pb { display: grid; gap: 8px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  textarea { width: 100%; box-sizing: border-box; font-variant-numeric: tabular-nums; }
  .problems { margin: 0; padding-left: 18px; color: var(--danger); font-size: 12px; }
  .spark { width: 100%; max-width: 520px; height: 70px; }
  .hint { color: var(--muted); margin: 0; font-size: 12px; }
</style>
