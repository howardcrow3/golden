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
  import SetupImport from "./setup/SetupImport.svelte";
  import SetupPay from "./setup/SetupPay.svelte";
  import SetupBills from "./setup/SetupBills.svelte";
  import SetupSpending from "./setup/SetupSpending.svelte";
  import SetupTransfers from "./setup/SetupTransfers.svelte";
  import SetupHousehold from "./setup/SetupHousehold.svelte";
  import SetupHome from "./setup/SetupHome.svelte";
  import SetupWelcome from "./setup/SetupWelcome.svelte";
  import { FINISH, STEP_COPY, stageFill } from "./setup/stepCopy";

  let { invoke, onnavigate, onsettings }: { invoke?: Invoke; onnavigate?: (page: string) => void; onsettings?: (tab: string) => void } = $props();

  let setup = $state<Onboarding | null>(null);
  let error = $state("");
  let busy = $state(false);
  /** The stage whose reveal is showing. */
  let reveal = $state<number | null>(null);
  /** The section being walked through, one screen at a time; null shows the stage's list. */
  let step = $state<string | null>(null);
  /** Which stage the guided walk last started, so a new stage starts on its first section. */
  let walked = 0;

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
  // Each stage opens on its first section, one screen at a time (the list is one click away).
  // Stage 1 is one screen (as in the mocks): banks, investments and loans all come in the same way.
  let steps = $derived.by((): OnboardingSection[] => {
    if (!current) return [];
    if (current.n !== 1) return current.sections;
    const first = current.sections[0];
    if (!first) return [];
    const found = current.sections.some((s) => s.found);
    return [{ ...first, key: "accounts", title: "Add your accounts", found, status: found ? "found" : "open" }];
  });
  const stepKey = (key: string) => (current?.n === 1 ? "accounts" : key);
  $effect(() => {
    if (!current || done || reveal !== null || walked === current.n) return;
    walked = current.n;
    step = steps[0]?.key ?? null;
  });
  /** How many bills the bills step lists, for its button ("Keep these 10"). */
  let billCount = $state(0);
  /** How many accounts are in, for stage 1's button. */
  let accountCount = $state(0);
  /** First open: the welcome card, until "Add your accounts" or once anything is in. */
  const WELCOMED = "golden.setup.welcomed";
  let welcomed = $state(((): boolean => {
    try {
      return localStorage.getItem(WELCOMED) === "1";
    } catch {
      return false;
    }
  })());
  function startSetup() {
    welcomed = true;
    try {
      localStorage.setItem(WELCOMED, "1");
    } catch {
      /* shown again next time, no harm */
    }
  }
  let welcome = $derived(!welcomed && !!setup && setup.stage === 1 && !!current && current.sections.every((s) => s.status === "open"));
  let at = $derived(steps.findIndex((s) => s.key === step));
  let section = $derived(at >= 0 ? steps[at] : null);
  let copy = $derived(section ? (STEP_COPY[section.key] ?? { title: section.title, lede: section.detail, go: "Continue" }) : null);
  let last = $derived(at === steps.length - 1);
  async function next() {
    if (!section || !current) return;
    if (section.key === "accounts") {
      // Whatever didn't turn up (no loan statements yet, say) waits under Left for later.
      for (const s of current.sections) if (s.status === "open") await run(setOnboardingAnswer(s.key, "later", invoke));
      if (!error) await finish();
      return;
    }
    if (section.status === "open") await run(setOnboardingAnswer(section.key, "done", invoke));
    if (at < steps.length - 1) step = steps[at + 1].key;
    else if (current.canFinish) await finish();
    else step = null;
  }
  async function skipStep(a: "none" | "later") {
    if (!section) return;
    await run(setOnboardingAnswer(section.key, a, invoke));
    if (at < steps.length - 1) step = steps[at + 1].key;
    else step = null;
  }
  /** How full each stage's bar is: done stages are full, the current one fills as its steps go by. */
  function fill(n: number): number {
    if (done || n < stageNo) return 1;
    if (n > stageNo) return 0;
    if (section?.key === "accounts") return accountCount ? 0.7 : 0.05;
    return section ? stageFill(at, steps.length) : 0.05;
  }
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
    // The reveal goes up first, so the next stage's first step waits until it closes.
    reveal = n;
    await run(finishOnboardingStage(n, invoke));
    if (error) reveal = null;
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
      <button type="button" onclick={() => (step = stepKey(s.key))} aria-label={`${s.action}: ${s.title}`}>{s.action}</button>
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
  {#if setup && welcome}
    <SetupWelcome onstart={startSetup} onlook={skip} />
  {:else if setup}
    <ol class="bars" aria-label="Setup stages">
      {#each setup.stages as s (s.n)}
        {@const past = done || s.n < stageNo}
        {@const on = !done && s.n === stageNo}
        <li class:on class:past aria-current={on ? "step" : undefined}>
          <span class="bar" style={`--fill: ${Math.round(fill(s.n) * 100)}%`} aria-hidden="true"></span>
          <span class="bl">{s.n} · {s.title}<span class="sr">{past ? ", done" : on ? ", under way" : ""}</span></span>
        </li>
      {/each}
    </ol>

    {#if done}
      <header class="head">
        <div>
          <p class="kicker">Setup is done</p>
          <h1>Everything in Golden is open</h1>
          <p class="lede">Change any answer below, or pick up what you left for later.</p>
        </div>
      </header>
      <div class="foot">
        <button type="button" class="link" onclick={() => (reveal = 3)}>See your net worth again</button>
        <button type="button" class="go" onclick={() => onnavigate?.("Overview")}>Go to Overview</button>
      </div>
    {:else if current && section && copy}
      <header class="head">
        <div>
          <p class="kicker">{steps.length === 1 ? `Stage ${current.n} of 3` : `Stage ${current.n} · ${current.n === 2 ? "Entry" : "Step"} ${at + 1} of ${steps.length}`}</p>
          <h1 id="step-title">{copy.title}</h1>
          <p class="lede">{copy.lede}</p>
        </div>
        {#if steps.length > 1}
          <span class="dots" aria-label={`Step ${at + 1} of ${steps.length}`}>
            {#each steps as s, i (s.key)}<span class:past={i < at} class:on={i === at}></span>{/each}
          </span>
        {/if}
      </header>
      <section class="stepcard" aria-labelledby="step-title" data-testid="setup-step" data-step={section.key}>
        {#if section.key === "accounts" || section.key === "banks" || section.key === "investments" || section.key === "loans"}
          <SetupImport {invoke} {onnavigate} bind:count={accountCount} />
        {:else if section.key === "pay"}<SetupPay {invoke} />
        {:else if section.key === "bills"}<SetupBills {invoke} {onnavigate} bind:count={billCount} />
        {:else if section.key === "spending"}<SetupSpending {invoke} {onnavigate} />
        {:else if section.key === "transfers"}<SetupTransfers {invoke} {onnavigate} />
        {:else if section.key === "household"}<SetupHousehold {invoke} />
        {:else if section.key === "home"}<SetupHome {invoke} />
        {:else}<p class="lede">{section.detail}</p><button type="button" onclick={() => onnavigate?.(section!.page)}>{section.action}</button>{/if}
      </section>
      <div class="foot">
        <span class="back">
          {#if at > 0}<button type="button" class="link quiet" onclick={() => (step = steps[at - 1].key)}>Back</button>{/if}
          <button type="button" class="link quiet" onclick={() => (step = null)}>All of stage {current.n}</button>
        </span>
        {#if section.key === "accounts"}
          <span class="hint">You can connect more banks any time from Banks.</span>
          <button type="button" class="go" disabled={busy || accountCount === 0} title={accountCount ? undefined : "Add at least one account first: everything else is built from it."} onclick={next}>
            {accountCount ? `Continue with ${accountCount} ${accountCount === 1 ? "account" : "accounts"}` : "Add an account to continue"}
          </button>
        {:else}
          {#if !section.found && copy.none}
            <button type="button" class="link" disabled={busy} onclick={() => skipStep("none")}>{copy.none}</button>
          {/if}
          <button type="button" class="link" disabled={busy} onclick={() => skipStep("later")}>Do it later</button>
          <button type="button" class="go" disabled={busy} onclick={next}>{last ? FINISH[current.n] : section.key === "bills" && billCount ? `Keep these ${billCount}` : copy.go}</button>
        {/if}
      </div>
    {:else if current}
      <header class="head">
        <div>
          <p class="kicker">Stage {current.n} of 3</p>
          <h1 id="stage-title">{current.title}</h1>
          <p class="lede">{current.blurb}</p>
        </div>
      </header>
      <section class="stepcard" aria-labelledby="stage-title">
        <TbList rows={current.sections} {columns} key={(s) => s.key} label={`Stage ${current.n} sections`} noun={{ one: "section", many: "sections" }} search={false} density="comfortable" />
      </section>
      <div class="foot">
        <span class="back"><button type="button" class="link quiet" disabled={busy} onclick={skip} title="Open every screen now. Your answers are kept and setup stays in Settings.">Skip setup and open everything</button></span>
        <button type="button" class="go" disabled={busy || !current.canFinish} title={current.whyNot ?? `Finish stage ${current.n} and see what Golden found`} onclick={finish}>
          {current.n === 3 ? "See your plan" : `Finish stage ${current.n}`}
        </button>
      </div>
    {/if}

    {#if setup.later.length}
      <section class="stepcard" aria-labelledby="later-title" data-testid="left-for-later">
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
  /* The setup frame, as in the onboarding mocks: three stage bars, a question with a sentence under
     it and step dots, the step in one wide card, and the buttons under the card, bottom right. */
  .setup { display: flex; flex-direction: column; gap: 22px; min-height: calc(100vh - 56px); }
  .bars { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  .bars li { display: flex; flex-direction: column; gap: 7px; }
  .bar { height: 6px; border-radius: 3px; background: linear-gradient(90deg, var(--accent) var(--fill), var(--sunken) var(--fill)); }
  .bars li.past .bar { background: var(--ok); }
  .bl { font-size: 12px; font-weight: 600; color: var(--muted); }
  .bars li.on .bl { color: var(--ink); }
  .bars li.past .bl { color: var(--ok); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  .head { display: flex; justify-content: space-between; align-items: flex-end; gap: 20px; }
  .head > div { display: flex; flex-direction: column; gap: 6px; }
  .kicker { margin: 0; font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  h1 { margin: 0; font-size: 28px; font-weight: 700; letter-spacing: -0.01em; text-transform: none; }
  .lede { margin: 0; font-size: 14.5px; line-height: 1.5; color: var(--body); max-width: 620px; }
  .dots { display: flex; gap: 5px; flex: none; }
  .dots span { width: 26px; height: 6px; border-radius: 3px; background: var(--sunken); }
  .dots span.past { background: var(--ok); }
  .dots span.on { background: var(--accent); }
  .stepcard { background: var(--raised); border-radius: 20px; box-shadow: var(--sheen), var(--elev-1); padding: 22px 24px; display: flex; flex-direction: column; gap: 14px; container-type: inline-size; }
  .stepcard h2 { margin: 0; font-size: 16px; text-transform: none; letter-spacing: 0; }
  .sec-title { display: block; font-weight: 600; color: var(--ink); }
  .sec-detail { display: block; font-size: 12.5px; color: var(--muted); white-space: normal; }
  .chip { display: inline-flex; align-items: center; gap: 4px; font-size: 12px; padding: 2px 9px; border-radius: 999px; background: var(--sunken); color: var(--body); white-space: nowrap; }
  .chip[data-status="found"], .chip[data-status="done"] { background: var(--ok-soft); color: var(--ok); }
  .chip[data-status="later"] { background: var(--accent-soft); color: var(--ink); }
  .chip[data-status="open"] { background: transparent; box-shadow: inset 0 0 0 1px var(--line); color: var(--muted); }
  .acts { display: inline-flex; flex-wrap: wrap; justify-content: flex-end; gap: 6px; }
  .acts button { height: 28px; font-size: 12.5px; }
  .foot { display: flex; align-items: center; justify-content: flex-end; gap: 16px; margin-top: auto; }
  .foot .back { margin-right: auto; display: inline-flex; gap: 16px; }
  .link { align-self: center; border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13.5px; font-weight: 400; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .link.quiet { color: var(--muted); font-size: 12.5px; }
  .link:hover:not(:disabled) { color: var(--ink); background: none; }
  .go { display: inline-flex; align-items: center; min-height: 46px; height: auto; padding: 0 22px; border: 0; border-radius: 999px; background: var(--ink); color: var(--raised); box-shadow: none; font-size: 14.5px; font-weight: 600; cursor: pointer; }
  .go:hover:not(:disabled) { background: var(--ink); opacity: .9; }
  .go:disabled { opacity: .45; cursor: default; }
  .hint { font-size: 13px; color: var(--muted); }
  .later { list-style: none; margin: 0; padding: 0; }
  .later li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .later small { display: block; color: var(--muted); font-size: 12px; }
  .err { color: var(--danger); }
  .muted { color: var(--muted); }
</style>
