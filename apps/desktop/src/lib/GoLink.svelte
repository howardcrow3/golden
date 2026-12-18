<script lang="ts">
  // A link inside a sentence ("Import a statement, connect a bank, or add one by hand")
  // that takes the person to the place it names. See goTo.ts for the targets.
  import type { Snippet } from "svelte";
  import { goTo, type GoTarget } from "./goTo";

  let { to, onclick, children }: { to: GoTarget; onclick?: () => void; children: Snippet } = $props();
</script>

<button type="button" class="link" data-goto={to} onclick={() => (onclick ? onclick() : goTo(to))}>{@render children()}</button>
