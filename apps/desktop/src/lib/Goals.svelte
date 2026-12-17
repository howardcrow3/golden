<script lang="ts">
  // Goals: Save up (things to save for) and Pay down (every card and loan, cleared over time).
  // With nothing set up yet, example goals and example debts show how it works, marked as
  // examples; opening one makes a real goal from it.
  import GoalArt from "./GoalArt.svelte";
  import GoalDialog from "./GoalDialog.svelte";
  import PayDown from "./PayDown.svelte";
  import PlanTag from "./PlanTag.svelte";
  import { STATUS, exampleGoals, goalMeta, percentOf } from "./goalStatus";
  import { getGoals, itemStates, listAccounts, viewedPlan, type AccountRow, type GoalKind, type GoalRow, type Invoke } from "./api";
  import { formatCents } from "./money";
  import { localToday } from "./localDate";

  let { invoke, tab = $bindable("save") }: { invoke?: Invoke; tab?: GoalKind } = $props();
  let rows = $state<GoalRow[]>([]);
  let available = $state(false);
  let accounts = $state<AccountRow[]>([]);
  let viewing = $state<{ id: number | null; name: string }>({ id: null, name: "Base plan" });
  let states = $state<Record<string, string>>({});
  let dialog = $state<{ goal: GoalRow | null; kind: GoalKind; example: boolean; debtId?: number } | null>(null);
  let payKey = $state(0);

  async function load() {
    try {
      const r = await getGoals(invoke);
      rows = Array.isArray(r) ? r : [];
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
  /** After a goal changes, refresh the list and the Pay down tab (which shows goal names). */
  async function reload() {
    await load();
    payKey++;
  }
  $effect(() => {
    load();
    listAccounts(invoke)
      .then((a) => (accounts = Array.isArray(a) ? a : []))
      .catch(() => (accounts = []));
  });

  let saves = $derived(rows.filter((g) => g.kind !== "pay_down"));
  let examples = $derived(saves.length ? [] : exampleGoals(localToday()));
  let shown = $derived(saves.length ? saves : examples);
  let total = $derived(shown.reduce((n, g) => n + g.savedCents, 0));

  function open(g: GoalRow | null, example = false) {
    dialog = { goal: g, kind: g?.kind ?? tab, example };
  }
</script>

{#if available}
  <section data-testid="goals">
    <div class="bar-head">
      <div class="tabs" role="tablist" aria-label="Kind of goal">
        <button role="tab" aria-selected={tab === "save"} onclick={() => (tab = "save")} data-testid="tab-save">Save up</button>
        <button role="tab" aria-selected={tab === "pay_down"} onclick={() => (tab = "pay_down")} data-testid="tab-pay">Pay down</button>
      </div>
      {#if tab === "save"}<button class="add" onclick={() => open(null)} data-testid="goal-add">+ New goal</button>{/if}
    </div>

    {#if viewing.id !== null}
      <p class="viewing-note" role="status">Viewing <strong>{viewing.name}</strong>. Goals you add, change or remove here change this plan only.</p>
    {/if}

    {#if tab === "save"}
      {#if examples.length}
        <div class="example-note" role="note" data-testid="goal-examples-note">
          <b>These are examples.</b> They show how goals work. Open one to make it yours, or add your own; the examples go away once you have a goal.
        </div>
      {/if}
      <div class="list" role="list" aria-label="Save up goals">
        <div class="list-head"><h2>Save up</h2><span class="num">{formatCents(total)}</span></div>
        {#each shown as g (g.name)}
          {@const st = STATUS[g.status]}
          {@const pct = percentOf(g)}
          <div class="row" class:example={examples.length > 0} role="listitem" data-testid="goal-row">
            <button class="hit" onclick={() => open(g, examples.length > 0)} aria-label={`Open ${g.name}`}></button>
            <GoalArt image={g.image} name={g.name} />
            <div class="main">
              <div class="line1">
                <span class="name">{g.name}</span>
                {#if examples.length}<span class="chip example-chip">Example</span>{/if}
                <span class="amt num">{formatCents(g.savedCents)}</span>
              </div>
              <div class="line2">
                {#if g.status === "done"}<span class="chip ok">✓ Reached</span>{:else if st.label}<span class={`chip ${st.tone}`} data-status={g.status}>{st.label}</span>{/if}
                <span class="muted">{goalMeta(g)}{#if g.linkedAccounts?.length}{" · from "}{g.linkedAccounts.join(", ")}{/if}{#if g.ruleLines}{` · ${g.ruleLines} linked by rules`}{/if}</span>
                <span class="of muted num">{pct}% of {formatCents(g.targetCents)}</span>
              </div>
              <div class={`meter ${st.tone}`} role="progressbar" aria-label={`${g.name} progress`} aria-valuenow={Math.min(100, pct)} aria-valuemin="0" aria-valuemax="100">
                <i style={`width:${Math.min(100, pct)}%`}></i>
              </div>
            </div>
            {#if !examples.length && viewing.id !== null}
              <div class="tag"><PlanTag {invoke} plan={viewing.id} {states} onbase={load} key="goals" list="" id={g.id ?? ""} label={g.name} /></div>
            {/if}
          </div>
        {/each}
      </div>
      <p class="foot">Estimates from your own numbers, not advice. Projected dates depend on what you plan to put in each month, or on what you have been keeping.</p>
    {:else}
      {#key payKey}
        <PayDown {invoke} {rows} onopen={(g, debtId) => (dialog = { goal: g, kind: "pay_down", example: false, debtId })} />
      {/key}
    {/if}
  </section>
{/if}

{#if dialog}
  <GoalDialog {invoke} goal={dialog.goal} kind={dialog.kind} example={dialog.example} debtId={dialog.debtId ?? 0} {accounts} onclose={() => (dialog = null)} onsaved={reload} />
{/if}

<style>
  section { display: grid; gap: 14px; }
  .bar-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .tabs { display: inline-flex; gap: 18px; border-bottom: 1px solid var(--line); }
  .tabs button { height: auto; border: 0; background: none; padding: 6px 0 8px; font: 500 14px var(--sans); color: var(--muted); cursor: pointer; border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs button[aria-selected="true"] { color: var(--ink); border-bottom-color: var(--accent); }
  .add { height: auto; font: 500 13px var(--sans); padding: 7px 14px; border-radius: var(--r-sm); border: 1px solid var(--ink); background: var(--ink); color: var(--on-ink); cursor: pointer; box-shadow: 0 1px 2px rgba(28, 24, 18, 0.2); }
  .viewing-note { margin: 0; padding: 8px 12px; border-radius: var(--r-sm); background: var(--accent-soft); }
  .example-note { padding: 10px 14px; border-radius: var(--r-md); border: 1px dashed var(--accent); background: color-mix(in srgb, var(--accent-soft) 55%, var(--surface)); color: var(--body); font-size: 13px; }
  .example-note b { color: var(--ink); }
  .list { background: linear-gradient(180deg, var(--surface), color-mix(in srgb, var(--surface) 92%, var(--paper))); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: 0 1px 0 rgba(255, 255, 255, 0.5) inset, 0 1px 2px rgba(28, 24, 18, 0.06), 0 10px 30px -18px rgba(28, 24, 18, 0.3); overflow: hidden; }
  .list-head { display: flex; justify-content: space-between; align-items: baseline; padding: 14px 18px; border-bottom: 1px solid var(--line); }
  .list-head h2 { margin: 0; font-size: 15px; color: var(--ink); font-weight: 600; }
  .list-head .num { font-size: 16px; font-weight: 600; color: var(--ink); }
  .row { position: relative; display: flex; gap: 14px; align-items: center; padding: 14px 18px; border-bottom: 1px solid var(--line); transition: background 0.15s ease-out, transform 0.15s ease-out, box-shadow 0.15s ease-out; }
  .row:last-child { border-bottom: 0; }
  .row:hover { background: color-mix(in srgb, var(--hover) 45%, var(--surface)); box-shadow: inset 3px 0 0 var(--accent); }
  .row.example { opacity: 0.92; }
  .hit { position: absolute; inset: 0; border: 0; background: none; cursor: pointer; z-index: 1; }
  .hit:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; border-radius: var(--r-md); }
  .tag { position: relative; z-index: 2; }
  .main { flex: 1; min-width: 0; display: grid; gap: 6px; }
  .line1, .line2 { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .name { font-size: 14.5px; color: var(--ink); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .amt { margin-left: auto; color: var(--ink); font-weight: 600; font-size: 14.5px; }
  .line2 { font-size: 12.5px; }
  .line2 .muted { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .of { margin-left: auto; flex: none; }
  .num { font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); }
  .chip { flex: none; font-size: 11px; font-weight: 600; padding: 1px 8px; border-radius: var(--r-pill); background: var(--selected); color: var(--body); }
  .chip.ok { background: var(--ok-soft); color: var(--ok); }
  .chip.warn { background: var(--accent-soft); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  .chip.danger { background: color-mix(in srgb, var(--danger) 14%, var(--surface)); color: var(--danger); }
  .example-chip { background: transparent; border: 1px dashed var(--accent); color: color-mix(in srgb, var(--accent) 50%, var(--ink)); font-weight: 500; }
  .meter { height: 7px; border-radius: var(--r-pill); background: var(--selected); overflow: hidden; box-shadow: inset 0 1px 1.5px rgba(28, 24, 18, 0.14); }
  .meter i { display: block; height: 100%; border-radius: inherit; background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 75%, white), var(--accent)); box-shadow: 0 1px 0 rgba(255, 255, 255, 0.35) inset; transition: width 0.3s ease-out; }
  .meter.ok i { background: linear-gradient(180deg, color-mix(in srgb, var(--ok) 75%, white), var(--ok)); }
  .meter.warn i { background: linear-gradient(180deg, color-mix(in srgb, var(--accent) 70%, white), color-mix(in srgb, var(--accent) 85%, var(--danger))); }
  .meter.danger i { background: linear-gradient(180deg, color-mix(in srgb, var(--danger) 70%, white), var(--danger)); }
  .foot { margin: 0; font-size: 11.5px; color: var(--muted); }
</style>
