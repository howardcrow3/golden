<script lang="ts">
  import PlanSetupGate from "./lib/PlanSetupGate.svelte";
  import { track } from "./lib/dataChanges.svelte";
  import Overview from "./lib/Overview.svelte";
  import TaxCalculator from "./lib/TaxCalculator.svelte";
  import Retirement from "./lib/Retirement.svelte";
  import SimulatedFutures from "./lib/SimulatedFutures.svelte";
  import PlanVsActual from "./lib/PlanVsActual.svelte";
  import Documents from "./lib/Documents.svelte";
  import Transactions from "./lib/Transactions.svelte";
  import WhatIf from "./lib/WhatIf.svelte";
  import Banks from "./lib/Banks.svelte";
  import NetWorth from "./lib/NetWorth.svelte";
  import AllAccounts from "./lib/AllAccounts.svelte";
  import AddPicker from "./lib/AddPicker.svelte";
  import { announceAdded, closeAddPicker, picker } from "./lib/addPickerState.svelte";
  import CashFlowScreen from "./lib/CashFlowScreen.svelte";
  import BudgetScreen from "./lib/BudgetScreen.svelte";
  import CategoriesScreen from "./lib/CategoriesScreen.svelte";
  import RecurringScreen from "./lib/RecurringScreen.svelte";
  import GoalsScreen from "./lib/GoalsScreen.svelte";
  import InvestmentsScreen from "./lib/InvestmentsScreen.svelte";
  import LoansScreen from "./lib/LoansScreen.svelte";
  import SuggestionsScreen from "./lib/SuggestionsScreen.svelte";
  import Reports from "./lib/Reports.svelte";
  import Survivor from "./lib/Survivor.svelte";
  import PlanExplore from "./lib/PlanExplore.svelte";
  import EstateDocuments from "./lib/EstateDocuments.svelte";
  import SideNav from "./lib/SideNav.svelte";
  import SetupScreen from "./lib/SetupScreen.svelte";
  import { SETUP_PAGE } from "./lib/onboarding";
  import { PAGES, defaultTab, isPage, type NavItem, type Page } from "./lib/navTree";
  import ChatDock from "./lib/ChatDock.svelte";
  import Settings, { type SettingsTab } from "./lib/Settings.svelte";
  import Ask from "./lib/Ask.svelte";
  import AccountMenu from "./lib/AccountMenu.svelte";
  import DownloadsPanel from "./lib/DownloadsPanel.svelte";
  import { modelDownload } from "./lib/downloads.svelte";
  import PrivacyBadge from "./lib/PrivacyBadge.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import SuggestionBanner from "./lib/SuggestionBanner.svelte";
  import TermsGate from "./lib/TermsGate.svelte";
  import AiSetup from "./lib/AiSetup.svelte";
  import CommandPalette from "./lib/CommandPalette.svelte";
  import type { Command } from "./lib/paletteCommands";
  import { needsAcceptance } from "./lib/terms";
  import { NAVIGATE_EVENT, settingsTab } from "./lib/goTo";
  import { aiSettings, backUpNow, onboarding, SETUP_DONE, savedViews, type SavedView, feedbackAvailable, inTauri, licenseStatus, onLicenseLink, termsAcceptance, type Invoke, type LicenseStatus } from "./lib/api";

  let { invoke }: { invoke?: Invoke } = $props();
  import { setHideAmounts } from "./lib/money";
  import { maskAmounts } from "./lib/maskAmounts";

  const pages = PAGES;
  let page = $state<Page>("Overview");
  /** The tab a sidebar item opened, on screens that have tabs. */
  let tab = $state("");
  function go(i: NavItem) {
    page = i.page;
    tab = i.tab ?? defaultTab(i.page);
  }
  let settings = $state<SettingsTab | null>(null);
  let canFeedback = $state(false);
  // Pick up a model download already running, so the Downloads button shows it on any page.
  $effect(() => {
    modelDownload().load();
  });
  $effect(() => {
    feedbackAvailable().then((ok) => (canFeedback = ok));
  });
  // Any screen can send the person somewhere (the plan-setup prompt, for one).
  $effect(() => {
    const to = (e: Event) => goPage(String((e as CustomEvent).detail ?? ""));
    window.addEventListener(NAVIGATE_EVENT, to);
    return () => window.removeEventListener(NAVIGATE_EVENT, to);
  });
  /** "new" on first launch, "updated" when an older version was accepted, null once accepted. */
  let gate = $state<"new" | "updated" | null>(null);
  $effect(() => {
    termsAcceptance(invoke)
      .then((a) => (gate = needsAcceptance(a) ? (a ? "updated" : "new") : null))
      // In the desktop app a failed read still asks; the browser preview has no database.
      .catch(() => (gate = invoke || inTauri() ? "new" : null))
      .finally(() => (termsChecked = true));
  });
  /** First-run setup asks where AI runs, once, after the terms are accepted. */
  let aiSetup = $state(false);
  let termsChecked = $state(false);
  $effect(() => {
    if (!termsChecked || gate !== null) return;
    aiSettings(invoke)
      .then((s) => (aiSetup = s?.mode === ""))
      .catch(() => (aiSetup = false));
  });
  /** Staged setup: 1 to 3 while setting up (the sidebar opens stage by stage), 4 when done.
   *  Outside the app (no database) everything stays open. A new install lands on Set up Golden. */
  let setupStage = $state(SETUP_DONE);
  /** Set up Golden in the sidebar: until it's all answered or the person says they're done with it. */
  let setupInSidebar = $state(false);
  let landed = false;
  $effect(() => {
    track("settings", "accounts");
    if (!termsChecked || gate !== null) return;
    onboarding(invoke)
      .then((o) => {
        setupStage = o.stage;
        setupInSidebar = o.inSidebar ?? o.stage < SETUP_DONE;
        if (!landed && o.stage < SETUP_DONE) go({ label: SETUP_PAGE, page: SETUP_PAGE });
        landed = true;
      })
      .catch(() => (setupStage = SETUP_DONE));
  });
  let lic = $state<LicenseStatus | null>(null);
  $effect(() => {
    track("license");
    licenseStatus().then((s) => (lic = s)).catch(() => (lic = null));
  });
  let linkNotice = $state("");
  $effect(() => {
    let stop = () => {};
    let gone = false;
    onLicenseLink((r) => {
      linkNotice = r.message;
      settings = "Licence";
      licenseStatus().then((s) => (lic = s)).catch(() => {});
    }).then((u) => (gone ? u() : (stop = u)));
    return () => {
      gone = true;
      stop();
    };
  });
  const DOCK_KEY = "golden.chatDock";
  let dockOpen = $state(true);
  try {
    dockOpen = localStorage.getItem(DOCK_KEY) !== "0";
  } catch {
    // storage can be unavailable; the dock stays open for this session
  }
  function setDock(open: boolean) {
    dockOpen = open;
    try {
      localStorage.setItem(DOCK_KEY, open ? "1" : "0");
    } catch {
      // not remembered, still applied
    }
  }
  /** Ask and What if are chats themselves, so they do not get the dock beside them. */
  let chatScreen = $derived(page === "Ask" || page === "What if");
  /** The setup screen gets the whole width, as in the onboarding mocks: no chat pane beside it. */
  let showDock = $derived(dockOpen && !chatScreen && page !== SETUP_PAGE);

  const KEY = "golden.hideAmounts";
  let remembered = false;
  try {
    remembered = localStorage.getItem(KEY) === "1";
  } catch {
    // storage can be unavailable; the toggle still works for this session
  }
  let hide = $state(remembered);
  setHideAmounts(remembered);
  function toggleHide() {
    hide = !hide;
    setHideAmounts(hide);
    try {
      localStorage.setItem(KEY, hide ? "1" : "0");
    } catch {
      // not remembered, still applied
    }
  }
  // Ctrl/⌘K command palette.
  const SETTINGS_TABS: SettingsTab[] = ["Family", "Licence", "AI", "Usage", "Assistants", "Business", "Folders", "Privacy", "Backups", "Terms", "About", "Feedback"];
  let palette = $state(false);
  /** Search text handed to Transactions, and a question handed to Ask, by the palette. */
  let txnSearch = $state("");
  let txnView = $state("");
  let viewList = $state<SavedView[]>([]);
  $effect(() => {
    if (palette) savedViews(invoke).then((v) => (viewList = Array.isArray(v) ? v : [])).catch(() => (viewList = []));
  });
  let askStart = $state("");
  let paletteNote = $state("");
  let paletteActions = $derived([
    { id: "import", label: "Import a statement", words: "upload file csv pdf ofx" },
    { id: "backup", label: "Back up now", words: "backup save copy database" },
    { id: "goal", label: "Add a savings goal", words: "goal target save" },
    { id: "hide", label: hide ? "Show amounts" : "Hide amounts", words: "privacy screen share" },
    { id: "dock", label: dockOpen ? "Hide the chat pane" : "Show the chat pane", words: "chat ask dock" },
    { id: "feedback", label: "Send feedback", words: "feedback bug idea" },
    { id: "updates", label: "Check for updates", words: "update version about" },
    ...viewList.map((v) => ({ id: `view:${v.name}`, label: `View: ${v.name}`, words: `saved view ${v.query}` })),
  ]);
  function goPage(p: string) {
    // "Settings > Family" opens that Settings tab.
    const t = settingsTab(p);
    if (t !== null) {
      if ((SETTINGS_TABS as readonly string[]).includes(t)) settings = t as SettingsTab;
      return;
    }
    // Import and Documents are one screen now; older links still say Import.
    if (p === "Import") p = "Documents";
    if (isPage(p)) {
      // A link inside Settings (Business, say) closes Settings to show the screen.
      settings = null;
      go({ label: p, page: p });
    }
  }
  function runCommand(c: Command) {
    paletteNote = "";
    if (c.kind === "page") goPage(c.page);
    else if (c.kind === "settings") settings = c.tab as SettingsTab;
    else if (c.kind === "action" && c.action.startsWith("view:")) {
      txnSearch = "";
      txnView = c.action.slice(5);
      goPage("Transactions");
    } else if (c.kind === "txn") {
      txnView = "";
      txnSearch = c.search;
      goPage("Transactions");
    } else if (c.kind === "ask") {
      askStart = c.text;
      goPage("Ask");
    } else if (c.action === "import") goPage("Documents");
    else if (c.action === "goal") goPage("Goals");
    else if (c.action === "hide") toggleHide();
    else if (c.action === "dock") setDock(!dockOpen);
    else if (c.action === "feedback") settings = "Feedback";
    else if (c.action === "updates") settings = "About";
    else if (c.action === "backup")
      backUpNow(invoke)
        .then(() => (paletteNote = "Backed up."))
        .catch((e) => (paletteNote = `Backup failed: ${e}`));
  }
  function paletteKey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
      if (gate !== null || aiSetup) return;
      e.preventDefault();
      palette = !palette;
    }
  }
