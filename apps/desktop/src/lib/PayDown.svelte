<script lang="ts">
  import TbGoLink from "../turtlebox/TbGoLink.svelte";
  import { track } from "./dataChanges.svelte";
  // The Pay down tab: every card and loan, without setting anything up. A debt-free date and
  // totals, a payoff timeline, a strategy panel comparing ways to pay, and the debts as cards in
  // payoff order. Rates and payments that are typical figures (not the person's own) are
  // marked, and example debts stand in when there are none yet.
  import { untrack } from "svelte";
  import { Autosave } from "./autosave.svelte";
  import GoalArt from "./GoalArt.svelte";
  import MortgageForm from "./MortgageForm.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import type { CardGroup, CardItem, Tone } from "../turtlebox/tb-cards";
  import { COLORS, highest, perYear, stackedAreas, thin, ticks } from "./payDownChart";
  import { howLong, longMonthYear, monthYear } from "./goalStatus";
  import { getPayDown, setDebtTerms, setPayDownSettings, type GoalRow, type Invoke, type PayDown, type PayDownDebt, type PayMode } from "./api";
  import { formatCents, parseDollars } from "./money";

  let { invoke, rows = [], onopen }: { invoke?: Invoke; rows?: GoalRow[]; onopen?: (g: GoalRow | null, debtId: number) => void } = $props();

  let p = $state<PayDown | null>(null);
  let failed = $state(false);
  let view = $state<"timeline" | "pi">("timeline");
  let extra = $state(0);
  let opened = $state<string | number | null>(null);
  let rate = $state("");
  let pay = $state("");
  let error = $state("");
  /** The mortgage whose full details are open. */
  let mortgage = $state<PayDownDebt | null>(null);

  async function load(mode?: PayMode, extraCents?: number) {
    try {
      p = await getPayDown(mode, extraCents, invoke);
      if (extraCents === undefined) extra = p.extraCents;
      failed = false;
    } catch {
      failed = true;
    }
  }
  $effect(() => {
    track("accounts", "goals");
    load();
  });
  // Opening a debt fills its rate and payment for editing; leaving one saves what was typed.
  $effect(() => {
    const key = opened;
    untrack(() => (termsSave.pending ? void termsSave.flush() : undefined));
    const d = key == null ? null : untrack(() => p?.debts.find((x) => x.name === String(key)));
    if (d) {
      rate = (d.aprBp / 100).toString();
      pay = (d.paymentCents / 100).toString();
      error = "";
    }
  });

  async function remember(next: { mode?: PayMode; excluded?: number[]; extraCents?: number }) {
    if (!p) return;
    const s = { mode: next.mode ?? p.mode, extraCents: next.extraCents ?? p.extraCents, excluded: next.excluded ?? p.debts.filter((d) => d.excluded).map((d) => d.accountId) };
    if (!p.example) {
      try {
        await setPayDownSettings(s, invoke);
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    }
    await load(s.mode, s.extraCents);
  }

  function toggleOut(d: PayDownDebt) {
    if (!p || p.example) return;
    const out = new Set(p.debts.filter((x) => x.excluded).map((x) => x.accountId));
    if (out.has(d.accountId)) out.delete(d.accountId);
    else out.add(d.accountId);
    opened = null;
    remember({ excluded: [...out] });
  }

  /** Rate and payment save as you type (no Save button), a moment after typing stops. */
  let termsFor = "";
  const termsSave = new Autosave(async () => {
    const name = termsFor;
    const r = Number(rate.replace("%", "").trim());
    const m = parseDollars(pay);
    if (!name || rate.trim() === "" || pay.trim() === "") return false;
    if (!Number.isFinite(r) || r < 0 || r > 100) throw new Error("Enter the rate as a percent, like 19.99.");
    if (m === null || m < 0) throw new Error("Enter the monthly payment as a number, like 150.");
    await setDebtTerms(name, Math.round(r * 100), m, invoke);
    await load(p?.mode, p?.extraCents);
  });
  function termsTyped(d: PayDownDebt) {
    termsFor = d.name;
    termsSave.schedule();
  }

  const whole = (c: number) => formatCents(c, { whole: true });
  const pct = (bp: number) => `${(bp / 100).toFixed(bp % 100 ? 2 : 0)}%`;
  const ORDINAL = ["1st", "2nd", "3rd"];
  const ordinal = (i: number) => ORDINAL[i] ?? `${i + 1}th`;
  const WAY: Record<PayMode, { short: string; long: string; icon: string; group: string }> = {
    planned: { short: "Planned", long: "Planned payments", icon: "calendar-check", group: "Paying off, each at its own pace" },
    avalanche: { short: "Highest rate", long: "Highest rate first", icon: "trend-down", group: "Paying off, highest rate first" },
    snowball: { short: "Smallest first", long: "Smallest balance first", icon: "stack-simple", group: "Paying off, smallest balance first" },
  };

  let byName = $derived(new Map((p?.debts ?? []).map((d) => [d.name, d])));
  let way = $derived(p?.ways.find((w) => w.mode === p!.mode) ?? null);
  let best = $derived(p && p.ways.length ? [...p.ways].sort((a, b) => a.interestCents - b.interestCents)[0] : null);
  let planned = $derived(p?.ways.find((w) => w.mode === "planned") ?? null);
  let color = $derived(new Map((p?.included ?? []).map((n, i) => [n, COLORS[i % COLORS.length]])));
  let inPlan = $derived((p?.debts ?? []).filter((d) => !d.excluded));
  let payments = $derived(inPlan.reduce((n, d) => n + d.paymentCents, 0));
  let hasMortgage = $derived(inPlan.some((d) => d.group === "Mortgage"));
  let slideMax = $derived(Math.max(150_000, Math.ceil((extra * 2) / 50_000) * 50_000));
  const goalFor = (d: PayDownDebt) => rows.find((g) => g.kind === "pay_down" && g.links?.[0]?.accountId === d.accountId) ?? null;

  function card(d: PayDownDebt, order: number | null): CardItem {
    const start = Math.max(d.startCents ?? d.balanceCents, d.balanceCents);
    const paid = start > 0 ? 1 - d.balanceCents / start : 0;
    const share = Math.round(paid * 100);
    const goal = goalFor(d);
    const tone: Tone = order === 0 ? "accent" : "neutral";
    return {
      key: d.name,
      title: d.name,
      badge: p?.example ? "Example" : d.assumed ? "assumed" : undefined,
      chip: order === null ? undefined : { label: ordinal(order), tone },
      details: [`${pct(d.aprBp)} APR`, `${whole(d.paymentCents)} a month`, goal ? `Goal: ${goal.name}` : ""],
      amount: whole(d.balanceCents),
      amountNote: d.excluded ? "Left out" : d.paidOff ? `Gone ${monthYear(d.paidOff)}` : "Not at this pace",
      progress: { value: paid, label: `${share}% paid`, tone: d.group === "Credit card" && order !== null ? "warn" : "accent" },
      muted: d.excluded,
    };
  }

  let groups = $derived.by<CardGroup[]>(() => {
    if (!p) return [];
    const ordered = [...inPlan].sort((a, b) => (a.paidOff ?? "9999").localeCompare(b.paidOff ?? "9999") || b.aprBp - a.aprBp);
    const debts = ordered.filter((d) => d.group !== "Mortgage");
    const homes = ordered.filter((d) => d.group === "Mortgage");
    const out = p.debts.filter((d) => d.excluded);
    const sum = (ds: PayDownDebt[]) => whole(ds.reduce((n, d) => n + d.balanceCents, 0));
    const gs: CardGroup[] = [];
    if (debts.length) gs.push({ key: "pay", title: WAY[p.mode].group, color: COLORS[0], total: sum(debts), items: debts.map((d, i) => card(d, i)) });
    if (homes.length) gs.push({ key: "home", title: "Mortgage, on its own schedule", color: COLORS[3], total: sum(homes), items: homes.map((d) => card(d, null)) });
    if (out.length) gs.push({ key: "out", title: "Left out of the plan", color: "var(--muted)", total: sum(out), items: out.map((d) => card(d, null)) });
    return gs;
  });

  const W = 1000;
  const H = 400;
  let pts = $derived(p ? thin(p.timeline) : []);
  let axis = $derived(ticks(highest(pts)));
  let chart = $derived(stackedAreas(pts, W, H, axis[4]));
  let years = $derived(p ? perYear(p.timeline) : []);
  let yearTop = $derived(Math.max(1, ...years.map((y) => y.principal + y.interest)));
  let yearAxis = $derived(ticks(yearTop));
  let labels = $derived.by(() => {
    if (pts.length < 2) return [];
    const k = Math.max(1, Math.ceil(pts.length / 7));
    return pts.map((pt, i) => ({ i, m: pt.month })).filter(({ i }) => i % k === 0);
  });
  let freeAt = $derived.by(() => {
    if (!way?.debtFree || pts.length < 2) return null;
    const i = pts.findIndex((pt) => pt.month >= way!.debtFree!);
    return i < 0 ? null : (i / (pts.length - 1)) * W;
  });
  const short = (c: number) => (c >= 100_000_00 ? `$${Math.round(c / 100_000_00) / 10}M`.replace("$0.", "$.") : c >= 100_000 ? `$${Math.round(c / 100_000)}K` : `$${Math.round(c / 100)}`);
</script>

{#snippet lead(item: CardItem)}
  {@const d = byName.get(String(item.key))}
  <span class="gl-lead"><GoalArt image={d?.image ?? ""} name={item.title} payDown group={d?.group ?? ""} size={44} /></span>
{/snippet}
{#snippet detail(item: CardItem)}
  {@const d = byName.get(String(item.key))!}
  {@const goal = goalFor(d)}
  {#if p?.example}
    <p class="dt-note">An example with a typical rate. <TbGoLink to="Add debt">Add a card or loan</TbGoLink>, or <TbGoLink to="Documents">import a statement</TbGoLink>, and your own debts show here instead.</p>
  {:else}
    <div class="dt">
      <label>Rate % <input bind:value={rate} oninput={() => termsTyped(d)} aria-label={`Rate for ${d.name}`} inputmode="decimal" /></label>
      <label>Payment $ <input bind:value={pay} oninput={() => termsTyped(d)} aria-label={`Payment for ${d.name}`} inputmode="decimal" /></label>
      <span class="save-state" data-testid="terms-save-state">{termsSave.state === "saving" ? "Saving…" : termsSave.state === "saved" ? "Saved" : ""}</span>
      <span class="sp"></span>
      {#if d.group === "Mortgage"}<button class="mini" onclick={() => (mortgage = d)} data-testid="mortgage-details">Mortgage details</button>{/if}
      <button class="mini" onclick={() => onopen?.(goal, d.accountId)}>{goal ? "Goal settings" : "Set a goal"}</button>
      <button class="mini" onclick={() => toggleOut(d)}>{d.excluded ? "Include" : "Leave out"}</button>
    </div>
    {#if d.assumed}<p class="dt-note">The rate and payment are typical for a {d.group.toLowerCase()}. Set your own for a truer date.</p>{/if}
    {#if error || termsSave.state === "error"}<p class="err" role="alert">{error || termsSave.error}</p>{/if}
  {/if}
{/snippet}

{#if p}
  <div class="pd" data-testid="pay-down">
    <div class="gl-hero">
      <article class="gl-tile gl-inverse">
        <span class="tb-icon-tile" data-tone="accent"><TbIcon name="flag-checkered" weight="duotone" /></span>
        <span class="gl-lbl">Debt-free</span>
        <b class="gl-val" data-testid="pd-free">{way?.debtFree ? longMonthYear(way.debtFree) : way && !way.feasible ? "Not at this pace" : "—"}</b>
        <span class="gl-note">{way?.debtFree ? howLong(p.timeline[0]?.month ?? "", way.debtFree) || "This month" : "Raise a payment to see a date"}{hasMortgage ? ", mortgage included" : ""}</span>
      </article>
      <article class="gl-tile">
        <span class="tb-icon-tile" data-tone="danger"><TbIcon name="hand-coins" weight="duotone" /></span>
        <b class="gl-val" data-testid="pd-principal">{whole(p.principalCents)}</b>
        <span class="gl-lbl">Left to pay</span>
        <span class="gl-note">across {inPlan.length} {inPlan.length === 1 ? "debt" : "debts"}</span>
      </article>
      <article class="gl-tile">
        <span class="tb-icon-tile" data-tone="warn"><TbIcon name="percent" weight="duotone" /></span>
        <b class="gl-val">{way ? whole(way.interestCents) : "—"}</b>
        <span class="gl-lbl">Interest still to come</span>
        {#if way && planned && planned.interestCents > way.interestCents}
          <span class="gl-note gl-ok">{whole(planned.interestCents - way.interestCents)} less than planned payments</span>
        {:else if best && way && best.mode !== way.mode && way.interestCents > best.interestCents}
          <span class="gl-note">{WAY[best.mode].long} would save {whole(way.interestCents - best.interestCents)}</span>
        {:else}
          <span class="gl-note">At the payments below</span>
        {/if}
      </article>
      <article class="gl-tile">
        <span class="tb-icon-tile" data-tone="info"><TbIcon name="calendar-check" weight="duotone" /></span>
        <b class="gl-val">{whole(payments + p.extraCents)}</b>
        <span class="gl-lbl">Paid each month</span>
        <span class="gl-note">{p.extraCents ? `${whole(payments)} payments + ${whole(p.extraCents)} extra` : "Your payments, no extra yet"}</span>
      </article>
    </div>

    {#if p.example}
      <div class="gl-note-box" role="note" data-testid="paydown-examples-note">
        <TbIcon name="sparkle" size={16} />
        <span><b>These are example debts</b> with typical rates. <TbGoLink to="Add debt">Add a card or loan</TbGoLink>, or <TbGoLink to="Documents">import a statement</TbGoLink>, and every debt you owe shows here on its own.</span>
      </div>
    {/if}

    <div class="split">
      {#if p.included.length}
        <article class="gl-panel chart">
          <header>
            <h2>Payoff timeline</h2>
            <span class="gl-seg gl-small" role="radiogroup" aria-label="Chart">
              <button role="radio" aria-checked={view === "timeline"} onclick={() => (view = "timeline")}>Balances</button>
              <button role="radio" aria-checked={view === "pi"} onclick={() => (view = "pi")}>Principal and interest</button>
            </span>
          </header>
          {#if view === "timeline"}
            <div class="plot-wrap">
              <svg viewBox={`-46 -8 ${W + 54} ${H + 30}`} class="plot" role="img" aria-label="Balances over time, stacked by debt" data-testid="pd-chart">
                <defs>
                  {#each p.included as n, i}
                    <linearGradient id={`pdg${i}`} x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0" style={`stop-color:${color.get(n)};stop-opacity:.92`} />
                      <stop offset="1" style={`stop-color:${color.get(n)};stop-opacity:.55`} />
                    </linearGradient>
                  {/each}
                </defs>
                {#each axis as t}
                  {@const yy = H - (t / axis[4]) * H}
                  <line x1="0" x2={W} y1={yy} y2={yy} class="grid" />
                  <text x="-8" y={yy + 4} class="ax" text-anchor="end">{short(t)}</text>
                {/each}
                {#each chart.paths as d, i}<path {d} fill={`url(#pdg${i})`} />{/each}
                {#each chart.lines as d}<path {d} fill="none" class="seam" vector-effect="non-scaling-stroke" />{/each}
                {#if freeAt !== null}
                  <line x1={freeAt} x2={freeAt} y1="0" y2={H} class="cursor" />
                  <circle cx={freeAt} cy={H} r="6" class="free-dot" />
                {/if}
                {#each labels as l}
                  <text x={(l.i / Math.max(1, pts.length - 1)) * W} y={H + 18} class="ax" text-anchor="middle">{monthYear(l.m)}</text>
                {/each}
              </svg>
              {#if freeAt !== null && way?.debtFree}
                {@const at = ((freeAt + 46) / (W + 54)) * 100}
                <span class="flag" class:end={at > 78} style={`left:${at}%`}><TbIcon name="flag-checkered" size={13} />Debt-free {monthYear(way.debtFree)}</span>
              {/if}
            </div>
            <div class="legend">
              {#each p.included as n}<span><i style={`background:${color.get(n)}`}></i>{n}</span>{/each}
            </div>
          {:else}
            <svg viewBox={`-46 -8 ${W + 54} ${H + 30}`} class="plot" role="img" aria-label="Principal and interest paid each year" data-testid="pd-pi">
              {#each yearAxis as t}
                {@const yy = H - (t / yearAxis[4]) * H}
                <line x1="0" x2={W} y1={yy} y2={yy} class="grid" />
                <text x="-8" y={yy + 4} class="ax" text-anchor="end">{short(t)}</text>
              {/each}
              {#each years as y, i}
                {@const bw = Math.min(46, (W / years.length) * 0.62)}
                {@const cx = ((i + 0.5) / years.length) * W}
                {@const ph = (y.principal / yearAxis[4]) * H}
                {@const ih = (y.interest / yearAxis[4]) * H}
                <rect x={cx - bw / 2} y={H - ph} width={bw} height={ph} rx="3" class="pr" />
                <rect x={cx - bw / 2} y={H - ph - ih} width={bw} height={ih} rx="3" class="in" />
                {#if years.length <= 16 || i % Math.ceil(years.length / 12) === 0}<text x={cx} y={H + 18} class="ax" text-anchor="middle">{y.year}</text>{/if}
              {/each}
            </svg>
            <div class="legend"><span><i class="pr-i"></i>Principal</span><span><i class="in-i"></i>Interest</span></div>
          {/if}
        </article>
      {/if}

      <article class="gl-panel ways" data-testid="pd-ways">
        <header><h2>Strategy</h2></header>
        <span class="gl-seg gl-full" role="radiogroup" aria-label="Way to pay">
          {#each p.ways as w (w.mode)}
            <button role="radio" aria-checked={p.mode === w.mode} onclick={() => remember({ mode: w.mode })} data-testid={`way-${w.mode}`} title={WAY[w.mode].long}>{WAY[w.mode].short}</button>
          {/each}
        </span>
        <label class="extra">
          <span class="row"><span>Extra each month</span><b class="num" data-testid="pd-extra">{whole(extra)}</b></span>
          <input type="range" min="0" max={slideMax} step="2500" bind:value={extra} aria-label="Extra each month" onchange={() => remember({ extraCents: Number(extra) })} style={`--v:${extra / slideMax}`} />
          <span class="row muted"><span>$0</span><span>{whole(slideMax)}</span></span>
        </label>
        <ul class="compare">
          {#each p.ways as w (w.mode)}
            <li class:on={p.mode === w.mode}>
              <span><b>{WAY[w.mode].long}</b><small class="num">{w.debtFree ? monthYear(w.debtFree) : w.feasible ? "" : "Never at this pace"} · {whole(w.interestCents)} interest</small></span>
              {#if best && w.mode === best.mode && planned && planned.interestCents > best.interestCents}<span class="tb-chip" data-tone="ok"><i></i>Saves most</span>{/if}
            </li>
          {/each}
        </ul>
        {#if best && planned && planned.interestCents - best.interestCents > 0}
          <p class="save-note">{WAY[best.mode].long} saves {whole(planned.interestCents - best.interestCents)} in interest over planned payments.</p>
        {/if}
      </article>
    </div>

    <TbCardList {groups} label="Debts" noun="debt" storageKey="golden.paydown.groups" {lead} {detail} bind:open={opened} />
    <p class="gl-foot">Estimates from balances, rates and payments, not advice. Debts marked assumed use a typical rate and payment for their kind until you set your own: open a debt to change it.</p>
  </div>
{:else if failed}
  <p class="muted">Pay down isn't available right now.</p>
{/if}

{#if mortgage}
  {@const md = mortgage}
  <div class="tb-scrim md-scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && ((mortgage = null), load(p?.mode, p?.extraCents))}>
    <div class="tb-modal md" role="dialog" aria-modal="true" aria-labelledby="md-title" data-testid="mortgage-dialog">
      <header>
        <h2 id="md-title">{md.name}</h2>
        <span class="md-note">Changes save as you type.</span>
        <button type="button" class="md-close" aria-label="Close" onclick={() => { mortgage = null; load(p?.mode, p?.extraCents); }}>✕</button>
      </header>
      <MortgageForm {invoke} accountId={md.accountId} owedCents={md.balanceCents} name={md.name} />
    </div>
  </div>
{/if}

<style>
  .pd { display: grid; gap: 0; }
  .split { display: grid; grid-template-columns: minmax(0, 1.7fr) minmax(280px, 1fr); gap: 18px; margin-bottom: 18px; align-items: stretch; }
  .split > .ways:only-child { grid-column: 1 / -1; }
  .plot-wrap { position: relative; }
  .plot { width: 100%; height: auto; display: block; overflow: visible; }
  .grid { stroke: var(--grid); stroke-width: 1; stroke-dasharray: 3 5; }
  .ax { fill: var(--muted); font-size: 14px; font-family: var(--sans); }
  .seam { stroke: var(--raised); stroke-width: 1.2; }
  .cursor { stroke: var(--ink); stroke-dasharray: 3 4; opacity: 0.35; }
  .free-dot { fill: var(--raised-2); stroke: var(--ok); stroke-width: 3; }
  .flag { position: absolute; top: 4px; transform: translateX(-50%); display: inline-flex; gap: 6px; align-items: center; padding: 5px 10px; border-radius: 10px; font-size: 12px; font-weight: 600; color: var(--ink); background: var(--raised-2); box-shadow: var(--sheen), var(--elev-2); white-space: nowrap; }
  .flag.end { transform: translateX(calc(-100% + 14px)); }
  .flag :global(.tb-icon) { color: var(--ok); }
  .pr { fill: #4aa3b5; }
  .in { fill: #e09a4a; opacity: 0.9; }
  .legend { display: flex; flex-wrap: wrap; gap: 14px; justify-content: center; font-size: 12px; color: var(--muted); margin-top: 6px; }
  .legend i { display: inline-block; width: 8px; height: 8px; border-radius: 3px; margin-right: 5px; vertical-align: 0; }
  .pr-i { background: #4aa3b5; }
  .in-i { background: #e09a4a; }
  .ways { display: grid; gap: 14px; align-content: start; }
  .ways > header { margin-bottom: 0; }
  .extra { display: grid; gap: 8px; font-size: 13px; }
  .row { display: flex; justify-content: space-between; color: var(--body); }
  .row b { color: var(--ink); font-size: 15px; }
  .row.muted { color: var(--muted); font-size: 11.5px; }
  input[type="range"] { appearance: none; -webkit-appearance: none; width: 100%; height: 8px; margin: 6px 0; border-radius: 99px; cursor: pointer; box-shadow: var(--well);
    background: linear-gradient(90deg, var(--accent) 0 calc(var(--v) * 100%), var(--sunken) calc(var(--v) * 100%)); }
  input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; width: 20px; height: 20px; border-radius: 50%; background: linear-gradient(180deg, #fff, #eee8dc); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2), 0 4px 10px -2px rgba(0, 0, 0, 0.25); }
  input[type="range"]::-moz-range-thumb { width: 20px; height: 20px; border: 0; border-radius: 50%; background: linear-gradient(180deg, #fff, #eee8dc); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2), 0 4px 10px -2px rgba(0, 0, 0, 0.25); }
  input[type="range"]:focus-visible { outline: 2px solid var(--accent); outline-offset: 4px; }
  .compare { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .compare li { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 10px 12px; border-radius: 12px; font-size: 13px; }
  .compare li > span:first-child { display: grid; }
  .compare b { color: var(--ink); font-weight: 550; }
  .compare small { color: var(--muted); font-size: 11.5px; }
  .compare li.on { background: var(--raised-2); box-shadow: var(--sheen), var(--elev-1); }
  .save-note { margin: 0; font-size: 12px; color: var(--ok); }
  .num { font-variant-numeric: tabular-nums; }
  .muted { color: var(--muted); }
  .dt { display: flex; gap: 8px; align-items: end; flex-wrap: wrap; }
  .dt label { display: grid; gap: 3px; font-size: 11.5px; color: var(--muted); }
  .dt input { width: 90px; font: 400 13px var(--sans); padding: 5px 8px; border: 0; border-radius: 8px; background: var(--raised-2); color: var(--ink); box-shadow: var(--sheen), var(--elev-1); }
  .dt .sp { flex: 1; }
  .dt-note { margin: 8px 0 0; font-size: 12px; color: var(--muted); }
  .dt-note:first-child { margin: 0; }
  .mini { height: auto; font: 500 12px var(--sans); padding: 6px 12px; border-radius: 9px; border: 0; background: var(--raised-2); color: var(--ink); cursor: pointer; box-shadow: var(--sheen), var(--elev-1); }
  .mini:hover { background: var(--hover); }
  .save-state { align-self: center; font-size: 12px; color: var(--muted); min-width: 4em; }
  .err { color: var(--danger); margin: 8px 0 0; font-size: 12px; }
  @media (max-width: 1000px) {
    .split { grid-template-columns: 1fr; }
  }
  .md-scrim { z-index: 55; }
  .md { grid-template-columns: 1fr; grid-template-rows: auto 1fr; width: min(860px, 100%); height: auto; max-height: 100%; overflow: auto; padding: 0 22px 18px; }
  .md header { display: flex; align-items: center; gap: 10px; padding: 18px 0 12px; position: sticky; top: 0; background: var(--raised); z-index: 1; }
  .md h2 { margin: 0; font-size: 20px; color: var(--ink); text-transform: none; letter-spacing: 0; font-weight: 650; }
  .md-note { flex: 1; font-size: 12px; color: var(--muted); }
  .md-close { background: none; border: none; color: var(--muted); cursor: pointer; padding: 4px 6px; border-radius: var(--r-sm); }
</style>
