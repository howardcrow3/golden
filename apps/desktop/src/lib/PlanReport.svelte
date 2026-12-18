<script lang="ts">
  import { localIso } from "./localDate";
  import { savePdf, saveReport, type Invoke, type QuickPlanResult } from "./api";
  import { planCsv, planHtml, planJson } from "./report";
  import { planPdf } from "./pdfDocs";

  let { invoke, result }: { invoke?: Invoke; result: QuickPlanResult } = $props();
  let note = $state("");
  let error = $state("");

  async function savePlanPdf() {
    note = "";
    error = "";
    try {
      const when = new Date().toLocaleDateString(undefined, { dateStyle: "long" });
      note = `Saved to ${await savePdf(`Golden plan ${localIso()}`, planPdf(result, when), invoke)}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function save(kind: "html" | "csv" | "json") {
    note = "";
    error = "";
    const when = new Date().toLocaleDateString(undefined, { dateStyle: "long" });
    const title = "Golden retirement plan";
    const content =
      kind === "html" ? planHtml(result, title, when) : kind === "csv" ? planCsv(result) : planJson(result, title, when);
    try {
      const path = await saveReport(`Golden plan ${localIso()}`, kind, content, invoke);
      note = `Saved to ${path}`;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<div class="report">
  <h3>Take the plan with you</h3>
  <p class="hint">Saved to your Exports folder.</p>
  <div class="row">
    <button type="button" onclick={savePlanPdf}>Export PDF</button>
    <button type="button" onclick={() => save("html")}>Export report (HTML)</button>
    <button type="button" onclick={() => save("csv")}>Export table (CSV)</button>
    <button type="button" onclick={() => save("json")}>Export data (JSON)</button>
  </div>
  {#if note}<p class="ok" role="status">{note}</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>

<style>
  .report { margin-top: 16px; }
  h3 { margin: 0 0 4px; font-size: 15px; }
  .hint { color: var(--muted); font-size: 13px; margin: 0 0 8px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .ok { color: var(--muted); font-size: 13px; word-break: break-all; }
  .err { color: var(--bad); }
</style>
