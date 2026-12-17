<script lang="ts">
  import type { Snippet } from "svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  let { active = "Overview", children }: { active?: string; children: Snippet } = $props();
  const nav = [
    ["Overview", "squares-four"], ["Net worth", "chart-line-up"], ["Transactions", "list-bullets"], ["Cash flow", "arrows-left-right"],
    ["Budget", "calculator"], ["Investments", "chart-pie-slice"], ["Loans", "hand-coins"], ["Goals", "target"],
    ["Retirement", "island"], ["Documents", "files"], ["Ask", "chat-centered-text"],
  ];
</script>

<div class="frame">
  <aside class="side">
    <div class="brand"><span class="mark"><TbIcon name="coins" weight="duotone" size={18} /></span><b>Golden</b></div>
    <nav>
      {#each nav as [label, icon] (label)}
        <a class:on={label === active} href="#/"><TbIcon name={icon} weight={label === active ? "duotone" : "regular"} size={17} />{label}</a>
      {/each}
    </nav>
    <div class="foot"><span class="av">H</span><span><b>Howard</b><small>Golden + Turtle AI</small></span></div>
  </aside>
  <main>{@render children()}</main>
</div>

<style>
  .frame { display: grid; grid-template-columns: 216px 1fr; gap: 20px; padding: 20px; background: var(--canvas); min-height: 100vh; box-sizing: border-box; font-family: var(--sans); }
  .side { background: var(--raised); border-radius: 18px; box-shadow: var(--sheen), var(--elev-1); padding: 18px 12px; display: flex; flex-direction: column; gap: 18px; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 0 8px; color: var(--ink); font-size: 15px; }
  .mark { width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center; color: var(--on-accent); background: linear-gradient(155deg, #e6c47a, #c4953c); box-shadow: inset 0 1px 0 rgba(255,255,255,.4), 0 2px 6px -2px rgba(150,100,20,.5); }
  nav { display: grid; gap: 2px; }
  nav a { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 10px; color: var(--body); text-decoration: none; font-size: 13px; }
  nav a.on { background: var(--raised-2); color: var(--ink); font-weight: 600; box-shadow: var(--sheen), var(--elev-1); }
  nav a.on :global(.tb-icon) { color: var(--accent); }
  .foot { margin-top: auto; display: flex; gap: 10px; align-items: center; padding: 10px; border-radius: 12px; background: var(--sunken); box-shadow: var(--well); font-size: 12.5px; color: var(--ink); }
  .foot small { display: block; color: var(--muted); font-size: 11px; }
  .av { width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center; background: var(--inverse); color: var(--on-inverse); font-weight: 600; }
  main { min-width: 0; padding: 8px 8px 24px; }
</style>
