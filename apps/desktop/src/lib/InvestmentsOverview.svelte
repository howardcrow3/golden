<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { getHoldings, investmentCheckup, yearlyReturns, type Checkup, type Holding, type Invoke, type ReturnsReport, type RiskProfile } from "./api";
  import { formatCents } from "./money";
  import TbStatTiles from "../turtlebox/TbStatTiles.svelte";
  import { CLASS_COLOR, CLASS_NAME, holdingGroups, investTiles, mixRows, type HoldingCard } from "./investView";
  import { loadRisk } from "./investRisk";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import { hue } from "../turtlebox/tb-cards";

  /** What you hold at a glance: tiles, your mix against the target, things worth a look, and the holdings as cards. */
  let { invoke, version = 0, onedit, count = $bindable(0) }: { invoke?: Invoke; version?: number; onedit?: () => void; count?: number } = $props();
  let holdings = $state<Holding[]>([]);
  let returns = $state<ReturnsReport | null>(null);
  let checkup = $state<Checkup | null>(null);
  let risk = $state<RiskProfile>("moderate");

  function load() {
    risk = loadRisk();
    getHoldings(invoke)
      .then(async (h) => {
        holdings = Array.isArray(h) ? h : [];
        count = holdings.length;
        if (!holdings.length) return;
        checkup = await investmentCheckup(risk, invoke).catch(() => null);
      })
      .catch(() => (holdings = []));
    yearlyReturns(invoke)
      .then((r) => (returns = r && Array.isArray(r.years) ? r : null))
      .catch(() => (returns = null));
  }
  $effect(() => {
    track("accounts", "household");
    void version;
    load();
  });

  let tiles = $derived(investTiles(holdings, returns, checkup, risk));
  let mix = $derived(mixRows(holdings, checkup));
  let groups = $derived(holdingGroups(holdings));
  let stockShare = $derived(mix.find((m) => m.class === "stock")?.share ?? 0);
  /** Donut arcs: each class as a stroke-dasharray slice of a 100-long circle. */
  let arcs = $derived.by(() => {
    let at = 0;
    return mix.map((m) => {
      const a = { color: CLASS_COLOR[m.class], len: m.share * 100, off: at };
      at += m.share * 100;
      return a;
    });
  });
  let looks = $derived.by(() => {
    const out: { icon: string; tone: string; title: string; body: string }[] = [];
    if (!checkup) return out;
    for (const m of checkup.mix) {
      const gap = Math.round((m.share - m.target) * 100);
      if (Math.abs(gap) >= 5) out.push({ icon: "scales", tone: "warn", title: `${CLASS_NAME[m.class]} are ${Math.abs(gap)} points ${gap > 0 ? "over" : "under"} target`, body: `You hold ${Math.round(m.share * 100)}%; a ${risk} mix is about ${Math.round(m.target * 100)}%.` });
    }
    for (const f of checkup.flags) out.push({ icon: "warning-circle", tone: "danger", title: `${f.name} is ${Math.round(f.share * 100)}% of everything`, body: f.reason });
    if (checkup.weightedFee >= 0.005) out.push({ icon: "percent", tone: "warn", title: `Fees cost ${formatCents(checkup.yearlyFeeCents, { whole: true })} a year`, body: `About ${formatCents(checkup.feeCost20yCents, { whole: true })} over 20 years at a 5% return.` });
    return out;
  });
</script>

