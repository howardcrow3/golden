<script lang="ts">
  import { onMount } from "svelte";
  import { ask, askChanges, decideAskBatch, type AskAnswer, type ChangeBatch, type Invoke } from "./api";
  import { formatCents } from "./money";
  import EngineChip from "./EngineChip.svelte";
  import { loadFocus, orderExamples } from "./focus";
  import AiNoticeBanner from "./AiNoticeBanner.svelte";
  import { TOUR, nextStop } from "./tour";
  import { looksLikeChangeRequest } from "./askChanges";

  let { invoke, compact = false, onnavigate, start = "" }: { invoke?: Invoke; compact?: boolean; onnavigate?: (page: string) => void; start?: string } = $props();
  /** The tour stop being shown, or null when no tour is running. */
  let stop = $state<number | null>(null);

  async function tourAt(i: number | null) {
    stop = i;
    if (i !== null) await go(TOUR[i].question);
  }
  type Turn = { question: string; answer?: AskAnswer; batch?: ChangeBatch; picked?: string[]; outcome?: string };
  let text = $state("");
  let turns = $state<Turn[]>([]);
  let busy = $state(false);
  let error = $state("");
  let asked = $state(0);

  const examples = orderExamples([
    "How much did I spend last month?",
    "What did I earn this year?",
    "How much did I save last quarter?",
    "What is my net worth?",
    "Tidy up my categories and budgets",
  ], loadFocus());

  async function decide(i: number, all: boolean) {
    const t = turns[i];
    if (!t.batch) return;
    busy = true;
    error = "";
    try {
      const ids = all ? t.batch.proposals.map((p) => p.id) : (t.picked ?? []);
      const o = await decideAskBatch(t.batch.id, ids, invoke);
      turns[i] = { ...t, outcome: `Approved ${o.approved}, skipped ${o.declined}.` + (o.failed.length ? ` Couldn't make ${o.failed.length}: ${o.failed.join("; ")}` : "") };
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function toggle(i: number, id: string, on: boolean) {
    const t = turns[i];
    const picked = new Set(t.picked ?? []);
    if (on) picked.add(id);
    else picked.delete(id);
    turns[i] = { ...t, picked: [...picked] };
  }

  // Opened from the command palette with a question: ask it straight away.
  onMount(() => {
    if (start.trim()) void go(start);
  });

  async function go(q: string) {
    const question = q.trim();
    if (!question) return;
    busy = true;
    error = "";
    try {
      const b = looksLikeChangeRequest(question) ? await askChanges(question, invoke).catch(() => null) : null;
      if (b && Array.isArray(b.proposals) && b.proposals.length) {
        turns = [...turns, { question, batch: b, picked: b.proposals.map((p) => p.id) }];
      } else {
        turns = [...turns, { question, answer: await ask(question, invoke) }];
      }
      text = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
      asked++;
    }
  }
</script>

{#if !compact}<h1>Ask</h1>{/if}
{#if !compact}<p class="sub">Ask about your own numbers in plain words. Every figure comes straight from your statements, and the transactions behind it are listed.</p>{/if}

<div class="ask" class:compact>
<div class="tb-thread">
{#each turns as t, i}
  {#if t.batch}
  <section class="turn" data-testid="change-batch">
    <div class="tb-msg-u">{t.question}</div>
    <div class="tb-msg-a">
      <p class="msg">{t.batch.intro}</p>
      <ul class="changes">
        {#each t.batch.proposals as p (p.id)}
          <li><label><input type="checkbox" checked={t.picked?.includes(p.id)} disabled={!!t.outcome} onchange={(e) => toggle(i, p.id, (e.currentTarget as HTMLInputElement).checked)} /> {p.summary}</label></li>
        {/each}
      </ul>
      {#if t.outcome}
        <p class="msg" role="status">{t.outcome}</p>
      {:else}
        <button type="button" onclick={() => decide(i, true)} disabled={busy}>Approve all</button>
        <button type="button" onclick={() => decide(i, false)} disabled={busy}>Approve {t.picked?.length ?? 0} selected</button>
      {/if}
    </div>
  </section>
  {:else if t.answer}
  <section class="turn" data-testid="answer">
    <div class="tb-msg-u">{t.question}</div>
    <div class="tb-msg-a">
    <p class="msg">{t.answer.text}</p>
    {#if t.answer.behind.length}
      <details>
        <summary>The transactions behind this ({t.answer.behind.length})</summary>
        <ul>
          {#each t.answer.behind as r}
            <li data-testid="behind">{r.day} · {r.payee} · {r.account} · <span class="num">{formatCents(r.amountCents)}</span>{#if r.category} · {r.category}{/if}</li>
          {/each}
        </ul>
      </details>
    {/if}
    </div>
  </section>
  {/if}
{/each}
</div>

{#if stop !== null}
  <div class="tour" data-testid="tour">
    <strong>Tour {stop + 1} of {TOUR.length}: {TOUR[stop].title}</strong>
    <p>{TOUR[stop].tip}</p>
    {#if onnavigate}<button type="button" class="link" onclick={() => onnavigate?.(TOUR[stop!].page)}>Open {TOUR[stop].page}</button>{/if}
    {#if nextStop(stop) !== null}
      <button type="button" onclick={() => tourAt(nextStop(stop!))} disabled={busy}>Next</button>
    {:else}
      <button type="button" onclick={() => tourAt(null)}>Done</button>
    {/if}
    <button type="button" class="link" onclick={() => tourAt(null)}>End tour</button>
  </div>
{/if}

<form class="tb-composer" onsubmit={(e) => { e.preventDefault(); go(text); }}>
  <input bind:value={text} aria-label="Question" placeholder={compact ? "Ask about your money" : "How much did I spend on dining out last month?"} />
  <button type="submit" class="tb-send" disabled={busy || !text.trim()}>{busy ? "Looking…" : "Ask"}</button>
</form>
<EngineChip {invoke} />
{#if asked}<AiNoticeBanner {invoke} refresh={asked} />{/if}
<div class="tb-sugs">
  {#if stop === null && !compact}<button type="button" class="tb-sug" onclick={() => tourAt(0)} disabled={busy}>Show me around with my own numbers</button>{/if}
  {#each examples as ex}<button type="button" class="tb-sug" onclick={() => go(ex)} disabled={busy}>{ex}</button>{/each}
</div>
{#if error}<p class="err" role="alert">{error}</p>{/if}
</div>

<style>
  .sub { color: var(--muted); margin: 0 0 20px; }
  .tb-thread { margin-bottom: 16px; }
  .tb-composer { margin-bottom: 10px; }
  .tb-sugs { margin-bottom: 16px; }
  .tour { border: 1px solid var(--line, #ddd); border-radius: 8px; padding: 10px 12px; margin-bottom: 12px; font-size: 13px; }
  .tour p { margin: 4px 0 8px; color: var(--muted); }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .changes { list-style: none; padding: 0; margin: 6px 0 10px; font-size: 13px; }
  .changes li { padding: 3px 0; }
  .turn { display: grid; gap: 10px; }
  .msg { font-size: 14px; }
  summary { color: var(--muted); font-size: 12.5px; cursor: pointer; }
  ul { padding-left: 18px; }
  .compact .msg { font-size: 13px; }
  .compact .tb-msg-a { font-size: 13px; }
  .compact .tb-sugs { margin-bottom: 8px; }
</style>
