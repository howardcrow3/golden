<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Settings, AI: the permanent home of the choice made at setup, a Local/Cloud switch per
  // feature, keeping personal details out of what is sent, and the shared credit meter.
  import AiChoice from "./AiChoice.svelte";
  import CloudConsent from "./CloudConsent.svelte";
  import ModelDownload from "./ModelDownload.svelte";
  import AiNoticeBanner from "./AiNoticeBanner.svelte";
  import { FEATURES, creditLine, creditPercent, engineOf, withEngine } from "./ai";
  import {
    aiCloudStatus,
    aiSettings,
    DEFAULT_PRICING,
    getPricing,
    openCheckout,
    setAiSettings,
    type AiFeature,
    type AiSettings,
    type AiSettingsInput,
    type CloudStatus,
    type Invoke,
    type Pricing,
  } from "./api";
  import { formatCents } from "./money";

  let { invoke }: { invoke?: Invoke } = $props();
  let s = $state<AiSettings | null>(null);
  let choice = $state<"" | "local" | "cloud" | "off">("");
  let cloud = $state<CloudStatus | null>(null);
  let pricing = $state<Pricing>(DEFAULT_PRICING);
  let asking = $state(false);
  let error = $state("");
  let note = $state("");
  let refresh = $state(0);

  $effect(() => {
    aiSettings(invoke)
      .then((v) => {
        s = v;
        choice = v.mode;
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
    getPricing(invoke).then((p) => (pricing = p));
  });
  $effect(() => {
    track("settings");
    if (s?.mode === "cloud") loadCloud();
  });

  async function loadCloud() {
    try {
      cloud = await aiCloudStatus(invoke);
    } catch {
      cloud = null;
    }
  }

  async function save(input: Partial<AiSettingsInput>) {
    if (!s) return;
    error = "";
    note = "";
    try {
      const mode = (input.mode ?? (s.mode || "local")) as AiSettingsInput["mode"];
      s = await setAiSettings({ minimize: s.minimize, features: s.features, ...input, mode }, invoke);
      choice = s.mode;
      refresh++;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      choice = s.mode;
    }
  }

  function picked(v: "local" | "cloud" | "off") {
    if (v === "cloud" && !s?.consented) asking = true;
    else save({ mode: v });
  }

  function setFeature(f: AiFeature, engine: "local" | "cloud") {
    if (s) save({ features: withEngine(s, f, engine) });
  }

  async function addOn() {
    error = "";
    try {
      await openCheckout("plaid", invoke);
      note = "Checkout opened in your browser. After you pay, open the link in your licence email and Turtle AI turns on.";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  let needsPlan = $derived(!!cloud && cloud.mode !== "unreachable" && (cloud.plan === "trial" || cloud.plan === "" || cloud.notice?.kind === "no_plan"));
  let yearly = $derived(pricing.plaidYearlyCents > 0 ? ` or ${formatCents(pricing.plaidYearlyCents)} a year` : "");
</script>

<h1>AI</h1>
<p class="sub">Used by Ask, What if, transaction categories, and plan explanations and suggestions.</p>
{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if note}<p role="status">{note}</p>{/if}

{#if s}
  <AiChoice bind:value={choice} onchange={picked} cloudNote={s.mode === "cloud" ? "Turtle AI · 1,000 credits a month" : "50 free credits, then Turtle AI"} cloudTag={s.consented ? "" : "50 free credits"} />

  {#if s.mode === "cloud"}
    <AiNoticeBanner {invoke} {refresh} />
    <section class="card" aria-label="Use cloud for">
      <h2>Use cloud for</h2>
      {#each FEATURES as f (f.key)}
        <div class="row">
          <div class="l"><b>{f.title}</b><small>{f.sends}</small></div>
          <div class="seg" role="group" aria-label={f.title}>
            <button type="button" aria-pressed={engineOf(s, f.key) === "local"} onclick={() => setFeature(f.key, "local")}>Local</button>
            <button type="button" aria-pressed={engineOf(s, f.key) === "cloud"} onclick={() => setFeature(f.key, "cloud")}>Cloud</button>
          </div>
        </div>
      {/each}
    </section>

    <section class="card">
      <div class="row">
        <div class="l"><b>Keep personal details out of the cloud</b><small>Household names become "Person A" and back again in the answer. Email addresses and phone and card numbers are replaced before sending.</small></div>
        <div class="seg" role="group" aria-label="Keep personal details out of the cloud">
          <button type="button" aria-pressed={!s.minimize} onclick={() => save({ minimize: false })}>Off</button>
          <button type="button" aria-pressed={s.minimize} onclick={() => save({ minimize: true })}>On</button>
        </div>
      </div>
    </section>

    <section class="card meter-card" data-testid="credits">
      {#if cloud?.credits}
        <div class="meta"><b>Cloud credits this month</b><span>{creditLine(cloud.credits)}</span></div>
        <div class="meter"><i style={`width:${creditPercent(cloud.credits)}%`}></i></div>
      {:else if cloud && !cloud.hasLicence}
        <div class="meta"><b>Cloud credits</b><span>Turtle AI cloud needs a Golden licence. Until then AI runs on this computer.</span></div>
      {:else if cloud?.mode === "unreachable"}
        <div class="meta"><b>Cloud credits</b><span>Turtle AI cloud isn't reachable right now, so AI runs on this computer.</span></div>
      {:else if cloud?.problem}
        <div class="meta"><b>Cloud credits</b><span>{cloud.problem}</span></div>
      {:else}
        <div class="meta"><b>Cloud credits</b><span>Shown after the first cloud answer.</span></div>
      {/if}
      <div class="meta"><span>Shared with CeeVee on the same account</span><span>When credits run out, AI switches to this computer until the month resets</span></div>
    </section>

    {#if needsPlan}
      <section class="card addon" data-testid="addon">
        <h2>Add Turtle AI</h2>
        <p>One subscription for automatic bank updates in Golden and cloud AI in Golden and CeeVee, with 1,000 credits a month: {formatCents(pricing.plaidCents)} a month{yearly}, billed on top of your Golden purchase. Cancel any time and AI keeps working on this computer.</p>
        <button type="button" class="primary" disabled={!pricing.plaidCheckoutUrl} onclick={addOn}>Continue to checkout</button>
        {#if !pricing.plaidCheckoutUrl}<span class="hint">Purchasing opens soon.</span>{/if}
      </section>
    {/if}
    <p class="fine">A typical answer uses about 1 credit. Cloud AI sends only what each feature needs to ai.turtlebox.studio, on Amazon Web Services in the US, and nothing is kept after the reply.</p>
  {/if}

  {#if s.mode === "local" || s.mode === "cloud"}
    <ModelDownload {invoke} cloud={s.mode === "cloud"} />
  {/if}
{/if}

{#if asking}
  <CloudConsent
    minimize={s?.minimize ?? true}
    onaccept={(minimize) => {
      asking = false;
      save({ mode: "cloud", consent: true, minimize });
    }}
    oncancel={() => {
      asking = false;
      choice = s?.mode ?? "";
    }}
  />
{/if}

<style>
  .sub { color: var(--body); margin-top: 0; }
  .card { margin: 12px 0; display: grid; gap: 4px; }
  .card h2 { margin: 0 0 4px; font-size: 14px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 8px 0; border-top: 1px solid var(--grid); flex-wrap: wrap; }
  .card h2 + .row, .card > .row:first-child { border-top: 0; }
  .l { display: grid; min-width: 0; flex: 1; }
  .l b { font-weight: 500; }
  .l small { color: var(--muted); font-size: 12.5px; }
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: var(--r-sm); overflow: hidden; }
  .seg button { border: 0; border-radius: 0; height: 28px; padding: 0 12px; background: var(--surface); color: var(--body); font-size: 12.5px; }
  .seg button + button { border-left: 1px solid var(--line); }
  .seg button[aria-pressed="true"] { background: var(--ink); color: var(--on-ink); }
  .meter { height: 8px; border-radius: var(--r-pill); background: var(--hover); overflow: hidden; margin: 6px 0; }
  .meter i { display: block; height: 100%; background: var(--accent); }
  .meta { display: flex; justify-content: space-between; gap: 8px; font-size: 12.5px; color: var(--body); flex-wrap: wrap; font-variant-numeric: tabular-nums; }
  .meta b { color: var(--ink); }
  .addon p { margin: 0 0 8px; color: var(--body); }
  .hint, .fine { color: var(--muted); font-size: 12.5px; }
  .err { color: var(--danger); }
</style>
