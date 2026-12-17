<script lang="ts" module>
  /** "Dec 7, 2:05 PM" from seconds since 1970. */
  export function atLabel(secs: number): string {
    return new Date(secs * 1000).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }
</script>

<script lang="ts">
  import { track } from "./dataChanges.svelte";
  // Settings, Assistants: let an AI assistant app (Claude Desktop and others that speak MCP)
  // read Golden's data on this computer. Off by default; turning it on ends Private mode.
  import { addToClaudeDesktop, assistantsPage, clearAssistantLog, decideSuggestion, setAssistantAccess, setAssistantSuggestions, type AssistantsPage, type Invoke } from "./api";

  let { invoke }: { invoke?: Invoke } = $props();
  let p = $state<AssistantsPage | null>(null);
  let error = $state("");
  let note = $state("");
  let busy = $state(false);

  $effect(() => {
    track("settings");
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

  /** Approve or decline; a failed approval still reloads so the list shows why. */
  async function decide(id: string, approve: boolean) {
    await run(() => decideSuggestion(id, approve, invoke), approve ? "Done." : "Declined.");
    if (error) p = await assistantsPage(invoke).catch(() => p);
  }

  let pending = $derived(p ? p.access.proposals.filter((x) => x.status === "pending") : []);
  let decided = $derived(p ? p.access.proposals.filter((x) => x.status !== "pending").slice(0, 10) : []);
  const STATUS: Record<string, string> = { approved: "Approved", declined: "Declined", failed: "Couldn't be made" };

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
    <p class="muted">An assistant app on this computer, such as Claude Desktop, can then answer questions like "how much did we spend on dining this year?" or "does our plan still work if I retire at 62?" from your Golden data. Golden starts only when the assistant asks, answers on this computer and opens no network port. Assistants can only read. They can't import, change or delete anything, and anything they suggest waits for your OK.</p>
    {#if p.access.enabled}
      <p class="warn" data-testid="assist-private">Golden is not in Private mode while this is on. A cloud assistant sends what it reads to its own AI service, and Golden can't see or limit what happens after that. Turn this off to stop all assistant access at once.</p>
    {/if}
  </section>

  {#if p.access.enabled}
    <section class="card">
      <label class="line">
        <span><b>Let assistants suggest changes</b></span>
        <input type="checkbox" checked={p.access.suggest} disabled={busy} onchange={(e) => run(() => setAssistantSuggestions((e.currentTarget as HTMLInputElement).checked, invoke))} data-testid="assist-suggest" />
      </label>
      <p class="muted">An assistant can then suggest a category or note for a transaction, a budget, a savings goal, a payment to put on your to-cancel list, or a what-if to save as a scenario. Nothing changes until you press Approve here.</p>
      {#if pending.length}
        <h2>Waiting for your OK</h2>
        <ul class="props" data-testid="assist-pending">
          {#each pending as x (x.id)}
            <li>
              <div><b>{x.summary}</b></div>
              {#if x.reason}<div class="muted">The assistant says: {x.reason}</div>{/if}
              <div class="actions">
                <button class="primary" disabled={busy} onclick={() => decide(x.id, true)} data-testid="assist-approve">Approve</button>
                <button disabled={busy} onclick={() => decide(x.id, false)} data-testid="assist-decline">Decline</button>
                <span class="muted">{atLabel(x.at)}</span>
              </div>
            </li>
          {/each}
        </ul>
      {:else if p.access.suggest}
        <p class="muted" data-testid="assist-none-pending">No suggestions waiting.</p>
      {/if}
      {#if decided.length}
        <h2>Earlier suggestions</h2>
        <ul class="files" data-testid="assist-decided">
          {#each decided as x (x.id)}
            <li><span>{x.summary}{x.status === "failed" && x.result ? `: ${x.result}` : ""}</span><span class="muted">{STATUS[x.status]}</span></li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  <section class="card">
    <h2>Set up Claude Desktop</h2>
    {#if p.setup.warning}<p class="warn" data-testid="assist-warning">{p.setup.warning}</p>{/if}
    {#if p.setup.claudeHasGolden}
      <p class="ok" data-testid="assist-claude-ok">Claude Desktop is set up to use this copy of Golden. Restart Claude Desktop if you just added it.</p>
    {:else}
      <ol>
        <li>Install Claude Desktop and open it once.</li>
        <li>Press <b>Add Golden to Claude Desktop</b>. Golden adds itself to Claude Desktop's settings and keeps everything else there, with a copy of the old file beside it.</li>
        <li>Quit Claude Desktop fully (from its menu bar or tray icon, not just closing the window) and open it again. Golden appears in its list of connectors.</li>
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
  .props { list-style: none; padding: 0; margin: 0 0 8px; }
  .props li { padding: 8px 0; border-bottom: 1px solid var(--line); }
</style>
