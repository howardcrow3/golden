<script lang="ts">
  // A stage's sections as a checklist, as in the Setup mock: a round mark, the section, its answer
  // and one link. Open sections also take the other two answers (I don't have any, Do it later),
  // the pattern every setup section shares.
  import type { OnboardingSection } from "../api";

  let {
    sections,
    label,
    busy = false,
    onstart,
    onanswer,
  }: {
    sections: OnboardingSection[];
    label: string;
    busy?: boolean;
    onstart: (s: OnboardingSection) => void;
    onanswer: (s: OnboardingSection, a: "none" | "later" | "done" | null) => void;
  } = $props();

  const ANSWER: Record<OnboardingSection["status"], string> = {
    found: "Found in your statements",
    open: "Not answered",
    none: "I don't have any",
    later: "Left for later",
    done: "Done",
  };
</script>

<ol class="secs" aria-label={label}>
  {#each sections as s (s.key)}
    <li data-status={s.status}>
      <span class="mark" aria-hidden="true">
        {#if s.status === "done" || s.status === "none"}<svg viewBox="0 0 16 16"><path d="M4 8.5l2.6 2.5L12 5.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}
      </span>
      <span class="t" title={s.detail}>{s.title}</span>
      <span class="a" class:found={s.status === "found"}>{ANSWER[s.status]}</span>
      <span class="acts">
        {#if s.status === "done" || s.status === "none"}
          <button type="button" class="link" disabled={busy} onclick={() => onanswer(s, null)} aria-label={`Change the answer for ${s.title}`}>Edit</button>
        {:else if s.status === "later"}
          <button type="button" class="link" disabled={busy} onclick={() => { onanswer(s, null); onstart(s); }} aria-label={`Do ${s.title} now`}>Do it now</button>
        {:else if s.status === "found"}
          <button type="button" class="link" onclick={() => onstart(s)} aria-label={`${s.action}: ${s.title}`}>Review</button>
        {:else}
          <button type="button" class="link quiet" disabled={busy} onclick={() => onanswer(s, "none")} aria-label={`I don't have any ${s.title.toLowerCase()}`}>I don't have any</button>
          <button type="button" class="link quiet" disabled={busy} onclick={() => onanswer(s, "later")} aria-label={`Do ${s.title.toLowerCase()} later`}>Later</button>
          <button type="button" class="link" onclick={() => onstart(s)} aria-label={`${s.action}: ${s.title}`}>Start</button>
        {/if}
      </span>
    </li>
  {/each}
</ol>

<style>
  .secs { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 22px minmax(0, 1fr) auto auto; align-items: center; gap: 14px; padding: 13px 2px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  .mark { width: 20px; height: 20px; border-radius: 50%; box-sizing: border-box; display: grid; place-items: center; box-shadow: inset 0 0 0 1.5px var(--line); color: var(--raised); }
  .mark svg { width: 13px; height: 13px; }
  li[data-status="done"] .mark, li[data-status="none"] .mark { background: var(--ok); box-shadow: none; }
  li[data-status="found"] .mark { background: var(--accent-soft); box-shadow: none; }
  li[data-status="later"] .mark { box-shadow: none; border: 1.5px dashed var(--muted); }
  .t { font-size: 14.5px; font-weight: 500; color: var(--ink); }
  .a { font-size: 13px; color: var(--muted); text-align: right; }
  .a.found { color: color-mix(in srgb, var(--accent) 60%, var(--ink)); }
  .acts { display: inline-flex; gap: 12px; justify-content: flex-end; min-width: 64px; }
  .link { align-self: center; border: 0; background: none; box-shadow: none; height: auto; min-height: 0; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13px; font-weight: 400; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  /* The other answers show when the row is pointed at or tabbed into, so the list stays calm. */
  .link.quiet { color: var(--muted); text-decoration: none; opacity: 0; transition: opacity .15s; }
  li:hover .link.quiet, li:focus-within .link.quiet { opacity: 1; }
  .link.quiet:hover:not(:disabled) { text-decoration: underline; }
  .link:hover:not(:disabled) { color: var(--ink); background: none; }
</style>
