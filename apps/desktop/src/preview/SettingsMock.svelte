<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";

  const sections = [
    ["General", "gear-six"], ["Family", "users-three"], ["Privacy", "lock"], ["Turtle AI", "sparkle"], ["Usage", "pulse"],
    ["Connections", "plugs-connected"], ["Documents", "files"], ["Backups", "cloud-arrow-up"], ["Plans", "strategy"], ["Licence", "seal-check"],
  ];
</script>

{#snippet toggle(on: boolean)}<span class="tg" class:on><i></i></span>{/snippet}

<Shell active="">
  <header class="m-top">
    <div><h1>Settings</h1><p>How Golden works for you.</p></div>
    <div class="m-tools"><button class="m-ghost"><TbIcon name="magnifying-glass" size={14} />Find a setting</button></div>
  </header>

  <div class="layout">
    <nav class="m-panel snav">
      {#each sections as [n, ic], i (n)}<a href="#/" class:on={i === 2}><TbIcon name={ic} weight={i === 2 ? "duotone" : "regular"} size={16} />{n}</a>{/each}
    </nav>

    <div class="col">
      <article class="m-tile inverse priv">
        <span class="tb-icon-tile"><TbIcon name="shield-check" weight="duotone" size={20} /></span>
        <div><span class="v">Private mode is on</span><span class="n">Everything stays on this Mac. Nothing goes to the cloud, AI runs on the local model, and bank sync is off.</span></div>
        {@render toggle(true)}
      </article>

      <article class="m-panel">
        <header><h2>What leaves this Mac</h2></header>
        <div class="rows">
          <div class="m-row r"><span class="tb-icon-tile" data-tone="ok"><TbIcon name="robot" weight="duotone" size={18} /></span><span class="m-stack"><b>AI on this Mac</b><small>Local model, 4.1 GB. Answers stay here.</small></span>{@render toggle(true)}</div>
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="cloud" weight="duotone" size={18} /></span><span class="m-stack"><b>Turtle AI in the cloud</b><small>Faster, smarter answers. Off in Private mode.</small></span>{@render toggle(false)}</div>
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="bank" weight="duotone" size={18} /></span><span class="m-stack"><b>Bank sync with Plaid</b><small>Off in Private mode. Statements still import.</small></span>{@render toggle(false)}</div>
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="heartbeat" weight="duotone" size={18} /></span><span class="m-stack"><b>Anonymous diagnostics</b><small>Crash reports only, never your numbers.</small></span>{@render toggle(false)}</div>
        </div>
      </article>

      <article class="m-panel">
        <header><h2>Lock and encryption</h2></header>
        <div class="rows">
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="fingerprint" weight="duotone" size={18} /></span><span class="m-stack"><b>Unlock with Touch ID</b><small>Ask after 15 minutes away.</small></span>{@render toggle(true)}</div>
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="key" weight="duotone" size={18} /></span><span class="m-stack"><b>Database encryption</b><small>SQLCipher, AES-256. Key kept in your Keychain.</small></span><span class="pill">On</span></div>
          <div class="m-row r"><span class="tb-icon-tile"><TbIcon name="eye-slash" weight="duotone" size={18} /></span><span class="m-stack"><b>Hide amounts</b><small>Blur numbers when sharing your screen. Press ⌘⇧H.</small></span>{@render toggle(false)}</div>
        </div>
      </article>
    </div>
  </div>
</Shell>

<style>
  .layout { display: grid; grid-template-columns: 220px minmax(0, 1fr); gap: 18px; align-items: start; }
  .snav { display: grid; gap: 2px; padding: 10px; }
  .snav a { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 10px; color: var(--body); font-size: 13px; text-decoration: none; }
  .snav a.on { background: var(--sunken); box-shadow: var(--well); color: var(--ink); font-weight: 600; }
  .snav a.on :global(.tb-icon) { color: var(--accent); }
  .col { display: grid; gap: 18px; }
  .priv { grid-template-columns: auto 1fr auto; align-items: center; gap: 16px; }
  .priv .v { margin: 0; font-size: 18px; display: block; } .priv .n { display: block; margin-top: 4px; max-width: 560px; line-height: 1.45; }
  .rows { display: grid; gap: 2px; margin: -6px -10px 0; }
  .r { grid-template-columns: auto 1fr auto; padding: 12px 10px; }
  .tg { width: 38px; height: 22px; border-radius: 99px; background: var(--sunken); box-shadow: var(--well); position: relative; flex: none; transition: background .2s; }
  .tg i { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: linear-gradient(180deg, #fff, #f1ede4); box-shadow: 0 1px 2px rgba(0,0,0,.25), 0 2px 5px -1px rgba(0,0,0,.2); transition: left .2s; }
  .tg.on { background: linear-gradient(180deg, color-mix(in srgb, var(--ok) 80%, #fff), var(--ok)); box-shadow: inset 0 1px 2px rgba(0,0,0,.15); } .tg.on i { left: 19px; }
  .pill { font-size: 12px; font-weight: 600; color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); padding: 3px 10px; border-radius: 99px; }
</style>
