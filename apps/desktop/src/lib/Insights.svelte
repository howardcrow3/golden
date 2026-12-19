<script lang="ts">
  import { PLAN, track } from "./dataChanges.svelte";
  import TbPanelHead from "../turtlebox/TbPanelHead.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { getInsights, type Insight, type Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let items = $state<Insight[]>([]);
  const ICON: Record<string, string> = { savings: "piggy-bank", category_up: "trend-up", overspent: "warning-circle", needs_category: "tag" };
  const TONE: Record<string, string> = { savings: "ok", category_up: "warn", overspent: "danger", needs_category: "accent" };

  $effect(() => {
    track(...PLAN, "categories");
    getInsights(invoke)
      .then((r) => (items = r))
      .catch(() => (items = []));
  });
</script>

{#if items.length}
  <section class="tb-section" data-testid="insights">
    <TbPanelHead icon="lightbulb" title="What stands out" />
    <ul>
      {#each items as i}
        <li data-kind={i.kind}><span class="ic" data-tone={TONE[i.kind] ?? "accent"}><TbIcon name={ICON[i.kind] ?? "sparkle"} weight="duotone" size={16} /></span><span>{i.text}</span></li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  section { margin-top: 16px; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 8px; }
  li { display: flex; align-items: center; gap: 12px; padding: 10px 12px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); font-size: 13px; color: var(--body); }
  .ic { flex: none; display: grid; place-items: center; width: 28px; height: 28px; border-radius: 9px; background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); color: var(--accent); }
  .ic[data-tone="ok"] { color: var(--ok); }
  .ic[data-tone="warn"] { color: var(--warn); }
  .ic[data-tone="danger"] { color: var(--danger); }
</style>
