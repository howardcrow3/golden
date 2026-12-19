<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  import AddButtons from "./AddButtons.svelte";
  import Logo from "./Logo.svelte";
  import { setBankLogos } from "./logoImages.svelte";
  import {
    bankConnect,
    bankRelink,
    bankFinishLink,
    bankItems,
    bankSetPaused,
    bankSyncAll,
    bankUnlink,
    licenseStatus,
    onBankLink,
    type BankItem,
    type BankLinkReturn,
    type BankSyncReport,
    type Invoke,
  } from "./api";

  import { bankHealth } from "./bankHealth";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import type { CardGroup, CardItem, Tone } from "../turtlebox/tb-cards";
  import { localToday } from "./localDate";

  let { invoke, listen, today = localToday() }: { invoke?: Invoke; listen?: Parameters<typeof onBankLink>[1]; today?: Date } = $props();

  let items = $state<BankItem[]>([]);
  let allowed = $state<boolean | null>(null);
  let busy = $state(false);
  let error = $state("");
  let note = $state("");
  let confirming = $state("");

  const STATUS: Record<string, string> = { active: "Syncing", paused: "Paused", login_required: "Sign in again" };
  type BankCard = CardItem & { bank: BankItem };
  const TONE: Record<string, Tone> = { ok: "ok", warn: "warn", bad: "danger" };
  let bankGroups = $derived.by((): CardGroup<BankCard>[] => {
    const day = today.toISOString().slice(0, 10);
    const cards = items.map((i): BankCard => {
      const h = bankHealth(i, day);
      return {
        key: i.itemId, title: i.institution, bank: i, muted: i.status === "paused",
        chip: { label: STATUS[i.status] ?? i.status, tone: i.status === "paused" ? "neutral" : i.status === "login_required" ? "danger" : TONE[h.level] },
        details: [h.text],
      };
    });
    const attention = cards.filter((c) => c.chip?.tone === "danger" || c.chip?.tone === "warn").length;
    return [{ key: "linked", title: "Linked banks", color: "var(--ok)", note: attention ? `${attention} ${attention === 1 ? "needs" : "need"} you` : "all good", noteTone: attention ? "danger" : "ok", items: cards }];
  });

  function say(r: BankSyncReport): string {
    const parts = [`${r.added} new`, `${r.updated} updated`, `${r.removed} removed`];
    if (r.reconciled) parts.push(`${r.reconciled} replaced by statements`);
    if (r.skipped) parts.push(`${r.skipped} skipped`);
    return parts.join(", ");
  }

  async function load() {
    try {
      items = await bankItems(invoke);
      setBankLogos(items);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function run<T>(f: () => Promise<T>): Promise<T | undefined> {
    busy = true;
    error = "";
    note = "";
    try {
      return await f();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function connect() {
    await run(async () => {
      await bankConnect(invoke);
      note = "Your browser opened your bank's sign-in. Come back here when you're done.";
    });
  }

  async function relink(i: BankItem) {
    await run(async () => {
      await bankRelink(i.itemId, invoke);
      note = `Your browser opened ${i.institution}'s sign-in. Come back here when you're done.`;
    });
  }

  async function finish(r: BankLinkReturn) {
    const rep = await run(() => bankFinishLink(r.publicToken, r.institution, invoke));
    if (rep) note = `${r.institution} connected: ${say(rep)}.`;
    await load();
  }

  async function syncNow() {
    const out = await run(() => bankSyncAll(invoke));
    if (!out) return;
    const bad = out.filter((o) => o.error);
    if (bad.length) error = bad.map((o) => `${o.bank}: ${o.error}`).join(" ");
    const good = out.filter((o) => o.report);
    if (good.length) note = good.map((o) => `${o.bank}: ${say(o.report!)}`).join(". ") + ".";
    await load();
  }

  async function toggle(i: BankItem) {
    await run(() => bankSetPaused(i.itemId, i.status !== "paused", invoke));
    await load();
  }

  async function unlink(i: BankItem) {
    if (confirming !== i.itemId) {
      confirming = i.itemId;
      return;
    }
    confirming = "";
    const n = await run(() => bankUnlink(i.itemId, invoke));
    if (n !== undefined) note = `${i.institution} unlinked. ${n} synced lines removed; your statements are untouched.`;
    await load();
  }

  $effect(() => {
    track("accounts", "settings", "license");
    licenseStatus(invoke)
      .then((s) => (allowed = s.plaidActive))
      .catch(() => (allowed = false));
    load();
    let stop = () => {};
    onBankLink((r) => void finish(r), listen).then((s) => (stop = s));
    return () => stop();
  });
</script>

{#snippet lead(item: BankCard)}
  <Logo name={item.bank.institution} src={item.bank.logo || null} size={30} />
{/snippet}
{#snippet actions(item: BankCard)}
  {@const i = item.bank}
  <span class="acts">
    {#if i.status === "login_required"}
      <button type="button" class="primary" onclick={() => relink(i)} disabled={busy}>Sign in to {i.institution} again</button>
    {:else}
      <button type="button" onclick={() => toggle(i)} disabled={busy}>{i.status === "paused" ? "Resume" : "Pause"}</button>
    {/if}
    <button type="button" class="ghost" onclick={() => unlink(i)} disabled={busy}>{confirming === i.itemId ? "Click again to unlink" : "Unlink"}</button>
  </span>
{/snippet}

<header class="scr-head">
  <div>
    <h1>Banks</h1>
    <p class="sub">Optional. Linked banks bring in transactions automatically, so you can skip downloading statements.</p>
  </div>
  <div class="tools">
    {#if allowed}
      <button type="button" onclick={syncNow} disabled={busy || items.length === 0}><TbIcon name="arrows-clockwise" size={14} /> Sync now</button>
      <button type="button" class="primary" onclick={connect} disabled={busy}><TbIcon name="plus" size={14} /> Connect a bank</button>
    {/if}
    <AddButtons />
  </div>
</header>

{#if error}<p class="tb-notice danger err" role="alert">{error}</p>{/if}
{#if note}<p class="tb-notice ok" role="status" data-testid="bank-note">{note}</p>{/if}

{#if allowed === false}
  <section class="tb-section intro" data-testid="bank-locked">
    <span class="tb-icon-tile" data-tone="accent"><TbIcon name="lock-simple" weight="duotone" size={18} /></span>
    <div><b>Bank connections are part of the Turtle AI add-on.</b><p>Add it in <TbGoLink to="Settings > Licence">Settings, Licence</TbGoLink> to use them.</p></div>
  </section>
{:else if allowed}
  {#if items.length === 0}
    <section class="tb-section intro" data-testid="bank-empty">
      <span class="tb-icon-tile" data-tone="info"><TbIcon name="bank" weight="duotone" size={18} /></span>
      <div><b>No banks connected.</b><p>A connected bank brings its transactions in on its own. <TbGoLink to="Documents">Statement files</TbGoLink> keep working either way.</p></div>
    </section>
  {:else}
    <TbCardList groups={bankGroups} label="Linked banks" noun="bank" {lead} {actions} />
  {/if}
  <section class="tb-section intro quiet">
    <span class="tb-icon-tile" data-tone="ok"><TbIcon name="shield-check" weight="duotone" size={18} /></span>
    <div>
      <b>Private mode stays the default.</b>
      <p>No bank data is sent until you connect a bank. Connecting opens your bank's sign-in in your browser: Golden never sees your bank password and keeps only a sign-in token, in your computer's keychain. When a statement file covers a month, it replaces the bank's lines for it.</p>
    </div>
  </section>
{/if}

<style>
  .scr-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; margin-bottom: 18px; }
  .scr-head h1 { margin: 0 0 4px; }
  .sub { color: var(--muted); margin: 0; max-width: 620px; }
  .tools { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .tools button { display: inline-flex; align-items: center; gap: 6px; }
  .intro { display: flex; gap: 14px; align-items: flex-start; margin: 0 0 16px; }
  .intro b { color: var(--ink); }
  .intro p { margin: 4px 0 0; color: var(--muted); font-size: 13px; }
  .quiet { margin-top: 16px; }
  .acts { display: inline-flex; gap: 6px; position: relative; z-index: 1; }
  .acts button { font-size: 12px; }
  .err { margin: 0 0 12px; }
  [role="status"] { margin: 0 0 12px; }
</style>
