<script lang="ts">
  // First open, as in the onboarding mock: what setup is, its three stages and how long each takes.
  let { onstart, onlook }: { onstart: () => void; onlook: () => void } = $props();
  const STAGES: [string, string][] = [
    ["1 · Add your accounts", "About 5 minutes"],
    ["2 · Tidy what came in", "About 5 minutes"],
    ["3 · Your household", "About 3 minutes"],
  ];
</script>

<div class="wrap">
  <section class="welcome" aria-labelledby="welcome-title" data-testid="setup-welcome">
    <div class="top">
      <p class="kicker">Welcome to Golden</p>
      <h1 id="welcome-title">Let's get your whole financial picture in three short stages.</h1>
      <p class="lede">You start by connecting your banks or adding statements you already have. Golden reads them on this computer, so most of what it asks later is already filled in. Each stage ends with something new to see. Your plans, like when to retire or a house to buy, come after, whenever you're ready.</p>
    </div>
    <ol class="stages">
      {#each STAGES as [t, m] (t)}<li><b>{t}</b><span>{m}</span></li>{/each}
    </ol>
    <div class="acts">
      <button type="button" class="go" onclick={onstart}>Add your accounts</button>
      <button type="button" class="link" onclick={onlook}>Look around first</button>
      <span class="hint">You can stop after any stage and pick up later.</span>
    </div>
  </section>
</div>

<style>
  .wrap { min-height: calc(100vh - 56px); display: grid; place-items: center; }
  .welcome { width: min(760px, 100%); box-sizing: border-box; background: var(--raised); border-radius: 20px; box-shadow: var(--sheen), var(--elev-1); padding: 48px; display: flex; flex-direction: column; gap: 28px; }
  .top { display: flex; flex-direction: column; gap: 10px; }
  .kicker { margin: 0; font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  h1 { margin: 0; font-size: 36px; line-height: 1.15; font-weight: 700; letter-spacing: -0.02em; text-transform: none; color: var(--ink); }
  .lede { margin: 0; font-size: 15px; line-height: 1.6; color: var(--body); }
  .stages { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  .stages li { display: flex; flex-direction: column; gap: 2px; padding: 14px 16px; border-radius: 12px; background: var(--sunken); }
  .stages b { font-size: 14px; color: var(--ink); }
  .stages span { font-size: 12.5px; color: var(--body); }
  .acts { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; }
  .go { display: inline-flex; align-items: center; min-height: 46px; height: auto; padding: 0 22px; border: 0; border-radius: 999px; background: var(--ink); color: var(--raised); box-shadow: none; font-size: 14.5px; font-weight: 600; cursor: pointer; }
  .link { min-height: 0; align-self: center; border: 0; background: none; box-shadow: none; height: auto; padding: 0; color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-size: 13.5px; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .hint { font-size: 12.5px; color: var(--muted); }
</style>
