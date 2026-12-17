<script lang="ts">
  import Investments from "./Investments.svelte";
  import InvestmentsOverview from "./InvestmentsOverview.svelte";
  import PortfolioReturns from "./PortfolioReturns.svelte";
  import Equity from "./Equity.svelte";
  import AddButtons from "./AddButtons.svelte";
  import type { Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let version = $state(0);
  let count = $state(0);
  let editor = $state<HTMLElement | null>(null);
  function edit() {
    if (editor) {
      (editor as HTMLDetailsElement).open = true;
      editor.scrollIntoView?.({ behavior: "smooth", block: "start" });
    }
  }
</script>

<header class="scr-head">
  <div>
    <h1>Investments</h1>
    <p class="sub">What you hold, how it's doing, and how it compares with your target mix.</p>
  </div>
  <AddButtons debt={false} />
</header>
<InvestmentsOverview {invoke} {version} onedit={edit} bind:count />
<details class="tb-section edit" bind:this={editor} open={count === 0} data-testid="holdings-editor">
  <summary>Edit holdings, import a positions file, or run the check-up</summary>
  <Investments {invoke} onsaved={() => (version += 1)} />
</details>
<PortfolioReturns {invoke} />
<Equity {invoke} />

<style>
  .scr-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 18px; }
  .scr-head h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; }
  .edit summary { cursor: pointer; font-weight: 600; color: var(--ink); }
  .edit[open] summary { margin-bottom: 8px; }
</style>
