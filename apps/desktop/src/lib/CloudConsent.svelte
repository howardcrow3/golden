<script lang="ts">
  // Shown the first time Turtle AI cloud is chosen, in setup or in Settings. Keeping AI on this
  // computer is an equal choice, and the dialog says exactly what is sent and what never is.
  let {
    minimize = true,
    onaccept,
    oncancel,
  }: { minimize?: boolean; onaccept: (minimize: boolean) => void; oncancel: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let keepOut = $state(minimize);

  // Escape cancels this dialog only. Caught before it bubbles, so the Settings window or setup
  // behind it doesn't also close.
  $effect(() => {
    const onkeydown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      oncancel();
    };
    window.addEventListener("keydown", onkeydown, true);
    return () => window.removeEventListener("keydown", onkeydown, true);
  });
</script>

<div class="tb-scrim consent-scrim">
  <div class="tb-modal consent" role="dialog" aria-modal="true" aria-labelledby="consent-title">
    <div class="tb-mbody">
      <h2 id="consent-title">Use Turtle AI cloud in Golden?</h2>
      <p>Golden will send only what each feature needs to High Turtle's AI service on Amazon Web Services in the US. Replies come straight back and nothing is kept.</p>
      <div class="two">
        <div>
          <b>Sent when you use a cloud feature</b>
          <ul>
            <li>Your question</li>
            <li>Merchant names, amounts and dates</li>
            <li>Category totals and rounded plan facts</li>
            <li>Your licence key, to sign in</li>
          </ul>
        </div>
        <div>
          <b>Never sent</b>
          <ul>
            <li>Account and routing numbers</li>
            <li>Bank sign-in details</li>
            <li>Statements or files on your computer</li>
          </ul>
        </div>
      </div>
      <label class="check">
        <input type="checkbox" bind:checked={keepOut} />
        Keep names, email addresses and phone numbers out of what is sent
      </label>
      <div class="btns">
        <button type="button" class="primary" onclick={() => onaccept(keepOut)}>Turn on cloud AI</button>
        <button type="button" onclick={oncancel}>Keep it on this computer</button>
      </div>
      <p class="fine">You can switch back any time in Settings, AI. When cloud can't answer, Golden answers on this computer instead.</p>
    </div>
  </div>
</div>

<style>
  .consent-scrim { z-index: 60; }
  .consent { grid-template-columns: 1fr; width: min(540px, 100%); height: auto; max-height: 100%; }
  .consent .tb-mbody { padding: 24px; display: grid; gap: 14px; overflow: auto; }
  h2 { margin: 0; font-size: 18px; }
  p { margin: 0; color: var(--body); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .two > div { background: var(--paper); border: 1px solid var(--line); border-radius: var(--r-md); padding: 12px; }
  .two b { display: block; font-size: 12.5px; margin-bottom: 6px; }
  .two ul { margin: 0; padding-left: 16px; font-size: 12.5px; color: var(--body); display: grid; gap: 2px; }
  .check { display: flex; gap: 8px; align-items: center; font-size: 13px; color: var(--body); }
  .btns { display: flex; gap: 8px; flex-wrap: wrap; }
  .fine { font-size: 12.5px; color: var(--muted); }
  @media (max-width: 560px) { .two { grid-template-columns: 1fr; } }
</style>
