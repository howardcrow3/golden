<script lang="ts" module>
  import type { AiCall, AiTotals } from "./api";

  export const FEATURE: Record<string, string> = {
    assistant: "Assistant (Ask and What if)",
    categorize: "Categorizing",
    explain: "Explanations and suggestions",
  };
  export const TASK: Record<string, string> = {
    whatif: "What-if question",
    ask_route: "Ask question",
    categorize: "Categorize transactions",
    name_statement: "Name a statement",
    explain: "Explain results",
    suggest_assumptions: "Suggest assumptions",
    estimate_value: "Estimate a value",
  };
  export const ERROR: Record<string, string> = {
    OFFLINE: "Couldn't reach it",
    CREDITS: "Credits used up",
    NO_PLAN: "No Turtle AI plan",
    RATE: "Busy",
    PAUSED: "Paused",
    LICENCE: "Licence problem",
    TOO_LARGE: "Too large",
    INVALID: "Answer didn't fit",
    NO_MODEL: "No model set up",
    CANCELLED: "Cancelled",
    TIMEOUT: "Too slow",
  };

  export const featureLabel = (f: string) => FEATURE[f] ?? f;
  export const taskLabel = (t: string) => TASK[t] ?? t;

  /** 1234567 -> "1.2M", 12345 -> "12.3K", 999 -> "999". */
  export function tokensLabel(n: number): string {
    if (n >= 1e6) return `${(n / 1e6).toFixed(1).replace(/\.0$/, "")}M`;
    if (n >= 1e4) return `${(n / 1e3).toFixed(1).replace(/\.0$/, "")}K`;
    return n.toLocaleString("en-US");
  }

  /** Millionths of a dollar as money: "$0.00", "$0.0042" under a cent, "$1.23". */
  export function costLabel(micros: number | null | undefined): string {
    const m = micros ?? 0;
    if (m <= 0) return "$0.00";
    if (m < 100) return "<$0.0001";
    if (m < 10_000) return `$${(m / 1e6).toFixed(4)}`;
    return `$${(m / 1e6).toFixed(2)}`;
  }

  export function secondsLabel(ms: number): string {
    if (ms < 1000) return `${ms} ms`;
    return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)}s`;
  }

  /** "Dec 16, 2:05 PM" from "2026-12-16 14:05:00". */
  export function whenLabel(at: string): string {
    const m = /^(\d{4})-(\d{2})-(\d{2}) (\d{2}):(\d{2})/.exec(at);
    if (!m) return at;
    const d = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]);
    return d.toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }

  /** Where a call ran, in words: "Built-in model · qwen3-4b", "Turtle AI cloud · haiku". */
  export function whereLabel(c: AiCall): string {
    return c.model ? `${c.provider} · ${c.model}` : c.provider;
  }

  export type Row = { key: string; calls: number; local: number; cloud: number; tokens: number; costMicros: number; failed: number; estimated: boolean };

  /** Fold per-engine totals into one row per key, busiest first. */
  export function rows(totals: AiTotals[]): Row[] {
    const by = new Map<string, Row>();
    for (const t of totals) {
      const r = by.get(t.key) ?? { key: t.key, calls: 0, local: 0, cloud: 0, tokens: 0, costMicros: 0, failed: 0, estimated: false };
      r.calls += t.calls;
      if (t.engine === "cloud") r.cloud += t.calls;
      else r.local += t.calls;
      r.tokens += t.inputTokens + t.outputTokens;
      r.costMicros += t.costMicros;
      r.failed += t.failed;
      r.estimated ||= t.estimated;
      by.set(t.key, r);
    }
    return [...by.values()].sort((a, b) => b.calls - a.calls || a.key.localeCompare(b.key));
  }

  /** Every day from `from` to `to` (YYYY-MM-DD), so a quiet day still has a column. */
  export function daysBetween(from: string, to: string): string[] {
    const out: string[] = [];
    const [fy, fm, fd] = from.split("-").map(Number);
    const d = new Date(Date.UTC(fy, fm - 1, fd));
    for (let i = 0; i < 4000; i++) {
      const k = d.toISOString().slice(0, 10);
      if (k > to) break;
      out.push(k);
      d.setUTCDate(d.getUTCDate() + 1);
    }
    return out;
  }

  /** The twelve months up to `to`'s month, oldest first (YYYY-MM). */
  export function monthsUpTo(to: string): string[] {
    const [y, m] = to.split("-").map(Number);
    const out: string[] = [];
    for (let i = 11; i >= 0; i--) {
      const d = new Date(Date.UTC(y, m - 1 - i, 1));
      out.push(d.toISOString().slice(0, 7));
    }
    return out;
  }

  /** Local and cloud values per key, for the chart. */
  export function series(totals: AiTotals[], keys: string[], metric: "calls" | "tokens"): { local: number[]; cloud: number[] } {
    const pick = (t: AiTotals) => (metric === "calls" ? t.calls : t.inputTokens + t.outputTokens);
    const local = keys.map((k) => totals.filter((t) => t.key === k && t.engine !== "cloud").reduce((s, t) => s + pick(t), 0));
    const cloud = keys.map((k) => totals.filter((t) => t.key === k && t.engine === "cloud").reduce((s, t) => s + pick(t), 0));
    return { local, cloud };
  }
</script>

<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Settings, Usage: every AI call Golden made, on this computer and in Turtle AI cloud, from the
  // usage log in the encrypted database. Only metadata is kept: when, which feature, which model,
  // token counts, how long and whether it worked, never the question, the answer or any figures.
  import { aiUsage, clearAiUsage, type AiUsage, type Invoke } from "./api";
  import { columnsChart } from "./tbchart";

  let { invoke }: { invoke?: Invoke } = $props();

  const RANGES = [
    { days: 7, label: "7 days" },
    { days: 30, label: "30 days" },
    { days: 365, label: "12 months" },
  ];
  let days = $state(30);
  let metric = $state<"calls" | "tokens">("calls");
  let u = $state<AiUsage | null>(null);
  let error = $state("");
  let confirming = $state(false);

  async function load() {
    error = "";
    try {
      u = await aiUsage(days, invoke);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("settings");
    void days;
    load();
  });

  async function clear() {
    confirming = false;
    try {
      await clearAiUsage(invoke);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const monthly = $derived(days > 31);
  const keys = $derived(u ? (monthly ? monthsUpTo(u.to) : daysBetween(u.from, u.to)) : []);
  const heads = $derived(
    keys.map((k) =>
      monthly
        ? new Date(+k.slice(0, 4), +k.slice(5, 7) - 1, 1).toLocaleString("en-US", { month: "short" })
        : new Date(+k.slice(0, 4), +k.slice(5, 7) - 1, +k.slice(8, 10)).toLocaleString("en-US", { month: "short", day: "numeric" }),
    ),
  );
  const chartData = $derived(u ? series(monthly ? u.byMonth : u.byDay, keys, metric) : { local: [], cloud: [] });
  const features = $derived(u ? rows(u.byFeature) : []);
  const models = $derived(u ? rows(u.byModel) : []);
  const t = $derived(u?.total);
  const avgMs = $derived(t && t.calls ? Math.round(t.millis / t.calls) : 0);
  const rangeLabel = $derived(RANGES.find((r) => r.days === days)?.label ?? `${days} days`);
</script>

<div class="usage">
  {#if u}
    {#if u.privateMode}
      <p class="tb-notice ok" data-testid="usage-mode"><b>Private mode is on.</b> Every AI call runs on this computer. Nothing is sent to Turtle AI cloud.</p>
    {:else if u.aiMode === "cloud"}
      <p class="tb-notice" data-testid="usage-mode">Some features use Turtle AI cloud (Settings, AI). Cloud calls show their tokens and an estimated cost; calls on this computer cost nothing.</p>
    {:else if u.aiMode === "off"}
      <p class="tb-notice" data-testid="usage-mode">AI is off (Settings, AI), so Golden makes no AI calls. Earlier calls are listed below.</p>
    {:else}
      <p class="tb-notice" data-testid="usage-mode">Every AI call runs on this computer. Nothing is sent to Turtle AI cloud.</p>
    {/if}
  {/if}

  <div class="bar">
    <div class="tb-seg" role="group" aria-label="Period">
      {#each RANGES as r}
        <button type="button" aria-pressed={days === r.days} onclick={() => (days = r.days)}>{r.label}</button>
      {/each}
    </div>
  </div>

  {#if error}<p class="tb-notice danger" role="alert">{error}</p>{/if}

  {#if u && t}
    <div class="tiles">
      <div class="tile" data-testid="tile-calls">
        <span class="lbl">AI calls</span>
        <span class="val">{t.calls.toLocaleString("en-US")}</span>
        <span class="sub">{t.localCalls.toLocaleString("en-US")} local · {t.cloudCalls.toLocaleString("en-US")} cloud</span>
      </div>
      <div class="tile" data-testid="tile-tokens">
        <span class="lbl">Tokens</span>
        <span class="val">{tokensLabel(t.inputTokens + t.outputTokens)}</span>
        <span class="sub">{tokensLabel(t.inputTokens)} in · {tokensLabel(t.outputTokens)} out{t.estimated ? " · some estimated" : ""}</span>
      </div>
      <div class="tile" data-testid="tile-cost">
        <span class="lbl">Estimated cloud cost</span>
        <span class="val">{costLabel(t.costMicros)}</span>
        <span class="sub">{t.credits ? `${t.credits.toLocaleString("en-US")} Turtle AI ${t.credits === 1 ? "credit" : "credits"}` : "Calls on this computer are free"}</span>
      </div>
      <div class="tile" data-testid="tile-time">
        <span class="lbl">Average time</span>
        <span class="val">{t.calls ? secondsLabel(avgMs) : "–"}</span>
        <span class="sub">{t.failed ? `${t.failed} didn't work` : t.calls ? "All worked" : "Nothing yet"}</span>
      </div>
    </div>

    <section class="panel">
      <div class="phead">
        <h3>{monthly ? "By month" : "By day"}, last {rangeLabel}</h3>
        <div class="tb-seg" role="group" aria-label="Show">
          <button type="button" aria-pressed={metric === "calls"} onclick={() => (metric = "calls")}>Calls</button>
          <button type="button" aria-pressed={metric === "tokens"} onclick={() => (metric = "tokens")}>Tokens</button>
        </div>
      </div>
      {#if t.calls === 0 && !(monthly && u.byMonth.length)}
        <div class="quiet" data-testid="usage-empty">
          <b>No AI calls in the last {rangeLabel}.</b>
          <span>When Ask, What if, categorizing or explanations use AI, each call shows up here: how many, which model, how many tokens and what a cloud call is estimated to cost.</span>
        </div>
      {:else}
        <div
          class="chart"
          use:columnsChart={{
            cats: heads,
            series: [
              { name: "This computer", color: "var(--s2)", values: chartData.local },
              { name: "Turtle AI cloud", color: "var(--s1)", values: chartData.cloud },
            ],
            height: 180,
            format: "count",
            label: metric === "calls" ? "AI calls" : "Tokens",
          }}
        ></div>
      {/if}
    </section>

    <section class="panel">
      <h3>By feature</h3>
      <table class="tb-data" data-testid="by-feature">
        <thead><tr><th>Feature</th><th class="num">Calls</th><th class="num">This computer</th><th class="num">Cloud</th><th class="num">Tokens</th><th class="num">Est. cost</th></tr></thead>
        <tbody>
          {#each features as r (r.key)}
            <tr><td>{featureLabel(r.key)}</td><td class="num">{r.calls}</td><td class="num">{r.local}</td><td class="num">{r.cloud}</td><td class="num">{tokensLabel(r.tokens)}</td><td class="num">{r.cloud ? costLabel(r.costMicros) : "–"}</td></tr>
          {:else}
            <tr><td colspan="6" class="none">Nothing yet in the last {rangeLabel}.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>

    <section class="panel">
      <h3>By model</h3>
      <table class="tb-data" data-testid="by-model">
        <thead><tr><th>Model</th><th class="num">Calls</th><th class="num">Tokens</th><th class="num">Est. cost</th></tr></thead>
        <tbody>
          {#each models as r (r.key)}
            <tr><td>{r.key}{r.cloud ? " (cloud)" : ""}</td><td class="num">{r.calls}</td><td class="num">{tokensLabel(r.tokens)}</td><td class="num">{r.cloud ? costLabel(r.costMicros) : "–"}</td></tr>
          {:else}
            <tr><td colspan="4" class="none">Nothing yet in the last {rangeLabel}.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>

    <section class="panel">
      <h3>Recent calls</h3>
      <div class="scroll"><table class="tb-data calls" data-testid="recent">
        <thead><tr><th>When</th><th>What and where</th><th class="num">Tokens in / out</th><th class="num">Time</th><th>Result</th></tr></thead>
        <tbody>
          {#each u.recent as c, i (i)}
            <tr data-testid="recent-row">
              <td class="when">{whenLabel(c.at)}</td>
              <td><div class="what">{taskLabel(c.task)}<span class="where">{whereLabel(c)}</span></div></td>
              <td class="num">{c.tokensEstimated ? "~" : ""}{c.inputTokens.toLocaleString("en-US")} / {c.outputTokens.toLocaleString("en-US")}</td>
              <td class="num">{secondsLabel(c.millis)}</td>
              <td class="res">{#if c.ok}<span class="ok">Worked</span>{#if c.engine === "cloud" && c.costMicros}<span class="muted">&nbsp;· {costLabel(c.costMicros)}</span>{/if}{:else}<span class="bad">{ERROR[c.errorCode ?? ""] ?? "Didn't work"}</span>{/if}</td>
            </tr>
          {:else}
            <tr><td colspan="5" class="none">No AI calls yet.</td></tr>
          {/each}
        </tbody>
      </table></div>
    </section>

    <p class="muted foot">
      Golden keeps only when, which feature and model, token counts, time taken and whether it worked, in its encrypted database for two years. Never your questions, the answers or any figures. Tokens marked ~ are estimated from the text's length. Cloud cost is an estimate from the model's list price; your plan is charged in credits.
      {#if u.firstDay}Logged since {new Date(+u.firstDay.slice(0, 4), +u.firstDay.slice(5, 7) - 1, +u.firstDay.slice(8, 10)).toLocaleDateString("en-US", { month: "long", day: "numeric", year: "numeric" })}.{/if}
    </p>
    {#if u.recent.length}
      <div class="clear">
        {#if confirming}
          <span>Forget all AI usage history?</span>
          <button type="button" class="danger" onclick={clear}>Forget it</button>
          <button type="button" onclick={() => (confirming = false)}>Keep it</button>
        {:else}
          <button type="button" onclick={() => (confirming = true)}>Clear usage history</button>
        {/if}
      </div>
    {/if}
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</div>

<style>
  .usage { display: grid; gap: 14px; container-type: inline-size; }
  .bar { display: flex; justify-content: flex-end; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 10px; }
  .tile, .panel {
    background: var(--raised, var(--surface));
    box-shadow: var(--sheen, none), var(--elev-1, 0 0 0 transparent);
    border-radius: 16px;
  }
  .tile { display: grid; gap: 2px; padding: 12px 14px; min-width: 0; }
  .tile .lbl { font-size: 11.5px; color: var(--muted); }
  .tile .val { font-size: 22px; font-weight: 600; color: var(--ink); font-variant-numeric: tabular-nums; }
  .tile .sub { font-size: 11.5px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .panel { padding: 12px 14px; display: grid; gap: 8px; min-width: 0; }
  .panel h3 { margin: 0; font-size: 12.5px; font-weight: 600; color: var(--ink); }
  .phead { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .quiet {
    display: grid; gap: 4px; padding: 22px 18px; border-radius: 12px;
    background: var(--sunken, var(--hover)); box-shadow: var(--well, none);
    color: var(--muted); font-size: 12.5px;
  }
  .quiet b { color: var(--ink); font-weight: 600; }
  .chart { min-height: 180px; }
  .tb-data td.none { color: var(--muted); text-align: center; }
  .scroll { overflow-x: auto; }
  .calls td { height: auto; padding-top: 5px; padding-bottom: 5px; }
  .calls .when, .calls .res, .calls .num { white-space: nowrap; }
  .calls .what { display: grid; }
  .calls .where { color: var(--muted); font-size: 11.5px; }
  .ok { color: var(--ok); }
  .bad { color: var(--danger); }
  .muted { color: var(--muted); }
  .foot { font-size: 11.5px; margin: 0; line-height: 1.5; }
  .clear { display: flex; gap: 8px; align-items: center; font-size: 12.5px; }
  .clear .danger { color: var(--danger); }
  @container (max-width: 680px) { .tiles { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