{#snippet lead(item: HoldingCard)}
  <span class="code" style={`--h:${hue(item.title)}`} class:long={item.code.length > 4}>{item.code}</span>
{/snippet}

{#if holdings.length}
  <TbStatTiles {tiles} label="Investments at a glance" testid="invest-tiles" />
  <div class="pair">
    <section class="tb-section mix" data-testid="invest-mix">
      <header class="ph"><h2>Your mix</h2>{#if checkup}<span class="muted">{risk[0].toUpperCase()}{risk.slice(1)} target</span>{/if}</header>
      <div class="mixbody">
        <div class="donut" aria-hidden="true">
          <svg viewBox="0 0 42 42">
            <circle cx="21" cy="21" r="15.915" fill="none" stroke="var(--sunken, var(--line))" stroke-width="6" />
            {#each arcs as a, i (i)}
              <circle cx="21" cy="21" r="15.915" fill="none" stroke={a.color} stroke-width="6" stroke-dasharray={`${a.len} ${100 - a.len}`} stroke-dashoffset={25 - a.off} />
            {/each}
          </svg>
          <span class="mid"><b>{Math.round(stockShare * 100)}%</b><span>stocks</span></span>
        </div>
        <ul class="bars">
          {#each mix as m (m.class)}
            <li data-testid="mix-row">
              <span class="name"><i style={`background:${CLASS_COLOR[m.class]}`}></i>{CLASS_NAME[m.class]}</span>
              <b class="num">{Math.round(m.share * 100)}%</b>
              <span class="track"><i style={`width:${Math.min(100, m.share * 100)}%;background:${CLASS_COLOR[m.class]}`}></i>{#if m.target !== null}<em style={`left:${m.target * 100}%`} title={`Target ${Math.round(m.target * 100)}%`}></em>{/if}</span>
              <span class="gap num">{m.target === null ? "" : `${m.share - m.target >= 0 ? "+" : "−"}${Math.abs(Math.round((m.share - m.target) * 100))} pts`}</span>
            </li>
          {/each}
        </ul>
      </div>
    </section>
    <section class="tb-section looks" data-testid="invest-looks">
      <header class="ph"><h2>Worth a look</h2><span class="muted">{looks.length} {looks.length === 1 ? "thing" : "things"}</span></header>
      {#if looks.length}
        <ul>
          {#each looks as l (l.title)}
            <li><span class="tb-icon-tile" data-tone={l.tone}><TbIcon name={l.icon} weight="duotone" size={18} /></span><span><b>{l.title}</b><span class="muted">{l.body}</span></span></li>
          {/each}
        </ul>
      {:else}
        <p class="muted">Nothing stands out. Your mix is near its target and fees are low.</p>
      {/if}
      <p class="fine">A rule of thumb, not advice.</p>
    </section>
  </div>
  <div class="cards">
    <TbCardList {groups} label="Holdings" noun={{ one: "holding", many: "holdings" }} {lead} onopen={() => onedit?.()} storageKey="golden.investments.groups" />
  </div>
{/if}

<style>
  .pair { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr); gap: 16px; margin-bottom: 18px; }
  @media (max-width: 980px) { .pair { grid-template-columns: 1fr; } }
  .pair > section { margin: 0; }
  .ph { display: flex; justify-content: space-between; align-items: baseline; gap: 12px; margin-bottom: 10px; }
  .ph h2 { margin: 0; }
  .muted { color: var(--muted); font-size: 13px; }
  .mixbody { display: grid; grid-template-columns: 140px 1fr; gap: 20px; align-items: center; }
  .donut { position: relative; width: 140px; height: 140px; }
  .donut svg { width: 100%; height: 100%; transform: rotate(0deg); }
  .mid { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; }
  .mid b { font-size: 24px; font-weight: 600; color: var(--ink); }
  .mid span { font-size: 12px; color: var(--muted); }
  .bars { list-style: none; margin: 0; padding: 0; display: grid; gap: 12px; }
  .bars li { display: grid; grid-template-columns: 1fr auto; grid-template-areas: "name pct" "track gap"; gap: 4px 12px; font-size: 13px; }
  .name { grid-area: name; display: inline-flex; gap: 8px; align-items: center; color: var(--body); }
  .name i { width: 9px; height: 9px; border-radius: 3px; }
  .bars b { grid-area: pct; text-align: right; color: var(--ink); }
  .track { grid-area: track; position: relative; height: 8px; border-radius: 99px; background: color-mix(in srgb, var(--ink) 8%, transparent); align-self: center; }
  .track > i { position: absolute; inset: 0 auto 0 0; border-radius: 99px; }
  .track em { position: absolute; top: -4px; bottom: -4px; width: 2px; margin-left: -1px; background: var(--ink); opacity: 0.55; border-radius: 1px; }
  .gap { grid-area: gap; font-size: 12px; color: var(--muted); text-align: right; min-width: 48px; }
  .looks ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 14px; }
  .looks li { display: flex; gap: 12px; align-items: flex-start; }
  .looks li > span:last-child { display: grid; gap: 2px; font-size: 13px; }
  .looks b { color: var(--ink); font-weight: 600; }
  .fine { margin: 14px 0 0; font-size: 11px; color: var(--muted); }
  .cards { margin-bottom: 18px; }
  .code { width: 100%; height: 100%; display: grid; place-items: center; color: #fff; font-size: 12px; font-weight: 700; letter-spacing: 0.02em; background: linear-gradient(155deg, hsl(var(--h) 55% 60%), hsl(var(--h) 50% 42%)); }
  .code.long { font-size: 10px; }
  .num { font-variant-numeric: tabular-nums; }
</style>
