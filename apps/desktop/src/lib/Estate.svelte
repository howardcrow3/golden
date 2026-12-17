<script lang="ts">
  import { Autosave } from "./autosave.svelte";
  import PanelHead from "./PanelHead.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  // Reports > Estate: what the estate would hold in a year of the plan being viewed, and where it goes.
  import { estateReport, saveEstate, type EstateHeir, type EstateSettings, type EstateView, type Invoke } from "./api";
  import { formatCents, formatPercent } from "./money";
  import EstateFlow from "./EstateFlow.svelte";
  import PlanSetupGate from "./PlanSetupGate.svelte";
  import { ASSET_KEYS, ASSET_LABELS, COLORS, insights, shortMoney } from "./estateFlow";

  let { invoke }: { invoke?: Invoke } = $props();
  let view = $state<EstateView | null>(null);
  let error = $state("");
  let year = $state<number | null>(null);
  let editing = $state(false);
  let draft = $state<EstateSettings | null>(null);
  let saving = $state(false);
  let saveError = $state("");

  async function load() {
    try {
      view = await estateReport(year, invoke);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    void year;
    load();
  });
  // Other screens can change the plan: refresh when the household is saved.
  $effect(() => {
    const again = () => load();
    window.addEventListener("golden:household-saved", again);
    return () => window.removeEventListener("golden:household-saved", again);
  });

  let r = $derived(view?.report ?? null);
  let cards = $derived(r ? insights(r, shortMoney, (x) => formatPercent(x, 0)) : []);
  let dragShare = $derived(r && r.grossCents > 0 ? r.dragCents / r.grossCents : 0);
  let legacyShare = $derived(r && r.grossCents > 0 ? r.netLegacyCents / r.grossCents : 0);
  let mix = $derived(r ? ASSET_KEYS.map((k, i) => ({ k, cents: r.assets[i] ?? 0 })).filter((a) => a.cents > 0) : []);

  function edit() {
    if (!view) return;
    draft = JSON.parse(JSON.stringify(view.settings));
    saveError = "";
    editing = true;
    auto.loaded();
  }
  function addHeir() {
    draft?.heirs.push({ name: "", shareBp: 0, relation: "other" });
  }
  function addChild(id: string) {
    const c = view?.children.find((x) => x.id === id);
    if (c && draft) draft.heirs.push({ childId: c.id, name: c.name, shareBp: 0, relation: c.relation === "grandchild" ? "grandchild" : "child" });
  }
  let missing = $derived(view && draft ? view.children.filter((c) => !draft!.heirs.some((h) => h.childId === c.id)) : []);
  let shareTotal = $derived(draft ? draft.heirs.reduce((s, h) => s + (h.shareBp || 0), 0) : 0);
  const pctIn = (bp: number | undefined) => (bp == null ? "" : String(bp / 100));
  const bpOut = (t: string) => Math.round(Number(t || 0) * 100);
  // Heirs and estate settings save as they are typed; "Done" closes the panel.
  const auto = new Autosave(
    () => (editing && draft ? JSON.stringify(draft) : null),
    async () => {
      if (!draft) return;
      const heirs: EstateHeir[] = draft.heirs.map((h) => ({ ...h, name: h.name.trim() }));
      await saveEstate({ ...draft, heirs }, invoke);
      await load();
    },
  );

  async function save() {
    if (!draft) return;
    saving = true;
    saveError = "";
    await auto.flush();
    saving = false;
    if (auto.status === "waiting") return void (saveError = auto.message);
    editing = false;
  }
  const ICONS: Record<string, string> = { people: "users-three", heart: "hand-heart", bank: "bank", clock: "clock", leaf: "leaf" };
  const TONES: Record<string, string> = { people: "accent", heart: "danger", bank: "info", clock: "info", leaf: "ok" };
  const ring = (share: number) => {
    const c = 2 * Math.PI * 15;
    return `${Math.max(0, Math.min(1, share)) * c} ${c}`;
  };
