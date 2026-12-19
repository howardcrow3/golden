<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import { getGoals, type GoalRow, type Invoke } from "./api";
  import { formatCents } from "./money";
  import WidgetCard from "./WidgetCard.svelte";
  import GoalArt from "./GoalArt.svelte";
  import { STATUS as WORDS, monthYear } from "./goalStatus";

  /** Each goal's progress and whether it is on track; the soonest first. */
  let { invoke, onnavigate }: { invoke?: Invoke; onnavigate?: (page: string) => void } = $props();
  let goals = $state<GoalRow[] | null>(null);

  $effect(() => {
    track("goals", "accounts", "plans");
    getGoals(invoke)
      .then((g) => (goals = Array.isArray(g) ? g : []))
      .catch(() => (goals = []));
  });

  const STATUS = Object.fromEntries(Object.entries(WORDS).map(([k, v]) => [k, v.label])) as Record<GoalRow["status"], string>;
  let saving = $derived(goals?.filter((g) => g.kind !== "pay_down") ?? null);
  let shown = $derived(saving ? [...saving].sort((a, b) => (a.status === "done" ? 1 : 0) - (b.status === "done" ? 1 : 0) || (a.byDate || "9").localeCompare(b.byDate || "9")).slice(0, 5) : []);
  let saved = $derived(saving?.reduce((n, g) => n + g.savedCents, 0) ?? 0);
  let target = $derived(saving?.reduce((n, g) => n + g.targetCents, 0) ?? 0);
  const when = (d: string) => monthYear(d) || "No target date";
</script>

<WidgetCard title="Goals" headline={target > 0 ? `${formatCents(saved, { whole: true })} of ${formatCents(target, { whole: true })}` : ""} page="Goals" {onnavigate} testid="widget-goals">
  {#if shown.length}
    <ul>
      {#each shown as g (g.name)}
        <li>
          <GoalArt image={g.image} name={g.name} size={34} />
          <div class="body">
          <div class="top">
            <span class="name">{g.name}</span>
            <span class="val">{formatCents(g.savedCents, { whole: true })}</span>
          </div>
          <div class="meta">
            {#if STATUS[g.status]}<span class="status {g.status}">{STATUS[g.status]}</span>{/if}
            <span>{when(g.byDate)}</span>
            <span class="of">of {formatCents(g.targetCents, { whole: true })}</span>
          </div>
          <div class="tb-progress" role="progressbar" aria-label={`${g.name} saved`} aria-valuenow={Math.round(g.percent)} aria-valuemin="0" aria-valuemax="100" style={`--v:${Math.min(1, Math.max(0, g.percent / 100))}`}><i></i></div>
          </div>
        </li>
      {/each}
    </ul>
  {:else if goals}
    <p class="empty"><TbGoLink to="Goals">Set a goal</TbGoLink>, such as an emergency fund or a trip, and track it here.</p>
  {/if}
</WidgetCard>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 14px; }
  li { display: flex; gap: 10px; align-items: center; font-size: 13px; }
  .body { flex: 1; min-width: 0; display: grid; gap: 5px; }
  .top, .meta { display: flex; gap: 8px; align-items: center; font-variant-numeric: tabular-nums; }
  .name { flex: 1; color: var(--ink); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .val { color: var(--ink); font-weight: 600; }
  .meta { font-size: 12px; color: var(--muted); }
  .of { margin-left: auto; }
  .status { padding: 1px 7px; border-radius: var(--r-pill); background: var(--selected); color: var(--body); }
  .status.on_track, .status.done, .status.ahead { background: var(--ok-soft); color: var(--ok); }
  .status.behind, .status.past_due { background: var(--accent-soft); color: var(--danger); }
  .empty { color: var(--muted); font-size: 13px; margin: 0; }
</style>
