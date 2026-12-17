<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

  const c = (key: string, title: string, spent: number, budget: number, icon: string, h: number, extra: string[] = []): CardItem & { icon: string; h: number } => {
    const v = spent / budget, left = budget - spent;
    return { key, title, icon, h, details: extra, amount: `$${spent.toLocaleString()}`, amountNote: left >= 0 ? `$${left.toLocaleString()} left of $${budget.toLocaleString()}` : `$${(-left).toLocaleString()} over $${budget.toLocaleString()}`, amountTone: left < 0 ? "danger" : undefined,
      progress: { value: v, tone: v > 1 ? "danger" : "accent" }, chip: v > 1 ? { label: "Over", tone: "danger" } : undefined };
  };
  const groups: CardGroup[] = [
    { key: "ess", title: "Essentials", color: "#257de0", total: "$5,062 of $5,600", progress: { value: 0.9 }, items: [
      c("housing", "Housing", 3120, 3120, "house", 35, ["Mortgage, insurance"]), c("groc", "Groceries", 1240, 1400, "basket", 140, ["18 trips"]), c("util", "Utilities", 520, 600, "lightning", 45), c("gas", "Gas", 182, 480, "gas-pump", 0) ] },
    { key: "life", title: "Lifestyle", color: "#d0674f", total: "$2,560 of $2,600", progress: { value: 0.98 }, items: [
      c("dining", "Dining", 860, 600, "fork-knife", 20, ["24 places"]), c("travel", "Travel", 740, 1000, "airplane-tilt", 210, ["Japan trip deposit"]), c("shop", "Shopping", 480, 600, "shopping-bag", 300), c("subs", "Subscriptions", 480, 400, "television", 260, ["11 services"]) ] },
    { key: "save", title: "Saving and giving", color: "#3f9b6b", total: "$2,240 of $2,400", progress: { value: 0.93 }, items: [
      c("goals", "Toward goals", 1740, 1900, "target", 150, ["4 goals"]), c("give", "Giving", 500, 500, "hand-heart", 330) ] },
  ];
  const byKey = new Map(groups.flatMap((g) => g.items).map((i) => [i.key, i as CardItem & { icon: string; h: number }]));
</script>

{#snippet lead(item: CardItem)}
  {@const it = byKey.get(item.key)!}
  <span class="m-lead" style={`--h:${it.h};width:100%;height:100%;border-radius:0`}><TbIcon name={it.icon} weight="duotone" /></span>
{/snippet}

<Shell active="Budget">
  <header class="m-top">
    <div><h1>Budget</h1><p>What you planned, what you spent, and what's left.</p></div>
    <div class="m-tools">
      <span class="step"><button class="m-ghost" aria-label="Previous month"><TbIcon name="caret-left" size={14} /></button><b>December 2026</b><button class="m-ghost" aria-label="Next month"><TbIcon name="caret-right" size={14} /></button></span>
      <span class="m-seg"><button class="on">Month</button><button>Year</button><button>Decade</button></span>
    </div>
  </header>
  <section class="m-tiles">
    <article class="m-tile inverse"><span class="tb-icon-tile"><TbIcon name="wallet" weight="duotone" /></span><b class="v">$71 a day</b><span class="l">Safe to spend</span><span class="n">for the 15 days left in December</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="info"><TbIcon name="calculator" weight="duotone" /></span><b class="v">$10,600</b><span class="l">Budgeted</span><span class="n">$14,200 income expected</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="accent"><TbIcon name="shopping-bag" weight="duotone" /></span><b class="v">$9,862</b><span class="l">Spent so far</span><span class="n warn">93% with 52% of the month gone</span></article>
    <article class="m-tile"><span class="tb-icon-tile" data-tone="danger"><TbIcon name="warning-circle" weight="duotone" /></span><b class="v">2</b><span class="l">Over budget</span><span class="n">Dining, Subscriptions</span></article>
  </section>
  <TbCardList {groups} label="Budget" noun={{ one: "category", many: "categories" }} {lead} onopen={() => {}} />
</Shell>

<style>
  .step { display: inline-flex; align-items: center; gap: 10px; } .step b { color: var(--ink); font-size: 14px; min-width: 120px; text-align: center; } .step .m-ghost { width: 34px; padding: 0; justify-content: center; }
</style>