</script>

{#if error}
  <div class="tb-empty" data-testid="estate-error"><p>{error}</p></div>
{:else if !view || !r}
  <p class="note">Working out the estate…</p>
{:else if view.needsSetup}
  <PlanSetupGate needsSetup what="The estate report" why="It projects what you own to the end of your plan, and Golden doesn't know your savings, income or ages yet." />
{:else}
  <div class="when">
    <label for="estate-year">Estate at age <strong data-testid="estate-age">{view.age}</strong> <span class="muted">({view.year})</span></label>
    <input id="estate-year" type="range" min={view.firstYear} max={view.lastYear} value={view.year} onchange={(e) => (year = Number((e.target as HTMLInputElement).value))} aria-label="Year of the estate" />
    {#if view.year !== view.lastYear}<button type="button" class="link" onclick={() => (year = null)}>End of plan</button>{/if}
  </div>

  <div class="tiles" data-testid="estate-tiles">
    <div class="tile">
      <div class="t"><span class="tb-icon-tile" data-tone="accent"><TbIcon name="vault" weight="duotone" size={18} /></span><span class="k">Gross estate</span><span class="v num" data-testid="estate-gross">{shortMoney(r.grossCents)}</span></div>
      <div class="mix" aria-hidden="true">
        {#each mix as a}<span style={`flex:${a.cents};background:${COLORS[a.k]}`} title={ASSET_LABELS[a.k]}></span>{/each}
      </div>
    </div>
    <div class="tile">
      <div class="t"><span class="tb-icon-tile" data-tone="warn"><TbIcon name="receipt" weight="duotone" size={18} /></span><span class="k">Estate drag</span><span class="v num" data-testid="estate-drag">{shortMoney(r.dragCents)}</span></div>
      <svg class="ring" viewBox="0 0 40 40" aria-label={`${formatPercent(dragShare, 0)} lost to taxes and costs`}>
        <circle cx="20" cy="20" r="15" class="track" /><circle cx="20" cy="20" r="15" class="arc drag" stroke-dasharray={ring(dragShare)} />
        <text x="20" y="21" text-anchor="middle" dominant-baseline="middle">{formatPercent(dragShare, 0)}</text>
      </svg>
    </div>
    <div class="tile inverse">
      <div class="t"><span class="tb-icon-tile"><TbIcon name="hand-heart" weight="duotone" size={18} /></span><span class="k">Net legacy</span><span class="v num" data-testid="estate-net">{shortMoney(r.netLegacyCents)}</span></div>
      <svg class="ring" viewBox="0 0 40 40" aria-label={`${formatPercent(legacyShare, 0)} reaches heirs and charity`}>
        <circle cx="20" cy="20" r="15" class="track" /><circle cx="20" cy="20" r="15" class="arc net" stroke-dasharray={ring(legacyShare)} />
        <text x="20" y="21" text-anchor="middle" dominant-baseline="middle">{formatPercent(legacyShare, 0)}</text>
      </svg>
    </div>
  </div>

  {#if r.grossCents <= 0}
    <div class="tb-empty" data-testid="estate-empty"><p>The plan has nothing left in {view.year}. Try an earlier age, or add savings on the Retirement screen.</p></div>
  {:else}
    <div class="body">
      <section class="tb-section flow">
        <PanelHead icon="share-network" title="Estate flow" sub="From what you own to what each heir keeps" />
        <EstateFlow report={r} />
      </section>
      <aside class="cards" data-testid="estate-insights">
        {#each cards as c (c.key)}
          <div class="card {c.key}">
            <span class="tb-icon-tile" data-tone={TONES[c.icon] ?? "accent"}><TbIcon name={ICONS[c.icon] ?? "sparkle"} weight="duotone" size={18} /></span>
            <p>{c.text}</p>
          </div>
        {/each}
      </aside>
    </div>

    <section class="tb-section">
      <PanelHead icon="users-three" title="Heirs">
        {#snippet tools()}<button type="button" onclick={edit} data-testid="estate-edit">Heirs and giving…</button>{/snippet}
      </PanelHead>
      <table class="heirs" data-testid="estate-heirs">
        <thead><tr><th>Heir</th><th class="r">Share</th><th class="r">Inherits</th><th class="r">Inheritance tax</th><th class="r">Income tax</th><th class="r">Keeps</th><th class="r">Inherited IRA a year</th></tr></thead>
        <tbody>
          {#each r.heirs as h}
            <tr>
              <td>{h.name}</td>
              <td class="r num">{formatPercent(h.shareBp / 10_000, 0)}</td>
              <td class="r num">{formatCents(h.inheritedCents, { whole: true })}</td>
              <td class="r num">{h.inheritanceTaxCents ? formatCents(h.inheritanceTaxCents, { whole: true }) : "—"}</td>
              <td class="r num">{h.incomeTaxCents ? formatCents(h.incomeTaxCents, { whole: true }) : "—"}</td>
              <td class="r num strong">{formatCents(h.netCents, { whole: true })}</td>
              <td class="r num">{h.iraPerYearCents ? formatCents(h.iraPerYearCents, { whole: true }) : "—"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if view.heirsFromFamily}
        <p class="note">{view.children.length ? "Your children from Settings > Family share equally until you choose otherwise." : "No children in Settings > Family, so the estate goes to unnamed heirs. Use Heirs and giving to name them."}</p>
      {/if}
    </section>

    <section class="tb-section">
      <PanelHead icon="receipt" tone="warn" title="Taxes and costs" />
      <div class="costs" data-testid="estate-costs">
        <div class="line"><span>Federal estate tax <span class="muted">(exemption {shortMoney(r.federalExemptionCents)})</span></span><b class="num">{formatCents(r.federalTaxCents, { whole: true })}</b></div>
        <div class="line"><span>{r.state} estate tax{r.stateCliff ? " (cliff)" : ""}</span><b class="num">{formatCents(r.stateTaxCents, { whole: true })}</b></div>
        {#if r.inheritanceTaxCents}<div class="line"><span>{r.state} inheritance tax</span><b class="num">{formatCents(r.inheritanceTaxCents, { whole: true })}</b></div>{/if}
        <div class="line"><span>Heirs' income tax on inherited tax-deferred money</span><b class="num">{formatCents(r.heirIncomeTaxCents, { whole: true })}</b></div>
        <div class="line"><span>Estate costs (probate, legal, executor)</span><b class="num">{formatCents(r.adminCents, { whole: true })}</b></div>
        {#if r.sellingCents}<div class="line"><span>Selling the home</span><b class="num">{formatCents(r.sellingCents, { whole: true })}</b></div>{/if}
        {#if r.debtsCents}<div class="line"><span>Mortgage payoff</span><b class="num">{formatCents(r.debtsCents, { whole: true })}</b></div>{/if}
        <div class="line"><span>Income tax on the final return</span><b class="num">{formatCents(r.finalReturnCents, { whole: true })}</b></div>
      </div>
    </section>

    <section class="notes" data-testid="estate-notes">
      <p>Today's dollars, from the plan you are viewing{view.firstDeath ? `. This plan counts ${view.firstDeath.who === "You" ? "your" : `${view.firstDeath.who}'s`} death in ${view.firstDeath.year}: ${view.firstDeath.survivor} inherits free of estate tax, and this is ${view.firstDeath.survivor === "You" ? "your" : `${view.firstDeath.survivor}'s`} estate` : view.couple ? ", assuming both of you have died by then (a spouse inherits free of estate tax)" : ""}. Tax-deferred money is taxed to heirs at {formatPercent((view.settings.heirRateBp ?? 2400) / 10_000, 0)}; taxable investments and property get a stepped-up basis; Roth money passes tax free.</p>
      {#each r.notes as n}<p>{n}</p>{/each}
      <p>Federal: $15M exemption per person in 2026 (Public Law 119-21), 40% above it. State taxes: Tax Foundation, Estate and Inheritance Taxes by State, 2026. Inherited IRAs: the SECURE Act ten-year rule.</p>
      <p>An educational estimate, not legal or tax advice. Wills, trusts, beneficiary forms and lifetime gifts change the result; an estate attorney can check your own situation.</p>
    </section>
  {/if}
{/if}

{#if editing && draft && view}
  <div class="tb-scrim" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) editing = false; }}>
    <div class="dialog" role="dialog" aria-modal="true" aria-label="Heirs and giving">
      <h2>Heirs and giving</h2>
      <p class="note">Shares are relative: 1 and 1 split equally. These settings belong to the plan you are viewing.</p>
      <table class="edit" data-testid="estate-heir-rows">
        <thead><tr><th>Heir</th><th>Relation</th><th class="r">Share %</th><th></th></tr></thead>
        <tbody>
          {#each draft.heirs as h, i}
            <tr>
              <td>{#if h.childId}{h.name}{:else}<input aria-label="Heir name" bind:value={h.name} placeholder="Name" />{/if}</td>
              <td>
                <select aria-label="Relation" bind:value={h.relation} disabled={!!h.childId}>
                  <option value="child">Child</option><option value="grandchild">Grandchild</option><option value="other">Someone else</option>
                </select>
              </td>
              <td class="r"><input class="pct" aria-label={`${h.name || "Heir"} share`} inputmode="decimal" value={pctIn(h.shareBp)} oninput={(e) => (h.shareBp = bpOut((e.target as HTMLInputElement).value))} /></td>
              <td><button type="button" class="link" onclick={() => draft?.heirs.splice(i, 1)} aria-label={`Remove ${h.name || "heir"}`}>Remove</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
      <div class="add">
        {#each missing as c}<button type="button" class="link" onclick={() => addChild(c.id)}>+ {c.name}</button>{/each}
        <button type="button" class="link" onclick={addHeir}>+ Someone else</button>
        {#if draft.heirs.length && shareTotal !== 10_000}<span class="muted">Shares add to {shareTotal / 100}%; they are scaled to 100%.</span>{/if}
      </div>
      <div class="grid">
        <label>Left to charity, % of the estate <input inputmode="decimal" value={pctIn(draft.charityBp)} oninput={(e) => draft && (draft.charityBp = bpOut((e.target as HTMLInputElement).value))} data-testid="estate-charity" /></label>
        <label>Heirs' income tax rate, % <input inputmode="decimal" value={pctIn(draft.heirRateBp ?? 2400)} oninput={(e) => draft && (draft.heirRateBp = bpOut((e.target as HTMLInputElement).value))} /></label>
        <label>Estate costs, % <input inputmode="decimal" value={pctIn(draft.adminBp ?? 200)} oninput={(e) => draft && (draft.adminBp = bpOut((e.target as HTMLInputElement).value))} /></label>
        {#if view.hasHome}<label class="check"><input type="checkbox" bind:checked={draft.keepHome} /> Heirs keep the home (no selling costs)</label>{/if}
      </div>
      <p class="note">Charity is paid from tax-deferred money first, since a charity owes no income tax on it. Your yearly giving and IRA gifts (QCDs) stay on the Retirement screen.</p>
      {#if saveError}<p class="err" role="alert">{saveError}</p>{/if}
      <div class="actions">
        <span class="muted">{auto.status === "saving" ? "Saving…" : auto.status === "saved" ? "Saved" : "Changes save as you type."}</span>
        <button type="button" class="primary" onclick={save} disabled={saving} data-testid="estate-save">Done</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .when { display: flex; align-items: center; gap: 12px; margin: 0 0 14px; font-size: 13px; }
  .when input { flex: 1; max-width: 420px; }
  .muted { color: var(--muted); }
  .tiles { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; margin-bottom: 16px; }
  .tiles { gap: 16px; margin-bottom: 18px; }
  .tile { border-radius: 18px; padding: 18px; display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); min-width: 0; }
  .t { display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .t .tb-icon-tile { margin-bottom: 8px; }
  .k { font-size: 13px; color: var(--body); font-weight: 500; order: 2; }
  .v { font-size: 24px; font-weight: 600; color: var(--ink); letter-spacing: -0.02em; order: 1; }
  .tile.inverse { background: radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--inverse) 82%, #fff), var(--inverse)); box-shadow: var(--elev-2);
    --ink: var(--on-inverse); --body: color-mix(in srgb, var(--on-inverse) 80%, var(--inverse)); --line: color-mix(in srgb, var(--on-inverse) 18%, var(--inverse)); }
  .tile.inverse .tb-icon-tile { background: color-mix(in srgb, var(--accent) 22%, var(--inverse)); box-shadow: none; }
  .mix { align-self: center; }
  .mix { display: flex; gap: 3px; width: 45%; height: 14px; }
  .mix span { border-radius: 4px; min-width: 4px; }
  .ring { width: 52px; height: 52px; flex: none; }
  .ring .track { fill: none; stroke: var(--line); stroke-width: 4; }
  .ring .arc { fill: none; stroke-width: 4; stroke-linecap: round; transform: rotate(-90deg); transform-origin: 20px 20px; }
  .ring .drag { stroke: #c46f3a; }
  .ring .net { stroke: var(--s1); }
  .ring text { font-size: 9px; font-weight: 600; fill: var(--ink); }
  .body { display: grid; grid-template-columns: 1fr 300px; gap: 16px; align-items: start; }
  .cards { display: flex; flex-direction: column; gap: 10px; }
  .cards .card { display: flex; gap: 12px; align-items: flex-start; padding: 14px 16px; border-radius: 16px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); }
  .card p { margin: 0; font-size: 13px; line-height: 1.45; color: var(--body); }
  .heirs { width: 100%; font-size: 13px; border-collapse: collapse; }
  .heirs th { font-weight: 500; color: var(--muted); font-size: 12px; text-align: left; padding: 6px; border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent); }
  .heirs td { padding: 8px 6px; border-bottom: 1px solid color-mix(in srgb, var(--line) 40%, transparent); }
  .r { text-align: right !important; }
  .strong { font-weight: 600; color: var(--ink); }
  .costs { max-width: 640px; }
  .line { display: flex; justify-content: space-between; gap: 12px; padding: 8px 0; border-bottom: 1px solid color-mix(in srgb, var(--line) 45%, transparent); font-size: 13px; }
  .notes p, .note { color: var(--muted); font-size: 12px; line-height: 1.5; margin: 4px 0; }
  section { margin-bottom: 16px; }
  .dialog { max-width: 620px; width: 100%; max-height: 90vh; overflow: auto; background: var(--raised); border: 0; border-radius: 18px; box-shadow: var(--sheen), var(--elev-3); padding: 20px 22px; color: var(--body); }
  .dialog h2 { margin: 0 0 4px; }
  .edit { width: 100%; font-size: 13px; }
  .edit td, .edit th { padding: 4px 6px; text-align: left; }
  .edit input { width: 100%; }
  .pct { width: 70px !important; text-align: right; }
  .add { display: flex; gap: 12px; flex-wrap: wrap; align-items: center; margin: 8px 0 14px; font-size: 13px; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px 16px; font-size: 13px; }
  .grid label { display: flex; flex-direction: column; gap: 4px; }
  .grid label.check { flex-direction: row; align-items: center; gap: 8px; grid-column: 1 / -1; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  @media (max-width: 1000px) { .body { grid-template-columns: 1fr; } .tiles { grid-template-columns: 1fr; } }
</style>
