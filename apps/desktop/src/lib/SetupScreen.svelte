<script lang="ts">
  // "Set up Golden": three stages, each built on the data imported before it. A stage lists a few
  // sections; each is found in the data or answered (I don't have any, Do it later, Done). Finishing
  // a stage shows its reveal and opens more of the sidebar. Left for later keeps a way back.
  import { track } from "./dataChanges.svelte";
  import {
    SETUP_DONE,
    backOnboardingStage,
    finishOnboardingStage,
    onboarding,
    setOnboardingAnswer,
    skipOnboarding,
    hideOnboarding,
    type Invoke,
    type Onboarding,
    type OnboardingSection,
  } from "./api";
  import Reveal from "./Reveal.svelte";
  import SetupImport from "./setup/SetupImport.svelte";
  import SetupPay from "./setup/SetupPay.svelte";
  import SetupSpending from "./setup/SetupSpending.svelte";
  import SetupTransfers from "./setup/SetupTransfers.svelte";
  import SetupHousehold from "./setup/SetupHousehold.svelte";
  import SetupHome from "./setup/SetupHome.svelte";
  import SetupWelcome from "./setup/SetupWelcome.svelte";
  import TbSectionList from "../turtlebox/TbSectionList.svelte";
  import TbStageBars from "../turtlebox/TbStageBars.svelte";
  import TbStepDots from "../turtlebox/TbStepDots.svelte";
  import TbLaterCard from "../turtlebox/TbLaterCard.svelte";
  import RevealedSoFar from "./setup/RevealedSoFar.svelte";
  import { FINISH, STEP_COPY } from "./setup/stepCopy";
  import { stageFill } from "../turtlebox/tb-setup.js";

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
  /** Back from the first step of a stage: the stage before, on its last step. */
  async function backStage() {
    if (!current || current.n < 2) return;
    const to = current.n - 1;
    walked = to;
    await run(backOnboardingStage(current.n, invoke));
    if (error) return;
    const prev = setup?.stages.find((s) => s.n === to);
    step = to === 1 ? "accounts" : (prev?.sections[prev.sections.length - 1]?.key ?? null);
  }
  async function skipStep(a: "none" | "later") {
    if (!section) return;
    await run(setOnboardingAnswer(section.key, a, invoke));
    if (at < steps.length - 1) step = steps[at + 1].key;
    else step = null;
  }
  /** How full the stage under way is: it fills as its steps go by (stage bars, turtlebox-ui). */
  let currentFill = $derived(section?.key === "accounts" ? (accountCount ? 0.7 : 0.05) : section ? stageFill(at, steps.length) : 0.05);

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
  /** Skip (or "Look around first"): open every screen and go look at them, starting on Overview. */
  async function skip() {
    await run(skipOnboarding(invoke));
    if (!error) onnavigate?.("Overview");
  }
  /** "I'm done with setup": Set up Golden leaves the sidebar (Settings > About brings it back). */
  async function doneWithSetup() {
    await run(hideOnboarding(true, invoke));
    if (!error) onnavigate?.("Overview");
  }
  /** Sections no one has answered yet, across all stages: setup was skipped or is still unfinished. */
  let unanswered = $derived(setup ? setup.stages.flatMap((s) => s.sections).filter((s) => s.status === "open").length : 0);
  /** The stage's first section still to do, for "Continue with". */
  let nextOpen = $derived(current?.sections.find((s) => s.status === "open" || s.status === "found") ?? null);
  let answered = $derived(current ? current.sections.filter((s) => s.status !== "open").length : 0);
  /** Golden finds sections in imported statements. */
  const ANSWERS = { found: "Found in your statements" };
  const REVEAL = ["", "everything you own, minus everything you owe", "where every dollar goes", "your net worth, back and forward"];
</script>

