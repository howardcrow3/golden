<script lang="ts">
  import { Autosave } from "./autosave.svelte";
  import { track } from "./dataChanges.svelte";
  import Logo from "./Logo.svelte";
  import { addHolding, getBalanceSheet, setAccountGroup, HOLDING_KINDS, getNetWorthHistory, listAccounts, setAmountsReversed, setOpeningBalance, type AccountRow, type BalanceSheet, type NetWorthPoint, type Invoke } from "./api";
  import { formatCents, parseDollars } from "./money";
  import AccountOwners from "./AccountOwners.svelte";
  import { onAdded } from "./addPickerState.svelte";

  let { invoke }: { invoke?: Invoke } = $props();
  let data = $state<BalanceSheet | null>(null);
  let available = $state(false);

  let accounts = $state<AccountRow[]>([]);
  let history = $state<NetWorthPoint[]>([]);
  let editing = $state(false);
  let drafts = $state<Record<number, string>>({});
  /** "auto", "reversed" or "normal": how each account's CSV files sign their amounts. */
  let signDrafts = $state<Record<number, string>>({});
  /** Each account's group name; "" is none. */
  let groupDrafts = $state<Record<number, string>>({});
  let groupNames = $derived([...new Set(accounts.map((a) => a.group).filter((g): g is string => !!g))].sort());
  const signOf = (r: boolean | null | undefined) => (r == null ? "auto" : r ? "reversed" : "normal");
  let error = $state("");

  async function load() {
    try {
      data = await getBalanceSheet(invoke);
      accounts = await listAccounts(invoke);
      history = await getNetWorthHistory(12, invoke).catch(() => []);
      available = true;
    } catch {
      data = null;
      available = false;
    }
  }
  $effect(() => {
    track("accounts", "transactions");
    load();
  });
  $effect(() => onAdded(() => load()));

  /** Points for a 300 x 50 trend line of month-end net worth. */
  export function trend(points: NetWorthPoint[]): string {
    const v = points.map((p) => p.netWorthCents);
    const lo = Math.min(...v);
    const span = Math.max(...v) - lo || 1;
    return v.map((x, i) => `${Math.round((i / (v.length - 1 || 1)) * 300)},${Math.round(48 - ((x - lo) / span) * 46)}`).join(" ");
  }

  let adding = $state(false);
  let holdName = $state("");
  let holdKind = $state<string>(HOLDING_KINDS[0]);
  let holdValue = $state("");
  async function saveHolding() {
    error = "";
    const cents = parseDollars(holdValue);
    if (cents === null || cents < 0) {
      error = "Enter its current value as a number, like 12000.";
      return;
    }
    try {
      await addHolding(holdName, holdKind, cents, invoke);
      adding = false;
      holdName = "";
      holdValue = "";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function startEditing() {
    drafts = Object.fromEntries(accounts.map((a) => [a.id, (a.openingCents / 100).toFixed(2)]));
    signDrafts = Object.fromEntries(accounts.map((a) => [a.id, signOf(a.amountsReversed)]));
    groupDrafts = Object.fromEntries(accounts.map((a) => [a.id, a.group ?? ""]));
    error = "";
    editing = true;
    auto.loaded();
  }

  // Balances, groups and CSV signs save as they are typed; "Done" closes the editor.
  const auto = new Autosave(
    () => (editing ? JSON.stringify([drafts, signDrafts, groupDrafts]) : null),
    async () => {
      for (const a of accounts) {
        const cents = parseDollars(drafts[a.id] ?? "");
        if (cents === null) throw new Error(`Enter ${a.name}'s starting balance as a number, like 1250.00.`);
        if (cents !== a.openingCents) await setOpeningBalance(a.id, cents, invoke);
        const sign = signDrafts[a.id] ?? "auto";
        if (sign !== signOf(a.amountsReversed)) {
          await setAmountsReversed(a.id, sign === "auto" ? null : sign === "reversed", invoke);
        }
        const group = (groupDrafts[a.id] ?? "").trim();
        if (group !== (a.group ?? "")) await setAccountGroup(a.id, group || null, invoke);
      }
      await load();
    },
  );

  async function save() {
    error = "";
    await auto.flush();
    if (auto.status === "waiting") return void (error = auto.message);
    editing = false;
  }

</script>

{#if available && data && (data.assets.length || data.debts.length)}
  <section class="tb-section" data-testid="balance-sheet">
    <h2>What you're worth</h2>
    <p class="big num" class:neg={data.netWorthCents < 0} data-testid="net-worth">{formatCents(data.netWorthCents, { whole: true })}</p>
    {#if history.length > 1}
      <svg viewBox="0 0 300 50" class="trend" role="img" aria-label={`Net worth by month, ${history[0].month} to ${history[history.length - 1].month}`} data-testid="net-worth-trend">
        <polyline points={trend(history)} fill="none" stroke="currentColor" stroke-width="2" />
      </svg>
    {/if}
    <div class="cols">
      <div>
        <h3>You have <span class="num">{formatCents(data.assetsCents, { whole: true })}</span></h3>
        {#each data.assets as l}
          <div class="row" data-testid="asset-row"><span class="who"><Logo name={l.name} size={22} />{l.name}{#if (HOLDING_KINDS as readonly string[]).includes(l.kind)} <span class="muted">· {l.kind}</span>{/if}</span><span class="num">{formatCents(l.cents, { whole: true })}</span></div>
        {/each}
      </div>
      <div>
        <h3>You owe <span class="num">{formatCents(data.debtsCents, { whole: true })}</span></h3>
        {#each data.debts as l}
          <div class="row" data-testid="debt-row"><span class="who"><Logo name={l.name} size={22} />{l.name}</span><span class="num">{formatCents(l.cents, { whole: true })}</span></div>
        {/each}
        {#if !data.debts.length}<p class="muted">Nothing owed.</p>{/if}
      </div>
    </div>
    {#if data.groups && data.groups.length > 0}
      <div class="groups" data-testid="account-groups">
        <h3>By group</h3>
        {#each data.groups as g}
          <div class="row" data-testid="group-row" title={g.accounts.join(", ")}><span>{g.name} <span class="muted">· {g.accounts.length} account{g.accounts.length === 1 ? "" : "s"}</span></span><span class="num" class:neg={g.netCents < 0}>{formatCents(g.netCents, { whole: true })}</span></div>
        {/each}
      </div>
    {/if}
    {#if adding}
      <div data-testid="holding-editor">
        <p class="muted">Something you own that no statement shows. Update its value any time with "Set starting balances and groups".</p>
        <label class="row">Name <input aria-label="Holding name" bind:value={holdName} placeholder="2019 Honda Civic" /></label>
        <label class="row">Kind
          <select aria-label="Holding kind" bind:value={holdKind}>{#each HOLDING_KINDS as k}<option value={k}>{k}</option>{/each}</select>
        </label>
        <label class="row">Value now <input aria-label="Holding value" bind:value={holdValue} inputmode="decimal" placeholder="12000" /></label>
        {#if error}<p class="err" role="alert">{error}</p>{/if}
        <button onclick={saveHolding}>Add to what I own</button>
        <button onclick={() => (adding = false)}>Cancel</button>
      </div>
    {:else if !editing}
      <p class="muted"><button class="link" onclick={() => (adding = true)} data-testid="add-holding">Add a vehicle, crypto, private stock or other holding</button></p>
    {/if}
    {#if editing}
      <div data-testid="opening-editor">
        <p class="muted">What each account held before your first imported statement (use a negative number for a card balance you owed). A group, such as Kids or Rental, gives those accounts a subtotal and a Transactions filter.</p>
        <datalist id="account-group-names">{#each groupNames as g}<option value={g}></option>{/each}</datalist>
        {#each accounts as a}
          <label class="row">{a.name} <input aria-label={`Starting balance for ${a.name}`} bind:value={drafts[a.id]} inputmode="decimal" /></label>
          <label class="row muted">Group for {a.name} <input aria-label={`Group for ${a.name}`} bind:value={groupDrafts[a.id]} list="account-group-names" placeholder="None" maxlength="40" /></label>
          {#if a.kind !== "checking" && a.kind !== "savings"}
            <label class="row muted">CSV amounts for {a.name}
              <select aria-label={`CSV amounts for ${a.name}`} bind:value={signDrafts[a.id]}>
                <option value="auto">Detect from each file</option>
                <option value="reversed">Charges are positive (Amex, Discover)</option>
                <option value="normal">Charges are negative</option>
              </select>
            </label>
          {/if}
        {/each}
        {#if error}<p class="err" role="alert">{error}</p>{:else if auto.status === "waiting"}<p class="err" role="alert">{auto.message}</p>{/if}
        <p class="muted">{auto.status === "saving" ? "Saving…" : auto.status === "saved" ? "Saved" : "Changes save as you type."}</p>
        <button onclick={save}>Done</button>
      </div>
    {:else}
      <p class="muted">Based on activity you've imported plus any starting balances. <button class="link" onclick={startEditing}>Set starting balances and groups</button></p>
    {/if}
    <AccountOwners {invoke} />
  </section>
{/if}

<style>
  .who { display: inline-flex; align-items: center; gap: 8px; }
  section { margin-top: 16px; }
  .big { font-size: 28px; margin: 0 0 8px; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  h3 { font-size: 14px; margin: 0 0 6px; color: var(--muted); font-weight: normal; }
  .row { display: flex; justify-content: space-between; padding: 4px 0; border-bottom: 1px solid var(--line); }
  .muted { color: var(--muted); margin: 8px 0 0; }
  .neg { color: var(--bad); }
  .trend { width: 100%; max-width: 420px; height: 50px; color: var(--accent); margin: 4px 0 12px; }
  .err { color: var(--bad); }
  .groups { margin-top: 12px; }
  .link { background: none; border: none; padding: 0; color: inherit; text-decoration: underline; cursor: pointer; }
</style>
