<script lang="ts">
  import CategoryPick from "./CategoryPick.svelte";
  import { track } from "./dataChanges.svelte";
  import { applySmartRule, deleteSmartRule, getGoals, listAccounts, listSmartRules, moveSmartRule, ownerChoices, previewSmartRule, saveSmartRule, type AccountRow, type GoalRow, type Invoke, type OwnerChoice, type RulePreview, type Side, type SmartRule, type SmartRuleRow, type TextMatch } from "./api";
  import { formatCents, parseDollars } from "./money";

  let { invoke, categories = [], business = false, onchange }: { invoke?: Invoke; categories?: string[]; business?: boolean; onchange?: () => void } = $props();

  let rules = $state<SmartRuleRow[]>([]);
  let accounts = $state<AccountRow[]>([]);
  let owners = $state<OwnerChoice[]>([]);
  let error = $state("");
  let note = $state("");
  let editing = $state(false);
  let preview = $state<RulePreview | null>(null);
  let busy = $state(false);

  // The form.
  let id = $state(0);
  let name = $state("");
  let how = $state<TextMatch>("contains");
  let text = $state("");
  let direction = $state<"" | "in" | "out">("");
  let minText = $state("");
  let maxText = $state("");
  let account = $state("");
  let owner = $state("");
  let onlyUncategorized = $state(false);
  let category = $state("");
  let rename = $state("");
  let tags = $state("");
  let hide = $state(false);
  let side = $state<"" | Side>("");
  let splitOn = $state(false);
  let splitPct = $state("50");
  let splitA = $state("");
  let splitB = $state("");
  let goal = $state("");
  let goals = $state<GoalRow[]>([]);

  async function load() {
    try {
      rules = await listSmartRules(invoke);
      accounts = await listAccounts(invoke).catch(() => [] as AccountRow[]);
      owners = await ownerChoices(invoke).catch(() => [] as OwnerChoice[]);
      goals = await getGoals(invoke)
        .then((g) => (Array.isArray(g) ? g.filter((x) => x.kind !== "pay_down" && x.id) : []))
        .catch(() => [] as GoalRow[]);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    track("categories", "accounts", "household", "goals");
    load();
  });

  function reset() {
    id = 0;
    name = text = minText = maxText = account = owner = category = rename = tags = splitA = splitB = goal = "";
    how = "contains";
    direction = side = "";
    onlyUncategorized = hide = splitOn = false;
    splitPct = "50";
    preview = null;
  }

  function startNew() {
    reset();
    editing = true;
    error = note = "";
  }

  function edit(r: SmartRuleRow) {
    reset();
    id = r.id;
    name = r.name;
    how = r.when.merchant?.how ?? "contains";
    text = r.when.merchant?.text ?? "";
    direction = r.when.direction ?? "";
    minText = r.when.minCents != null ? (r.when.minCents / 100).toFixed(2) : "";
    maxText = r.when.maxCents != null ? (r.when.maxCents / 100).toFixed(2) : "";
    account = r.when.accounts?.length ? String(r.when.accounts[0]) : "";
    owner = r.when.owners?.[0] ?? "";
    onlyUncategorized = (r.when.categories ?? []).includes("");
    category = r.then.category ?? "";
    rename = r.then.rename ?? "";
    tags = (r.then.addTags ?? []).join(", ");
    hide = !!r.then.hide;
    side = r.then.side ?? "";
    goal = r.then.goal ?? "";
    if (r.then.split?.length === 2) {
      splitOn = true;
      splitPct = String(r.then.split[0].basisPoints / 100);
      splitA = r.then.split[0].category;
      splitB = r.then.split[1].category;
    }
    editing = true;
    error = note = "";
  }

  /** The rule the form describes, or an error message. */
  export function draft(): SmartRule | string {
    const min = minText.trim() ? parseDollars(minText) : null;
    const max = maxText.trim() ? parseDollars(maxText) : null;
    if (minText.trim() && min === null) return "The smallest amount isn't a number.";
    if (maxText.trim() && max === null) return "The largest amount isn't a number.";
    const rule: SmartRule = { id, name: name.trim(), enabled: true, when: {}, then: {} };
    if (text.trim()) rule.when.merchant = { how, text: text.trim() };
    if (direction) rule.when.direction = direction;
    if (min !== null) rule.when.minCents = Math.abs(min);
    if (max !== null) rule.when.maxCents = Math.abs(max);
    if (account) rule.when.accounts = [Number(account)];
    if (owner) rule.when.owners = [owner];
    if (onlyUncategorized) rule.when.categories = [""];
    if (category.trim() && !splitOn) rule.then.category = category.trim();
    if (rename.trim()) rule.then.rename = rename.trim();
    const t = tags.split(",").map((x) => x.trim()).filter(Boolean);
    if (t.length) rule.then.addTags = t;
    if (hide) rule.then.hide = true;
    if (side) rule.then.side = side;
    if (goal) rule.then.goal = goal;
    if (splitOn) {
      const pct = Number(splitPct);
      if (!(pct > 0 && pct < 100)) return "The split share must be between 0% and 100%.";
      const bp = Math.round(pct * 100);
      rule.then.split = [
        { category: splitA.trim(), basisPoints: bp },
        { category: splitB.trim(), basisPoints: 10000 - bp, ...(business ? { side: "business" as Side } : {}) },
      ];
    }
    return rule;
  }

  async function showPreview() {
    error = note = "";
    const r = draft();
    if (typeof r === "string") {
      error = r;
      return;
    }
    try {
      preview = await previewSmartRule(r, invoke);
    } catch (e) {
      preview = null;
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function save(applyNow: boolean) {
    error = note = "";
    const r = draft();
    if (typeof r === "string") {
      error = r;
      return;
    }
    busy = true;
    try {
      const saved = await saveSmartRule(r, invoke);
      let changed = 0;
      if (applyNow) changed = await applySmartRule(saved.id, invoke);
      note = applyNow ? `Rule saved and ${changed} existing ${changed === 1 ? "line" : "lines"} changed. New lines follow it too.` : "Rule saved. New lines from imports and bank syncs will follow it.";
      editing = false;
      reset();
      await load();
      if (applyNow) onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function act(fn: () => Promise<unknown>, done?: string, changed = false) {
    error = note = "";
    try {
      await fn();
      if (done) note = done;
      await load();
      if (changed) onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function applyExisting(r: SmartRuleRow) {
    error = note = "";
    try {
      const n = await applySmartRule(r.id, invoke);
      note = `${n} existing ${n === 1 ? "line" : "lines"} changed.`;
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<section class="tb-section" data-testid="rules">
  <h2>Rules</h2>
  <p class="muted">Tell Golden what to do with lines that look a certain way: rename the merchant, file, tag, hide or split them. Rules run in order on every import and bank sync. Check what a rule would change before you apply it to lines you already have.</p>

  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if note}<p role="status">{note}</p>{/if}

  {#each rules as r, i (r.id)}
    <div class="row" data-testid="rule-row">
      <span>{#if r.name}<b>{r.name}</b> · {/if}{r.summary}</span>
      <span class="btns">
        <button type="button" aria-label={`Move rule ${i + 1} up`} disabled={i === 0} onclick={() => act(() => moveSmartRule(r.id, true, invoke))}>↑</button>
        <button type="button" aria-label={`Move rule ${i + 1} down`} disabled={i === rules.length - 1} onclick={() => act(() => moveSmartRule(r.id, false, invoke))}>↓</button>
        <button type="button" onclick={() => edit(r)} aria-label={`Edit rule ${i + 1}`}>Edit</button>
        <button type="button" onclick={() => applyExisting(r)} aria-label={`Apply rule ${i + 1} to existing lines`}>Apply to existing</button>
        <button type="button" onclick={() => act(() => deleteSmartRule(r.id, invoke), "Rule removed. Lines it already changed keep their changes.")} aria-label={`Remove rule ${i + 1}`}>Remove</button>
      </span>
    </div>
  {/each}

  {#if !editing}
    <button type="button" onclick={startNew}>New rule</button>
  {:else}
    <form class="rule-form" onsubmit={(e) => { e.preventDefault(); showPreview(); }}>
      <fieldset>
        <legend>When a line</legend>
        <label>Merchant
          <select bind:value={how} aria-label="Merchant match">
            <option value="contains">contains</option>
            <option value="exact">is exactly</option>
            <option value="startsWith">starts with</option>
          </select>
          <input bind:value={text} placeholder="e.g. Costco" aria-label="Merchant text" />
        </label>
        <label>Money
          <select bind:value={direction} aria-label="Money in or out">
            <option value="">in or out</option>
            <option value="out">out (spending)</option>
            <option value="in">in (income)</option>
          </select>
        </label>
        <label>Amount from <input bind:value={minText} inputmode="decimal" placeholder="0.00" aria-label="Smallest amount" /></label>
        <label>to <input bind:value={maxText} inputmode="decimal" placeholder="any" aria-label="Largest amount" /></label>
        {#if accounts.length > 1}
          <label>Account
            <select bind:value={account} aria-label="Account">
              <option value="">any account</option>
              {#each accounts as a (a.id)}<option value={String(a.id)}>{a.name}</option>{/each}
            </select>
          </label>
        {/if}
        {#if owners.length > 2}
          <label>Whose
            <select bind:value={owner} aria-label="Whose">
              <option value="">anyone's</option>
              {#each owners as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
            </select>
          </label>
        {/if}
        <label class="check"><input type="checkbox" bind:checked={onlyUncategorized} /> only lines with no category yet</label>
      </fieldset>
      <fieldset>
        <legend>Then</legend>
        <label>Rename to <input bind:value={rename} placeholder="Merchant name to show" aria-label="Rename merchant to" /></label>
        {#if !splitOn}<span class="pick">File under <CategoryPick value={category} names={categories} amountCents={direction === "in" ? 1 : direction === "out" ? -1 : 0} {invoke} placeholder="Category" label="File under category" testid="rule-category" onpick={(v) => (category = v)} /></span>{/if}
        <label>Add tags <input bind:value={tags} placeholder="tags, comma separated" aria-label="Add tags" /></label>
        {#if business}
          <label>Side
            <select bind:value={side} aria-label="Side">
              <option value="">leave as is</option>
              <option value="personal">Personal</option>
              <option value="business">Business</option>
            </select>
          </label>
        {/if}
        <label class="check"><input type="checkbox" bind:checked={hide} /> Hide from spending, income and budgets</label>
        {#if goals.length}
          <label>Count toward goal
            <select bind:value={goal} aria-label="Count toward goal">
              <option value="">no goal</option>
              {#each goals as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
            </select>
          </label>
        {/if}
        <label class="check"><input type="checkbox" bind:checked={splitOn} /> Split it</label>
        {#if splitOn}
          <div class="part">
            <input bind:value={splitPct} inputmode="decimal" aria-label="Split share percent" />% to
            <span class="pick"><CategoryPick value={splitA} names={categories} {invoke} placeholder="Category" label="Split first category" testid="rule-split-a" onpick={(v) => (splitA = v)} /></span>, the rest to
            <span class="pick"><CategoryPick value={splitB} names={categories} {invoke} placeholder="Category" label="Split second category" testid="rule-split-b" onpick={(v) => (splitB = v)} /></span>{#if business} (business){/if}
          </div>
        {/if}
        <label>Name (optional) <input bind:value={name} aria-label="Rule name" /></label>
      </fieldset>
      <div class="btns">
        <button type="submit">Check what it changes</button>
        <button type="button" onclick={() => { editing = false; reset(); }}>Cancel</button>
      </div>
    </form>
    {#if preview}
      <div class="card" data-testid="rule-preview">
        <p><b>{preview.summary}</b></p>
        <p>Matches {preview.matched} {preview.matched === 1 ? "line" : "lines"}; {preview.wouldChange} would change.{#if preview.closed} {preview.closed} in closed months stay as they are.{/if}</p>
        {#if preview.lines.length}
          <table>
            <thead><tr><th>Date</th><th>Payee</th><th class="r">Amount</th><th>Change</th></tr></thead>
            <tbody>
              {#each preview.lines.slice(0, 25) as l (l.id)}
                <tr><td class="num">{l.day}</td><td>{l.payee}</td><td class="r num">{formatCents(l.amountCents)}</td><td>{l.changes.join("; ")}</td></tr>
              {/each}
            </tbody>
          </table>
          {#if preview.wouldChange > 25}<p class="muted">and {preview.wouldChange - 25} more.</p>{/if}
        {/if}
        <div class="btns">
          {#if preview.wouldChange > 0}<button type="button" disabled={busy} onclick={() => save(true)}>Apply and change these {preview.wouldChange}</button>{/if}
          <button type="button" disabled={busy} onclick={() => save(false)}>Apply to new lines only</button>
        </div>
      </div>
    {/if}
  {/if}
</section>

<style>
  .pick { display: inline-flex; align-items: center; gap: 6px; }
  .pick :global(.tb-cpick) { width: 200px; }
  .row { display: flex; justify-content: space-between; gap: 1rem; align-items: center; padding: 0.35rem 0; border-bottom: 1px solid var(--line); }
  .btns { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .rule-form fieldset { display: flex; flex-wrap: wrap; gap: 0.6rem 1rem; align-items: center; margin: 0.6rem 0; }
  .part { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
  .part input { width: 9rem; }
</style>
