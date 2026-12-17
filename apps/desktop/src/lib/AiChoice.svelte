<script lang="ts">
  // The three places Golden's AI can run, used by first-run setup and by Settings, AI, so both
  // write the same choice. "On this computer" comes first and cloud is never preselected.
  type Choice = "local" | "cloud" | "off";
  let {
    value = $bindable<Choice | "">(""),
    modelNote = "",
    cloudNote = "50 free credits, then Turtle AI",
    cloudTag = "50 free credits",
    onchange,
  }: { value?: Choice | ""; modelNote?: string; cloudNote?: string; cloudTag?: string; onchange?: (v: Choice) => void } = $props();

  const choices: { key: Choice; title: string; tag?: string; text: string }[] = [
    {
      key: "local",
      title: "On this computer",
      tag: "Private",
      text: "Nothing leaves your computer and it works offline. Answers are slower and simpler.",
    },
    {
      key: "cloud",
      title: "Turtle AI cloud",
      text: "Faster, better answers. Only what a feature needs is sent, and nothing is kept after the reply. Your bank sign-in and account numbers are never sent.",
    },
    {
      key: "off",
      title: "No AI for now",
      text: "Golden uses its built-in rules instead of a model. Everything else works as usual.",
    },
  ];

  function pick(k: Choice) {
    value = k;
    onchange?.(k);
  }
</script>

<div class="choices" role="radiogroup" aria-label="Where AI runs">
  {#each choices as c (c.key)}
    <label class="choice" class:sel={value === c.key} data-testid={`ai-choice-${c.key}`}>
      <input type="radio" name="ai-mode" value={c.key} checked={value === c.key} onchange={() => pick(c.key)} />
      <div>
        <b>{c.title}{#if c.key === "cloud" ? cloudTag : c.tag}<span class="tag" class:ok={c.key === "local"}>{c.key === "cloud" ? cloudTag : c.tag}</span>{/if}</b>
        <p>{c.text}</p>
      </div>
      <span class="note">{c.key === "local" ? modelNote || "Free" : c.key === "cloud" ? cloudNote : "Nothing to download"}</span>
    </label>
  {/each}
</div>

<style>
  .choices { display: grid; gap: 10px; }
  .choice { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 12px; align-items: start; background: var(--sunken); box-shadow: var(--well); border-radius: 14px; padding: 14px 16px; cursor: pointer; transition: background 0.15s, box-shadow 0.15s; }
  .choice.sel { background: var(--raised-2); box-shadow: inset 0 0 0 1.5px var(--accent), var(--sheen), var(--elev-1); }
  .choice:has(input:focus-visible) { outline: 2px solid var(--accent); outline-offset: 2px; }
  .choice input { margin-top: 4px; accent-color: var(--ink); }
  b { font-size: 15px; font-weight: 600; display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  p { margin: 4px 0 0; color: var(--body); font-size: 13px; }
  .note { font-size: 12.5px; color: var(--muted); text-align: right; white-space: nowrap; }
  .tag { font-size: 11.5px; font-weight: 500; padding: 2px 8px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--ink); }
  .tag.ok { background: color-mix(in srgb, var(--ok) 14%, transparent); color: var(--ok); }
  @media (max-width: 640px) {
    .choice { grid-template-columns: auto minmax(0, 1fr); }
    .note { grid-column: 2; text-align: left; }
  }
</style>
