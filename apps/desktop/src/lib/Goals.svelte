<script lang="ts">
  import { getGoals, itemStates, listAccounts, removeGoal, setGoal, viewedPlan, type AccountRow, type GoalRow, type Invoke } from "./api";
  import PlanTag from "./PlanTag.svelte";
  import { formatCents, parseDollars } from "./money";

  let { invoke }: { invoke?: Invoke } = $props();
  let rows = $state<GoalRow[]>([]);
  let available = $state(false);
  let name = $state("");
  let target = $state("");
  let saved = $state("0");
  let by = $state("");
  let error = $state("");
  let accounts = $state<AccountRow[]>([]);
  /** "" types what's saved; an account id fills the goal from its balance. */
  let fromAccount = $state("");
  let fromAmount = $state("");

  /** The plan being viewed; goals can differ between the Base plan and alternates. */
  let viewing = $state<{ id: number | null; name: string }>({ id: null, name: "Base plan" });
  let states = $state<Record<string, string>>({});

  async function load() {
    try {
      rows = await getGoals(invoke);
      available = true;
    } catch {
      rows = [];
      available = false;
    }
    try {
      const v = await viewedPlan(invoke);
      viewing = v && typeof v === "object" && "name" in v ? v : { id: null, name: "Base plan" };
      states = viewing.id === null ? {} : ((await itemStates(viewing.id, "goals", "", invoke)) ?? {});
    } catch {
      viewing = { id: null, name: "Base plan" };
      states = {};
    }
  }
  $effect(() => {
    load();
    listAccounts(invoke)
      .then((a) => (accounts = Array.isArray(a) ? a : []))
      .catch(() => (accounts = []));
  });

  async function add() {
    error = "";
    const t = parseDollars(target);
    const s = parseDollars(saved);
    if (!name.trim()) return void (error = "Give the goal a name.");
    if (t === null || t <= 0) return void (error = "Enter the target as a number, like 10000.");
    if (s === null || s < 0) return void (error = "Enter what's saved so far as a number, like 0.");
    if (!/^\d{4}-\d{2}-\d{2}$/.test(by)) return void (error = "Enter the date as YYYY-MM-DD.");
    let links = undefined;
    if (fromAccount) {
      const amount = fromAmount.trim() ? parseDollars(fromAmount) : null;
      if (fromAmount.trim() && (amount === null || amount <= 0)) return void (error = "Enter the amount from the account as a number, or leave it blank for all of it.");
      links = [{ accountId: Number(fromAccount), ...(amount ? { cents: amount } : {}) }];
    }
    try {
      await setGoal({ name: name.trim(), targetCents: t, savedCents: links ? 0 : s, byDate: by, ...(links ? { links } : {}) }, invoke);
      name = target = by = fromAccount = fromAmount = "";
      saved = "0";
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function drop(n: string) {
    try {
      await removeGoal(n, invoke);
      await load();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const words: Record<string, string> = {
    done: "Reached",
    on_track: "Within reach",
    behind: "Needs more than you've been keeping",
    past_due: "Past its date",
    unknown: "Import a few months to compare",
  };
</script>

{#if available}
  <section class="tb-section" data-testid="goals">
    <h2>Goals</h2>
    {#if viewing.id !== null}
      <p class="viewing-note" role="status">Viewing <strong>{viewing.name}</strong>. Goals you add, change or remove here change this plan only.</p>
    {/if}
    {#each rows as g}
      <div class="goal" data-testid="goal-row">
        <b>{g.name}</b> <span class="num">{formatCents(g.savedCents, { whole: true })} of {formatCents(g.targetCents, { whole: true })}</span> by {g.byDate}{#if g.linkedAccounts?.length} <span class="muted">· filled from {g.linkedAccounts.join(", ")}</span>{/if}
        <div class="bar" role="progressbar" aria-valuenow={g.percent} aria-valuemin="0" aria-valuemax="100"><span style={`width:${g.percent}%`}></span></div>
        <span class="muted">
          {#if g.status !== "done"}About <span class="num">{formatCents(g.monthlyNeededCents, { whole: true })}</span> a month. {/if}<span data-status={g.status}>{words[g.status]}.</span>
        </span>
        <PlanTag {invoke} plan={viewing.id} {states} onbase={load} key="goals" list="" id={g.id} label={g.name} />
        <button class="link" onclick={() => drop(g.name)} aria-label={`Remove ${g.name}`}>Remove</button>
      </div>
    {/each}
    <form onsubmit={(e) => { e.preventDefault(); add(); }}>
      <label>Goal <input aria-label="Goal name" bind:value={name} /></label>
      <label>Target $ <input aria-label="Goal target" bind:value={target} inputmode="decimal" /></label>
      {#if accounts.length}
        <label>Fill from <select aria-label="Goal account" bind:value={fromAccount}>
          <option value="">What I type</option>
          {#each accounts.filter((a) => a.balanceCents >= 0) as a}<option value={String(a.id)}>{a.name}</option>{/each}
        </select></label>
      {/if}
      {#if fromAccount}
        <label>Amount from it $ <input aria-label="Goal amount from account" bind:value={fromAmount} placeholder="all of it" inputmode="decimal" /></label>
      {:else}
        <label>Saved so far $ <input aria-label="Goal saved so far" bind:value={saved} inputmode="decimal" /></label>
      {/if}
      <label>By (YYYY-MM-DD) <input aria-label="Goal date" bind:value={by} /></label>
      <button type="submit">Add goal</button>
    </form>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </section>
{/if}

<style>
  section { margin-top: 16px; }
  .goal { margin-bottom: 12px; }
  .bar { height: 6px; background: var(--line); margin: 4px 0; max-width: 360px; }
  .bar span { display: block; height: 100%; background: var(--accent); }
  form { display: flex; gap: 12px; align-items: end; flex-wrap: wrap; }
  label { display: inline-flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  input { width: 120px; }
  .muted { color: var(--muted); }
  .viewing-note { margin: 0 0 12px; padding: 8px 12px; border-radius: var(--r-sm); background: var(--accent-soft); }
  .err { color: var(--bad); }
  .link { background: none; border: none; padding: 0 0 0 8px; color: inherit; text-decoration: underline; cursor: pointer; }
</style>
