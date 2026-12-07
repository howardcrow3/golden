<script lang="ts" module>
  /** "Dec 7, 2:05 PM" from seconds since 1970. */
  export function atLabel(secs: number): string {
    return new Date(secs * 1000).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

<script lang="ts">
  // Settings, Assistants: let an AI assistant app (Claude Desktop and others that speak MCP)
  // read Golden's data on this computer. Off by default; turning it on ends Private mode.
  import { addToClaudeDesktop, assistantsPage, clearAssistantLog, setAssistantAccess, type AssistantsPage, type Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let p = $state<AssistantsPage | null>(null);
  let error = $state("");
  let note = $state("");
  let busy = $state(false);

  $effect(() => {
    assistantsPage(invoke)
      .then((v) => (p = v))
      .catch((e) => (error = String(e instanceof Error ? e.message : e)));
  });

  async function run(f: () => Promise<AssistantsPage>, done = "") {
    busy = true;
    error = "";
    note = "";
    try {
      p = await f();
      note = done;
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    } finally {
      busy = false;
    }
  }

  async function copy() {
    if (!p) return;
    try {
      await navigator.clipboard.writeText(p.setup.configJson);
      note = "Copied.";
    } catch {
      error = "Couldn't copy. Select the text and copy it instead.";
    }
  }
</script>

<h1>Assistants</h1>
{#if error}<p class="err" role="alert" data-testid="assist-error">{error}</p>{/if}
{#if p}
  <section class="card">
    <label class="line">
      <span><b>Let AI assistants read my Golden data</b></span>
      <input type="checkbox" checked={p.access.enabled} disabled={busy} onchange={(e) => run(() => setAssistantAccess((e.currentTarget as HTMLInputElement).checked, invoke))} data-testid="assist-toggle" />
    </label>
    <p class="muted">An assistant app on this computer, such as Claude Desktop, can then answer questions like "how much did we spend on dining this year?" or "does our plan still work if I retire at 62?" from your Golden data. Golden starts only when the assistant asks, answers on this computer and opens no network port. Assistants can only read: they can't import, change or delete anything.</p>
    {#if p.access.enabled}
      <p class="warn" data-testid="assist-private">Golden is not in Private mode while this is on. A cloud assistant sends what it reads to its own AI service, and Golden can't see or limit what happens after that. Turn this off to stop all assistant access at once.</p>
    {/if}
  </section>

  <section class="card">
    <h2>Set up Claude Desktop</h2>
    {#if p.setup.warning}<p class="warn" data-testid="assist-warning">{p.setup.warning}</p>{/if}
    {#if p.setup.claudeHasGolden}
      <p class="ok" data-testid="assist-claude-ok">Claude Desktop is set up to use this copy of Golden. Restart Claude Desktop if you just added it.</p>
    {:else}
      <ol>
        <li>Install Claude Desktop and open it once.</li>
        <li>Press <b>Add Golden to Claude Desktop</b>. Golden adds itself to Claude Desktop's settings and keeps everything else there, with a copy of the old file beside it.</li>
        <li>Quit and reopen Claude Desktop. Golden appears in its list of connectors.</li>
      </ol>
      <div class="actions">
        <button class="primary" disabled={busy || !p.setup.claudeConfigPath} onclick={() => run(() => addToClaudeDesktop(invoke), "Added. Quit and reopen Claude Desktop to use Golden.")} data-testid="assist-add">Add Golden to Claude Desktop</button>
      </div>
    {/if}
    {#if !p.access.enabled}<p class="muted">Claude Desktop can see Golden while access is off, but Golden tells it to ask you to turn access on first.</p>{/if}
  </section>

  <section class="card">
    <h2>Other assistant apps</h2>
    <p class="muted">Any app that supports local MCP servers can start Golden with this command:</p>
    <p class="path" data-testid="assist-command">{p.setup.command} {p.setup.args.join(" ")}</p>
    <p class="muted">Or paste this into its settings file{p.setup.claudeConfigPath ? ` (Claude Desktop's is ${p.setup.claudeConfigPath})` : ""}:</p>
    <pre class="path" data-testid="assist-json">{p.setup.configJson}</pre>
    <div class="actions"><button onclick={copy} data-testid="assist-copy">Copy</button></div>
  </section>

  <section class="card">
    <h2>What assistants read</h2>
    {#if p.access.log.length}
      <ul class="files" data-testid="assist-log">
        {#each p.access.log as e}
          <li><span>{e.tool.replaceAll("_", " ")}{e.ok ? "" : " (didn't work)"}</span><span class="muted">{atLabel(e.at)}</span></li>
        {/each}
      </ul>
      <div class="actions"><button disabled={busy} onclick={() => run(() => clearAssistantLog(invoke))} data-testid="assist-clear">Clear this list</button></div>
    {:else}
      <p class="muted" data-testid="assist-log-empty">Nothing yet. Each time an assistant reads something, it's listed here (what it asked for and when, never the answer).</p>
    {/if}
  </section>
  {#if note}<p class="muted" role="status" data-testid="assist-note">{note}</p>{/if}
{/if}

<style>
  section { margin-bottom: 16px; }
  h2 { margin: 0 0 8px; font-size: 15px; }
  .line { display: flex; justify-content: space-between; align-items: center; padding: 8px 0; border-bottom: 1px solid var(--line); gap: 12px; }
  .actions { display: flex; align-items: center; gap: 10px; padding: 10px 0 0; flex-wrap: wrap; }
  .muted { color: var(--muted); }
  .path { font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; margin: 0; white-space: pre-wrap; }
  .files { list-style: none; padding: 0; margin: 0; }
  .files li { display: flex; justify-content: space-between; padding: 4px 0; border-bottom: 1px solid var(--line); }
  .warn { border-left: 3px solid var(--accent, currentColor); padding-left: 8px; }
  .ok { margin: 4px 0; }
  ol { margin: 0 0 4px; padding-left: 20px; }
</style>
