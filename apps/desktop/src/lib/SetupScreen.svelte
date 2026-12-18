<script lang="ts">
  // "Set up Golden": three stages, each built on the data imported before it. A stage lists a few
  // sections; each is found in the data or answered (I don't have any, Do it later, Done). Finishing
  // a stage shows its reveal and opens more of the sidebar. Left for later keeps a way back.
  import TbList from "../turtlebox/TbList.svelte";
  import type { Column } from "../turtlebox/tb-list";
  import { track } from "./dataChanges.svelte";
  import {
    SETUP_DONE,
    finishOnboardingStage,
    onboarding,
    setOnboardingAnswer,
    skipOnboarding,
    type Invoke,
    type Onboarding,
    type OnboardingSection,
  } from "./api";
  import Reveal from "./Reveal.svelte";

  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();

  let setup = $state<Onboarding | null>(null);
  let error = $state("");
  let busy = $state(false);
  /** The stage whose reveal is showing. */
  let reveal = $state<number | null>(null);

  $effect(() => {
    track("accounts", "transactions", "categories", "household", "settings");
    onboarding(invoke)
      .then((o) => {
        setup = o;
        error = "";
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  let stageNo = $derived(setup ? Math.min(setup.stage, 3) : 1);
  let current = $derived(setup?.stages.find((s) => s.n === stageNo) ?? null);
  let done = $derived((setup?.stage ?? 0) >= SETUP_DONE);
  const MINUTES = ["", "about 5 min", "about 4 min", "about 3 min"];
  const STATUS: Record<OnboardingSection["status"], string> = {
    found: "Found",
    open: "Not answered",
    none: "I don't have any",
    later: "Left for later",
    done: "Done",
  };

  async function run(p: Promise<Onboarding>) {
    busy = true;
    try {
      setup = await p;
      error = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  const answer = (s: OnboardingSection, a: "none" | "later" | "done" | null) => run(setOnboardingAnswer(s.key, a, invoke));
  async function finish() {
    if (!current) return;
    const n = current.n;
    await run(finishOnboardingStage(n, invoke));
    if (!error) reveal = n;
  }
  const skip = () => run(skipOnboarding(invoke));
  const columns: Column<OnboardingSection>[] = [
    { id: "title", label: "Section", cell: titleCell, nowrap: false, sortable: false },
    { id: "status", label: "Answer", cell: statusCell, width: "150px", sortable: false },
    { id: "act", label: "", cell: actCell, width: "330px", align: "right", sortable: false },
  ];
</script>

{#snippet titleCell(s: OnboardingSection)}
  <span class="sec-title">{s.title}</span><span class="sec-detail">{s.detail}</span>
{/snippet}
{#snippet statusCell(s: OnboardingSection)}
  <span class="chip" data-status={s.status}>{#if s.status === "found" || s.status === "done"}{"✓ "}{/if}{STATUS[s.status]}</span>
{/snippet}
{#snippet actCell(s: OnboardingSection)}
  <span class="acts">
    {#if s.status === "none" || s.status === "later" || s.status === "done"}
      <button type="button" class="link" disabled={busy} onclick={() => answer(s, null)} aria-label={`Change the answer for ${s.title}`}>Change</button>
    {:else}
      <button type="button" onclick={() => onnavigate?.(s.page)} aria-label={`${s.action}: ${s.title}`}>{s.action}</button>
      {#if s.status === "open"}
        <button type="button" disabled={busy} onclick={() => answer(s, "done")} aria-label={`${s.title} is done`}>Done</button>
        <button type="button" disabled={busy} onclick={() => answer(s, "none")} aria-label={`I don't have any ${s.title.toLowerCase()}`}>I don't have any</button>
        <button type="button" disabled={busy} onclick={() => answer(s, "later")} aria-label={`Do ${s.title.toLowerCase()} later`}>Do it later</button>
      {/if}
    {/if}
  </span>
{/snippet}

<div class="setup" data-testid="setup-screen">
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if setup}
    <ol class="stages" aria-label="Setup stages">
      {#each setup.stages as s (s.n)}
        <li class:on={!done && s.n === stageNo} class:past={done || s.n < stageNo} aria-current={!done && s.n === stageNo ? "step" : undefined}>
          <span class="num" aria-hidden="true">{done || s.n < stageNo ? "✓" : s.n}</span>
          <span><b>{s.title}</b><small>{done || s.n < stageNo ? "Done" : s.n === stageNo ? MINUTES[s.n] : "Next"}</small></span>
        </li>
      {/each}
    </ol>

    {#if done}
      <section class="tb-section">
        <p class="kicker">Setup is done</p>
        <h1>Everything in Golden is open</h1>
        <p class="blurb">Change any answer below, or pick up what you left for later.</p>
        <div class="foot">
          <button type="button" onclick={() => (reveal = 3)}>See your net worth again</button>
          <button type="button" class="primary" onclick={() => onnavigate?.("Overview")}>Go to Overview</button>
        </div>
      </section>
    {:else if current}
      <section class="tb-section" aria-labelledby="stage-title">
        <p class="kicker">Stage {current.n} of 3</p>
        <h1 id="stage-title">{current.title}</h1>
        <p class="blurb">{current.blurb}</p>
        <TbList rows={current.sections} {columns} key={(s) => s.key} label={`Stage ${current.n} sections`} noun={{ one: "section", many: "sections" }} search={false} density="comfortable" />
        <div class="foot">
          <button type="button" class="link skip" disabled={busy} onclick={skip} title="Open every screen now. Your answers are kept and setup stays in Settings.">Skip setup and open everything</button>
          <button type="button" class="primary" disabled={busy || !current.canFinish} title={current.whyNot ?? `Finish stage ${current.n} and see what Golden found`} onclick={finish}>
            {current.n === 3 ? "See your plan" : `Finish stage ${current.n}`}
          </button>
        </div>
      </section>
    {/if}

    {#if setup.later.length}
      <section class="tb-section" aria-labelledby="later-title" data-testid="left-for-later">
        <h2 id="later-title">Left for later · {setup.later.length}</h2>
        <ul class="later">
          {#each setup.later as s (s.key)}
            <li>
              <span><b>{s.title}</b><small>Stage {s.stage}</small></span>
              <span class="acts">
                <button type="button" onclick={() => onnavigate?.(s.page)} aria-label={`${s.action}: ${s.title}`}>{s.action}</button>
                <button type="button" class="link" disabled={busy} onclick={() => answer(s, null)} aria-label={`Answer ${s.title} now`}>Answer now</button>
              </span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {:else if !error}
    <p class="muted" role="status">Loading setup…</p>
  {/if}
</div>

{#if reveal !== null}
  <Reveal
    stage={reveal}
    {invoke}
    onclose={() => (reveal = null)}
    onnavigate={(p) => {
      reveal = null;
      onnavigate?.(p);
    }}
  />
{/if}

<style>
  .setup { display: flex; flex-direction: column; gap: 4px; }
  .stages { list-style: none; margin: 0 0 16px; padding: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
  .stages li { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 12px; background: var(--sunken); color: var(--muted); }
  .stages li.on { background: var(--accent-soft); color: var(--ink); box-shadow: inset 0 0 0 2px var(--accent); }
  .stages li.past { color: var(--body); }
  .stages b { display: block; font-size: 13px; font-weight: 600; }
  .stages small { font-size: 12px; }
  .num { width: 26px; height: 26px; flex: none; border-radius: 50%; display: grid; place-items: center; font-size: 12.5px; font-weight: 700; background: var(--raised-2); }
  .stages li.on .num { background: var(--ink); color: var(--accent); }
  .stages li.past .num { background: var(--ok); color: var(--on-ok); }
  .kicker { margin: 0 0 4px; font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  h1 { margin: 0 0 4px; }
  .blurb { margin: 0 0 14px; color: var(--body); }
  .sec-title { display: block; font-weight: 600; color: var(--ink); }
  .sec-detail { display: block; font-size: 12.5px; color: var(--muted); white-space: normal; }
  .chip { display: inline-flex; align-items: center; gap: 4px; font-size: 12px; padding: 2px 9px; border-radius: 999px; background: var(--sunken); color: var(--body); white-space: nowrap; }
  .chip[data-status="found"], .chip[data-status="done"] { background: var(--ok-soft); color: var(--ok); }
  .chip[data-status="later"] { background: var(--accent-soft); color: var(--ink); }
  .chip[data-status="open"] { background: transparent; box-shadow: inset 0 0 0 1px var(--line); color: var(--muted); }
  .acts { display: inline-flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; }
  .acts button { height: 28px; font-size: 12.5px; }
  .foot { display: flex; align-items: center; justify-content: flex-end; gap: 12px; margin-top: 16px; }
  .foot .skip { margin-right: auto; }
  .link { border: 0; background: none; height: auto; padding: 0; color: var(--muted); font-size: 12.5px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .link:hover:not(:disabled) { color: var(--ink); }
  .later { list-style: none; margin: 0; padding: 0; }
  .later li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .later small { display: block; color: var(--muted); font-size: 12px; }
  .err { color: var(--danger); }
  .muted { color: var(--muted); }
</style>
