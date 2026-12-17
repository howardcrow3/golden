<script lang="ts">
  import type { Snippet } from "svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  // Design 2.0 panel heading: a duotone icon tile, the title, an optional line under it and tools on the right.
  let {
    icon,
    title,
    tone = "accent",
    sub = "",
    tools,
  }: { icon: string; title: string; tone?: string; sub?: string; tools?: Snippet } = $props();
</script>

<header class="phead">
  <span class="tb-icon-tile" data-tone={tone}><TbIcon name={icon} weight="duotone" size={18} /></span>
  <div class="t"><h2>{title}</h2>{#if sub}<p>{sub}</p>{/if}</div>
  {#if tools}<div class="tools">{@render tools()}</div>{/if}
</header>

<style>
  .phead { flex: 1 0 100%; display: flex; align-items: center; gap: 12px; margin: 0 0 14px; }
  .t { flex: 1; min-width: 0; }
  .t h2 { margin: 0; }
  .t p { margin: 2px 0 0; color: var(--muted); font-size: 12.5px; }
  .tools { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
</style>