<div class="tb-setup" data-testid="setup-screen">
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if setup && welcome}
    <SetupWelcome onstart={startSetup} onlook={skip} />
  {:else if setup}
    <TbStageBars stages={setup.stages} current={stageNo} {done} {currentFill} />

    {#if done}
      <header class="tb-setup-head">
        <div>
          <p class="tb-setup-kicker">{unanswered ? "Setup isn't finished" : "Setup is done"}</p>
          <h1>Everything in Golden is open</h1>
          <p class="tb-setup-lede">{unanswered ? `Every screen is open. ${unanswered} ${unanswered === 1 ? "part of setup is" : "parts of setup are"} still to do: start any of them below, whenever you like.` : "Change any answer below, or pick up what you left for later."}</p>
        </div>
      </header>
      <div class="tb-setup-listview">
        <div class="tb-setup-main">
          {#each setup.stages as st (st.n)}
            <section class="tb-setup-card" aria-labelledby={`done-stage-${st.n}`}>
              <div class="tb-setup-cardhead">
                <div>
                  <p class="tb-setup-kicker">Stage {st.n} of 3</p>
                  <h2 id={`done-stage-${st.n}`} class="tb-setup-stage-title">{st.title}</h2>
                </div>
                <p class="tb-setup-tally">{st.sections.filter((x) => x.status !== "open").length} of {st.sections.length} sections answered</p>
              </div>
              <TbSectionList answers={ANSWERS} sections={st.sections} label={`Stage ${st.n} sections`} {busy} onstart={(x) => onnavigate?.(x.page)} onanswer={answer} />
            </section>
          {/each}
          <div class="tb-setup-foot">
            <span class="tb-setup-back"><button type="button" class="tb-setup-link quiet" disabled={busy} onclick={doneWithSetup} title="Take Set up Golden out of the sidebar. Bring it back any time from Settings, About.">I'm done with setup</button></span>
            {#if !unanswered}<button type="button" class="tb-setup-link" onclick={() => (reveal = 3)}>See your net worth again</button>{/if}
            <button type="button" class="tb-setup-go" onclick={() => onnavigate?.("Overview")}>Go to Overview</button>
          </div>
        </div>
        <div class="tb-setup-rail"><TbLaterCard items={setup?.later ?? []} {busy} onpick={(s) => answer(s, null)} /></div>
      </div>
    {:else if current && section && copy}
      <header class="tb-setup-head">
        <div>
          <p class="tb-setup-kicker">{steps.length === 1 ? `Stage ${current.n} of 3` : `Stage ${current.n} · ${current.n === 2 ? "Entry" : "Step"} ${at + 1} of ${steps.length}`}</p>
          <h1 id="step-title">{copy.title}</h1>
          <p class="tb-setup-lede">{copy.lede}</p>
        </div>
        <TbStepDots count={steps.length} {at} />
      </header>
      <section class="tb-setup-card" aria-labelledby="step-title" data-testid="setup-step" data-step={section.key}>
        {#if section.key === "accounts" || section.key === "banks" || section.key === "investments" || section.key === "loans"}
          <SetupImport {invoke} {onnavigate} bind:count={accountCount} />
        {:else if section.key === "pay"}<SetupPay {invoke} />
        {:else if section.key === "spending"}<SetupSpending {invoke} {onnavigate} />
        {:else if section.key === "transfers"}<SetupTransfers {invoke} {onnavigate} />
        {:else if section.key === "household"}<SetupHousehold {invoke} />
        {:else if section.key === "home"}<SetupHome {invoke} {onnavigate} />
        {:else}<p class="tb-setup-lede">{section.detail}</p><button type="button" onclick={() => onnavigate?.(section!.page)}>{section.action}</button>{/if}
      </section>
      <div class="tb-setup-foot">
        <span class="tb-setup-back">
          {#if at > 0}<button type="button" class="tb-setup-link quiet" onclick={() => (step = steps[at - 1].key)}>Back</button>
          {:else if current.n > 1}<button type="button" class="tb-setup-link quiet" disabled={busy} onclick={backStage}>Back to stage {current.n - 1}</button>{/if}
          <button type="button" class="tb-setup-link quiet" onclick={() => (step = null)}>All of stage {current.n}</button>
        </span>
        {#if section.key === "accounts"}
          <span class="tb-setup-hint">You can connect more banks any time from Banks.</span>
          <button type="button" class="tb-setup-go" disabled={busy || accountCount === 0} title={accountCount ? undefined : "Add at least one account first: everything else is built from it."} onclick={next}>
            {accountCount ? `Continue with ${accountCount} ${accountCount === 1 ? "account" : "accounts"}` : "Add an account to continue"}
          </button>
        {:else}
          {#if !section.found && copy.none}
            <button type="button" class="tb-setup-link" disabled={busy} onclick={() => skipStep("none")}>{copy.none}</button>
          {/if}
          <button type="button" class="tb-setup-link" disabled={busy} onclick={() => skipStep("later")}>Do it later</button>
          <button type="button" class="tb-setup-go" disabled={busy} onclick={next}>{last ? FINISH[current.n] : copy.go}</button>
        {/if}
      </div>
    {:else if current}
      <div class="tb-setup-listview">
        <div class="tb-setup-main">
          <header class="tb-setup-head">
            <div>
              <h1>Set up Golden</h1>
              <p class="tb-setup-lede">{["No stages", "One of three stages", "Two of three stages"][current.n - 1]} done. {current.blurb}</p>
            </div>
          </header>
          <section class="tb-setup-card" aria-labelledby="stage-title">
            <div class="tb-setup-cardhead">
              <div>
                <p class="tb-setup-kicker">Stage {current.n} of 3</p>
                <h2 id="stage-title" class="tb-setup-stage-title">{current.title}</h2>
              </div>
              <p class="tb-setup-tally">{answered} of {current.sections.length} sections answered<br />Reveal: {REVEAL[current.n]}</p>
            </div>
            <TbSectionList answers={ANSWERS} sections={current.sections} label={`Stage ${current.n} sections`} {busy} onstart={(s) => (step = stepKey(s.key))} onanswer={answer} />
            <div class="tb-setup-cardfoot">
              {#if nextOpen}
                <button type="button" class="tb-setup-go" onclick={() => (step = stepKey(nextOpen!.key))}>Continue with {nextOpen.title}</button>
                <span class="tb-setup-hint">Leave the rest for later and you still get the reveal.</span>
              {/if}
              <button type="button" class={nextOpen ? "tb-setup-link tb-setup-finish" : "tb-setup-go"} disabled={busy || !current.canFinish} title={current.whyNot ?? `Finish stage ${current.n} and see what Golden found`} onclick={finish}>
                {current.n === 3 ? "See your plan" : `Finish stage ${current.n}`}
              </button>
            </div>
          </section>
          <div class="tb-setup-foot">
            <span class="tb-setup-back"><button type="button" class="tb-setup-link quiet" disabled={busy} onclick={skip} title="Open every screen now. Your answers are kept and Set up Golden stays in the sidebar.">Skip setup and open everything</button><button type="button" class="tb-setup-link quiet" disabled={busy} onclick={doneWithSetup} title="Open every screen and take Set up Golden out of the sidebar. Bring it back any time from Settings, About.">I'm done with setup</button></span>
          </div>
        </div>
        <div class="tb-setup-rail">
          <TbLaterCard items={setup?.later ?? []} {busy} onpick={(s) => answer(s, null)} />
          <RevealedSoFar stage={current.n} {invoke} onopen={(n) => (reveal = n)} />
        </div>
      </div>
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
  /* The frame (stage bars, heading, card, buttons, list view and rail) is turtlebox-ui's css/setup.css. */
  .err { color: var(--danger); }
  .muted { color: var(--muted); }
</style>
