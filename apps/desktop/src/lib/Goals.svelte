<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Goals: Save up (things to save for) and Pay down (every card and loan, cleared over time).
  // With nothing set up yet the screen shows an empty state and no figures at all: no example
  // goals or debts, and no headline tiles, so nothing can read as the person's own money.
  // Rows use the shared card list.
  import "./goals.css";
  import GoalArt from "./GoalArt.svelte";
  import GoalDialog from "./GoalDialog.svelte";
  import PayDown from "./PayDown.svelte";
  import PlanTag from "./PlanTag.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";
  import { GOAL_IDEAS, goalFromIdea, goalChip, goalMeta, monthYear, percentOf } from "./goalStatus";
  import { getGoals, itemStates, listAccounts, viewedPlan, type AccountRow, type GoalKind, type GoalRow, type Invoke } from "./api";
  import { formatCents } from "./money";
  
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
    track("goals", "accounts", "plans");
    load();
    listAccounts(invoke)
      .then((a) => (accounts = Array.isArray(a) ? a : []))
      .catch(() => (accounts = []));
  });

  let saves = $derived(rows.filter((g) => g.kind !== "pay_down"));
  let shown = $derived(saves);
  let byName = $derived(new Map(shown.map((g) => [g.name, g])));
  let saved = $derived(shown.reduce((n, g) => n + g.savedCents, 0));
  let target = $derived(shown.reduce((n, g) => n + g.targetCents, 0));
  let open = $derived(shown.filter((g) => g.status !== "done"));
  let dated = $derived(open.filter((g) => g.byDate));
  let good = $derived(dated.filter((g) => g.status === "ahead" || g.status === "on_track"));
  let attention = $derived(dated.find((g) => g.status === "behind" || g.status === "past_due") ?? null);
  let monthly = $derived(open.reduce((n, g) => n + (g.monthlyCents ?? g.paceCents ?? 0), 0));
  let next = $derived([...open].filter((g) => g.projected).sort((a, b) => a.projected!.localeCompare(b.projected!))[0] ?? null);
  const whole = (c: number) => formatCents(c, { whole: true });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;

  let groups = $derived<CardGroup[]>([
    {
      key: "save",
      title: "Saving up",
      color: "var(--ok)",
      total: `${whole(saved)} of ${whole(target)}`,
      progress: { value: target ? saved / target : 0, label: `${target ? Math.round((saved * 100) / target) : 0}%` },
      items: shown.map((g): CardItem => {
        const pct = percentOf(g);
        const chip = goalChip(g);
        const from = g.linkedAccounts?.length ? `from ${g.linkedAccounts.join(", ")}` : "";
        const rules = g.ruleLines ? `${g.ruleLines} linked by rules` : "";
        const plan = g.status !== "done" && !g.byDate && g.monthlyCents ? `${whole(g.monthlyCents)} a month` : "";
        return {
          key: g.name,
          title: g.name,
          chip,
          details: [g.status === "done" && g.byDate ? `Reached by ${monthYear(g.byDate)}` : goalMeta(g), plan, from, rules],
          amount: whole(g.savedCents),
          amountNote: `${pct}% of ${whole(g.targetCents)}`,
          progress: { value: pct / 100, tone: chip?.tone === "warn" || chip?.tone === "danger" ? chip.tone : pct >= 100 ? "ok" : chip?.tone === "ok" ? "ok" : "accent" },
        };
      }),
    },
  ]);

  function openGoal(g: GoalRow | null, example = false) {
    dialog = { goal: g, kind: g?.kind ?? tab, example };
  }
</script>