</script>

<svelte:window onkeydown={paletteKey} />

<div class="shell" class:hide use:maskAmounts={hide} inert={gate !== null || aiSetup}>
  <nav class="side" aria-label="Main">
    <div class="wm"><svg class="wm-icon" viewBox="103 103 818 818" aria-hidden="true" data-testid="app-icon"><rect x="103" y="103" width="818" height="818" rx="182" fill="#D4A853"/><path d="M252 660H772" fill="none" stroke="#1C1C1C" stroke-width="64" stroke-linecap="round"/><path d="M312 560A200 200 0 0 1 712 560" fill="none" stroke="#1C1C1C" stroke-width="64" stroke-linecap="round"/><circle cx="512" cy="516" r="46" fill="#F0E8D8"/></svg>Golden</div>
    <div class="scroll">
    <SideNav {page} {tab} stage={setupStage} setup={setupInSidebar} ongo={go} />
    <div class="grow"></div>
    </div>
    <div class="acct-foot">
      <button class="nav" onclick={() => (palette = true)} title="Jump anywhere, find a payee, run an action or ask (Ctrl/⌘K)">Search ⌘K</button>
      <button class="nav tog" role="switch" aria-checked={dockOpen} disabled={chatScreen} onclick={() => setDock(!dockOpen)}
        title={chatScreen ? `${page} is a chat already, so the chat pane shows on the other screens` : dockOpen ? "Close the chat pane beside each screen" : "Open a chat pane beside each screen"}
        >Chat pane<span class="sw" aria-hidden="true"></span></button>
      <button class="nav tog" role="switch" aria-checked={hide} onclick={toggleHide}
        title={hide ? "Amounts are hidden. Click to show them again" : "Hide dollar amounts, for screen sharing"}
        >Hide amounts<span class="sw" aria-hidden="true"></span></button>
      <PrivacyBadge onclick={() => (settings = "Privacy")} />
      <AccountMenu {lic} {canFeedback} tabs={SETTINGS_TABS} onsettings={(t) => (settings = t)} />
    </div>
  </nav>
  <main>
    {#if picker.open}<AddPicker kind={picker.open} start={picker.start} onclose={closeAddPicker} onnavigate={goPage} onadded={announceAdded} />{/if}
    <UpdateBanner />
    <SuggestionBanner onreview={() => (settings = "Assistants")} />
    {#if paletteNote}<p class="palette-note" role="status">{paletteNote}</p>{/if}
    {#if hide}<p class="hidden-note" role="status">Amounts are hidden for screen sharing. <button onclick={toggleHide}>Show amounts</button></p>{/if}
    {#key hide}
    {#if page === "Set up Golden"}<SetupScreen {invoke} onnavigate={goPage} onsettings={(t) => (settings = t as SettingsTab)} />
    {:else if page === "Overview"}<Overview onnavigate={goPage} />
    {:else if page === "Net worth"}<NetWorth onnavigate={goPage} />
    {:else if page === "All accounts"}<AllAccounts />
    {:else if page === "Transactions"}{#key `${txnSearch}|${txnView}`}<Transactions search={txnSearch} openView={txnView} />{/key}
    {:else if page === "Cash flow"}<CashFlowScreen />
    {:else if page === "Budget"}<BudgetScreen />
    {:else if page === "Categories"}<CategoriesScreen />
    {:else if page === "Recurring"}<RecurringScreen />
    {:else if page === "Investments"}<InvestmentsScreen />
    {:else if page === "Loans"}<LoansScreen />
    {:else if page === "Reports"}<Reports {tab} ontab={(t) => (tab = t)} />
    {:else if page === "Explore"}<PlanSetupGate what="Exploring the plan" title="Explore the plan"><PlanExplore {tab} ontab={(t) => (tab = t)} onnavigate={goPage} /></PlanSetupGate>
    {:else if page === "Estate documents"}<EstateDocuments onnavigate={goPage} />
    {:else if page === "Goals"}<GoalsScreen />
    {:else if page === "Suggestions"}<SuggestionsScreen onnavigate={goPage} />
    {:else if page === "Banks"}<Banks />
    {:else if page === "Documents"}<Documents onsettings={() => (settings = "Folders")} onfamily={() => (settings = "Family")} />
    {:else if page === "Ask"}{#key askStart}<Ask start={askStart} onnavigate={goPage} />{/key}
    {:else if page === "What if"}<PlanSetupGate what="What if" title="What if"><WhatIf /></PlanSetupGate>
    {:else if page === "Surviving partner"}<PlanSetupGate what="Surviving partner" title="Surviving partner"><Survivor onfamily={() => (settings = "Family")} /></PlanSetupGate>
    {:else if page === "Simulated futures"}<PlanSetupGate what="Simulated futures" title="Simulated futures"><SimulatedFutures onnavigate={goPage} /></PlanSetupGate>
    {:else if page === "Plan vs actual"}<PlanSetupGate what="Plan vs actual" title="Plan vs actual"><PlanVsActual onnavigate={goPage} /></PlanSetupGate>
    {:else if page === "Retirement"}<Retirement onnavigate={goPage} />
    {:else}<TaxCalculator />{/if}
    {/key}
  </main>
  <DownloadsPanel />
  {#if showDock}<ChatDock page={page} onhide={() => setDock(false)} />{/if}
</div>

{#if settings}<Settings bind:tab={settings} {canFeedback} notice={linkNotice} onclose={() => (settings = null)} />{/if}
{#if palette}<CommandPalette {invoke} {pages} settings={SETTINGS_TABS} actions={paletteActions} onrun={runCommand} onclose={() => (palette = false)} />{/if}
{#if gate === null && aiSetup}<AiSetup {invoke} ondone={() => (aiSetup = false)} />{/if}
{#if gate}<TermsGate updated={gate === "updated"} {invoke} onaccepted={() => (gate = null)} />{/if}

<style>
  /* Design 2.0: the screen sits on the canvas and the sidebar floats on it as a raised panel. */
  .shell { display: flex; height: 100vh; background: var(--canvas); }
  .shell > nav { width: 216px; flex: none; }
  nav.side { margin: 12px 0 12px 12px; border: 0; border-radius: 18px; background: linear-gradient(180deg, var(--raised-2), var(--raised) 120px); box-shadow: var(--sheen), var(--elev-1); padding: 14px 10px 10px; }
  nav.side :global(.nav) { height: 30px; border-radius: 10px; gap: 10px; }
  nav.side :global(.nav[aria-current="page"]) { background: var(--raised-2); color: var(--ink); font-weight: 600; box-shadow: var(--sheen), var(--elev-1); }
  nav.side :global(.acct-foot) { border-top: 0; margin-top: 6px; padding: 6px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); }
  .shell > main { flex: 1; }
  /* .side, .wm and .nav come from the framework; the nav buttons here are plain buttons, so reset the bare-control look. */
  nav.side { overflow: visible; }
  /* The longer, nested sidebar scrolls instead of squeezing its rows. */
  nav.side .scroll > :global(*) { flex-shrink: 0; }
  nav.side .nav { border-color: transparent; background: transparent; height: 28px; padding: 0 8px; font-weight: 450; }
  nav.side .nav:hover:not(:disabled) { background: var(--hover); }
  /* Chat pane and Hide amounts are on/off switches: the pill shows which way they are set. */
  nav.side .tog { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  nav.side .tog[aria-checked="true"] { color: var(--ink); }
  nav.side .tog:disabled { opacity: .55; cursor: default; }
  .sw { position: relative; flex: none; width: 26px; height: 15px; border-radius: 999px; background: var(--line); transition: background .15s; }
  .sw::after { content: ""; position: absolute; top: 2px; left: 2px; width: 11px; height: 11px; border-radius: 50%; background: var(--surface, #fff); box-shadow: 0 1px 2px rgba(0,0,0,.2); transition: transform .15s; }
  .tog[aria-checked="true"] .sw { background: var(--accent); }
  .tog[aria-checked="true"] .sw::after { transform: translateX(11px); }
  .hidden-note { display: flex; align-items: center; gap: 10px; margin: 0 0 14px; padding: 6px 10px; border-radius: var(--r-md, 8px); background: var(--selected); color: var(--ink); font-size: 13px; }
  .acct-foot { display: flex; flex-direction: column; gap: 2px; }
  /* Hide amounts masks typed text that could be money. Dates, files, search and checkboxes are not money,
     and data-plain marks a text box that never holds an amount (a category, a note). */
  .hide :global(input:not([type="date"], [type="month"], [type="time"], [type="datetime-local"], [type="file"], [type="search"], [type="checkbox"], [type="radio"], [type="range"], [type="color"], [data-plain])) { -webkit-text-security: disc; }
  main { padding: 28px 36px; overflow-y: auto; min-width: 0; }
  main > :global(*:not(.tb-scrim)) { max-width: 1040px; }
</style>
