<script lang="ts">
  import type { LicenseStatus } from "./api";
  import type { SettingsTab } from "./Settings.svelte";
  import { pillText } from "./licenseText";
  import { accountHeader, menuRows, themeChoices, type Theme } from "./accountMenu";

  const ALL_TABS: SettingsTab[] = ["Family", "Licence", "AI", "Usage", "Assistants", "Business", "Folders", "Privacy", "Backups", "Terms", "About", "Feedback"];
  let {
    lic,
    canFeedback = false,
    tabs = ALL_TABS,
    onsettings,
  }: { lic: LicenseStatus | null; canFeedback?: boolean; tabs?: readonly SettingsTab[]; onsettings: (tab: SettingsTab) => void } = $props();
  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let pill = $derived(pillText(lic));
  let head = $derived(accountHeader(lic));
  let rows = $derived(menuRows(tabs));

  const THEME_KEY = "golden.theme";
  let theme = $state<Theme>("system");
  function read(): Theme {
    try {
      const saved = localStorage.getItem(THEME_KEY);
      return saved === "light" || saved === "dark" ? saved : "system";
    } catch {
      return "system"; // not remembered, follows the system
    }
  }
  function apply(t: Theme) {
    if (t === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.setAttribute("data-theme", t);
  }
  theme = read();
  $effect(() => apply(theme));
  function setTheme(t: Theme) {
    theme = t;
    apply(t);
    try {
      localStorage.setItem(THEME_KEY, t);
    } catch {
      // not remembered, still applied
    }
  }
  function choose(tab: SettingsTab) {
    open = false;
    onsettings(tab);
  }
  function onWindowClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={onKey} />

<div class="acct-wrap" bind:this={root}>
  {#if open}
    <div class="menu" role="menu" aria-label="Account" data-testid="account-menu">
      <div class="head" role="group" aria-label="Account">
        <span class="avatar" aria-hidden="true">{head.initial}</span>
        <span class="nm">{head.name}</span>
        {#if head.tag}<button type="button" class="tag {head.tag.tone}" title="Licence details" data-testid="menu-licence" onclick={() => choose("Licence")}>{head.tag.text}</button>{/if}
        {#if head.buy}<button type="button" class="buy" data-testid="menu-buy" onclick={() => choose("Licence")}>Buy</button>{/if}
      </div>
      <div class="sep"></div>
      {#each rows as t (t)}
        <button type="button" role="menuitem" class="row" onclick={() => choose(t)}>{t}</button>
      {/each}
      <div class="sep"></div>
      <div class="bottom">
        {#if canFeedback}
          <button type="button" role="menuitem" class="row fb" onclick={() => choose("Feedback")}>Send feedback</button>
        {:else}<span></span>{/if}
        <div class="seg" role="group" aria-label="Theme">
          {#each themeChoices as t (t.value)}
            <button type="button" class:on={theme === t.value} aria-pressed={theme === t.value} aria-label={t.label} title={t.label} onclick={() => setTheme(t.value)}>
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {#if t.value === "system"}
                  <rect x="2" y="3" width="12" height="8" rx="1.5" /><path d="M6 14h4M8 11v3" />
                {:else if t.value === "light"}
                  <circle cx="8" cy="8" r="2.6" /><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M3.4 12.6l1.1-1.1M11.5 4.5l1.1-1.1" />
                {:else}
                  <path d="M13 9.6A5.5 5.5 0 0 1 6.4 3 5.5 5.5 0 1 0 13 9.6z" />
                {/if}
              </svg>
            </button>
          {/each}
        </div>
      </div>
    </div>
  {/if}
  <button type="button" class="acct" aria-haspopup="menu" aria-expanded={open} data-testid="account" onclick={() => (open = !open)}>
    <span class="av" aria-hidden="true">G</span>
    <span class="who"><span class="n">Account</span>{#if pill}<span class="s {pill.tone}" data-testid="badge">{pill.text}</span>{/if}</span>
  </button>
</div>

<style>
  .acct-wrap { position: relative; }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .menu { position: absolute; bottom: calc(100% + 6px); left: 0; right: 0; min-width: 220px; max-height: calc(100vh - 80px); overflow-y: auto;
    background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-md); box-shadow: var(--shadow-pop);
    padding: 4px; display: flex; flex-direction: column; gap: 1px; z-index: 20; }
  .row { display: block; height: 26px; line-height: 26px; padding: 0 8px; border: 0; background: transparent; color: var(--body);
    font-size: 12.5px; font-weight: 400; text-align: left; border-radius: var(--r-sm); }
  .row:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .sep { height: 1px; background: var(--line); margin: 4px 0; }
  .head { display: flex; align-items: center; gap: 8px; padding: 6px 8px; }
  .avatar { width: 22px; height: 22px; flex: none; border-radius: var(--r-pill); background: var(--accent); color: var(--on-accent);
    display: grid; place-items: center; font-size: 11px; font-weight: 600; }
  .nm { flex: 1; min-width: 0; font-size: 12.5px; font-weight: 500; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { height: auto; line-height: 1.3; font-size: 10.5px; font-weight: 400; padding: 1px 6px; border-radius: var(--r-pill); border: 1px solid var(--line);
    background: transparent; color: var(--body); white-space: nowrap; }
  .tag:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .tag.soon { color: var(--ink); border-color: var(--accent); }
  .tag.ended { color: var(--danger); border-color: var(--danger); }
  .buy { height: 22px; line-height: 22px; padding: 0 8px; border: 0; border-radius: var(--r-sm); background: var(--ink); color: var(--on-ink); font-size: 11.5px; font-weight: 500; }
  .bottom { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding-right: 2px; }
  .seg { display: inline-flex; flex: none; border: 1px solid var(--line); border-radius: var(--r-sm); overflow: hidden; }
  .seg button { display: grid; place-items: center; width: 26px; height: 22px; padding: 0; border: 0; border-radius: 0; background: transparent; color: var(--muted); }
  .seg button.on { background: var(--selected); color: var(--ink); }
  .seg button:hover:not(:disabled):not(.on) { background: var(--hover); color: var(--ink); }
</style>