{#snippet lead(item: CardItem)}
  {@const g = byName.get(String(item.key))}
  <span class="gl-lead"><GoalArt image={g?.image ?? ""} name={item.title} size={56} /></span>
{/snippet}
{#snippet actions(item: CardItem)}
  {@const g = byName.get(String(item.key))}
  {#if g && viewing.id !== null}
    <PlanTag {invoke} plan={viewing.id} {states} onbase={load} key="goals" list="" id={g.id ?? ""} label={g.name} />
  {/if}
{/snippet}

<header class="gl-top">
  <div>
    <h1>Goals</h1>
    <p>Save up for what matters and pay down what you owe.</p>
  </div>
  {#if available}
  <div class="gl-tools">
    <span class="gl-seg" role="tablist" aria-label="Kind of goal">
      <button role="tab" aria-selected={tab === "save"} onclick={() => (tab = "save")} data-testid="tab-save"><TbIcon name="piggy-bank" size={15} />Save up</button>
      <button role="tab" aria-selected={tab === "pay_down"} onclick={() => (tab = "pay_down")} data-testid="tab-pay"><TbIcon name="trend-down" size={15} />Pay down</button>
    </span>
    <button class="gl-primary" onclick={() => openGoal(null)} data-testid="goal-add"><TbIcon name="plus" size={14} />{tab === "save" ? "Add goal" : "Pay-down goal"}</button>
  </div>
  {/if}
</header>
{#if available}
  <section data-testid="goals">

    {#if viewing.id !== null}
      <p class="gl-note-box" role="status"><TbIcon name="info" size={16} /><span>Viewing <b>{viewing.name}</b>. Goals you add, change or remove here change this plan only.</span></p>
    {/if}

    {#if tab === "save" && !shown.length}
      <div class="gl-empty" data-testid="goals-empty">
        <span class="tb-icon-tile" data-tone="accent"><TbIcon name="target" weight="duotone" /></span>
        <h2>No goals yet</h2>
        <p>Add something you're saving for, like a trip or a rainy-day fund. Golden tracks it from your own accounts and shows when you'll get there.</p>
        <button class="gl-primary" onclick={() => openGoal(null)} data-testid="goals-empty-add"><TbIcon name="plus" size={14} />Add a goal</button>
        <div class="gl-ideas" aria-label="Start from an idea">
          <span>Or start from an idea:</span>
          {#each GOAL_IDEAS as idea (idea.name)}
            <button class="gl-idea" onclick={() => openGoal(goalFromIdea(idea), true)} data-testid="goal-idea"><GoalArt image={idea.image} name={idea.name} size={24} />{idea.name}</button>
          {/each}
        </div>
      </div>
    {:else if tab === "save"}
      <div class="gl-hero">
        <article class="gl-tile gl-inverse">
          <span class="tb-icon-tile" data-tone="accent"><TbIcon name="target" weight="duotone" /></span>
          <span class="gl-lbl">Saved toward goals</span>
          <b class="gl-val" data-testid="goals-saved">{whole(saved)}</b>
          <span class="gl-note">of {whole(target)} across {plural(shown.length, "goal")}</span>
        </article>
        <article class="gl-tile">
          <span class="tb-icon-tile" data-tone="ok"><TbIcon name="check-circle" weight="duotone" /></span>
          <b class="gl-val">{dated.length ? `${good.length} of ${dated.length}` : "—"}</b>
          <span class="gl-lbl">On track or ahead</span>
          <span class="gl-note">{attention ? `${attention.name} needs attention` : dated.length ? "Every dated goal is on pace" : "Give a goal a date to see its pace"}</span>
        </article>
        <article class="gl-tile">
          <span class="tb-icon-tile" data-tone="accent"><TbIcon name="calendar-check" weight="duotone" /></span>
          <b class="gl-val">{whole(monthly)}</b>
          <span class="gl-lbl">Set aside each month</span>
          <span class="gl-note">{monthly ? "Planned, or kept lately" : "Plan a monthly amount on a goal"}</span>
        </article>
        <article class="gl-tile">
          <span class="tb-icon-tile" data-tone="info"><TbIcon name="sparkle" weight="duotone" /></span>
          <b class="gl-val">{next ? monthYear(next.projected) : "—"}</b>
          <span class="gl-lbl">Next goal reached</span>
          <span class="gl-note">{next ? next.name : "Shows once a goal has a pace"}</span>
        </article>
      </div>

      <div data-testid="goal-list">
        <TbCardList {groups} label="Save up goals" noun="goal" size="large" collapsible={false} {lead} {actions} onopen={(item) => openGoal(byName.get(String(item.key)) ?? null)} />
      </div>
      <p class="gl-foot">Estimates from your own numbers, not advice. Projected dates depend on what you plan to put in each month, or on what you have been keeping.</p>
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
  section { display: block; }
  .gl-lead :global(.tile) { width: 100%; height: 100%; border-radius: inherit; }
</style>
