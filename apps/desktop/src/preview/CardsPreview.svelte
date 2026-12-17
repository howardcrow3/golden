<script lang="ts">
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";
  let { which = "all" }: { which?: string } = $props();
  const up = (n: number, k = 12, d = 0.02) => Array.from({ length: k }, (_, i) => Math.round(n * (1 + d * i + Math.sin(i * 1.3) * 0.01)));

  const accounts: CardGroup[] = [
    { key: "cash", title: "Cash", color: "#3f9b6b", total: "$48,210.55", note: "↑ $2,140 (4.6%)", noteTone: "ok", items: [
      { key: 1, title: "Chase Total Checking", details: ["Checking", "•••• 4412", "Updated today"], amount: "$12,480.20", amountNote: "↑ $830 this year", spark: up(11000) },
      { key: 2, title: "Ally Online Savings", details: ["Savings", "4.20% APY"], amount: "$35,730.35", amountNote: "↑ $1,310 this year", spark: up(33000, 12, 0.006) },
    ] },
    { key: "inv", title: "Investments", color: "#257de0", total: "$612,904.10", note: "↑ $58,300 (10.5%)", noteTone: "ok", items: [
      { key: 3, title: "Vanguard Brokerage", details: ["Taxable", "14 holdings"], amount: "$241,880.00", amountNote: "↑ $22,140 this year", spark: up(220000, 12, 0.01) },
      { key: 4, title: "Fidelity 401(k)", details: ["Retirement", "Howard", "Target 2035"], amount: "$318,420.10", amountNote: "↑ $31,500 this year", spark: up(287000, 12, 0.009) },
      { key: 5, title: "Schwab Roth IRA", details: ["Retirement", "Ann"], amount: "$52,604.00", amountNote: "↑ $4,660 this year", spark: up(48000, 12, 0.008) },
    ] },
    { key: "re", title: "Real estate", color: "#c58a2b", total: "$865,000.00", note: "↑ $21,000 (2.5%)", noteTone: "ok", items: [
      { key: 6, title: "Home on Maple Street", details: ["Primary home", "Zillow estimate"], amount: "$865,000.00", amountNote: "↑ $21,000 this year", spark: up(844000, 12, 0.002) },
    ] },
  ];

  const loans: CardGroup[] = [
    { key: "cards", title: "Credit cards", color: "#d0543b", total: "−$6,842.18", note: "↓ $1,120 this year", noteTone: "ok", items: [
      { key: 11, title: "Chase Sapphire Preferred", chip: { label: "Pay first", tone: "accent" }, details: ["22.99% APR", "$90 min"], amount: "$4,210.40", amountNote: "Clear by Mar 2027", progress: { value: 0.35, label: "4 of 11 months", tone: "danger" } },
      { key: 12, title: "Citi Double Cash", chip: { label: "Next", tone: "neutral" }, details: ["19.24% APR", "$40 min"], amount: "$2,631.78", amountNote: "Clear by Aug 2027", progress: { value: 0.22, label: "4 of 18 months", tone: "warn" } },
    ] },
    { key: "mortgage", title: "Mortgage", color: "#8a6bd1", total: "−$412,380.00", items: [
      { key: 13, title: "Rocket Mortgage", details: ["6.125% fixed", "30 years", "$2,980 a month"], amount: "$412,380.00", amountNote: "Paid off Jun 2052", progress: { value: 0.14, label: "14% paid" } },
    ] },
    { key: "auto", title: "Auto and student", color: "#2f9fb3", total: "−$38,904.60", items: [
      { key: 14, title: "Toyota Financial", details: ["4.9% APR", "$612 a month"], amount: "$14,220.60", amountNote: "Paid off Jan 2029", progress: { value: 0.62, label: "62% paid" } },
      { key: 15, title: "Federal Direct Loans", chip: { label: "RAP plan", tone: "info" }, details: ["6.52%", "Forgiveness 2051"], amount: "$24,684.00", amountNote: "$218 a month", progress: { value: 0.18, label: "18% paid" } },
    ] },
  ];

  const goals: CardGroup[] = [
    { key: "save", title: "Save up", color: "#3f9b6b", total: "$31,400 of $68,000", progress: { value: 0.46, label: "46%" }, items: [
      { key: 21, title: "Emergency fund", chip: { label: "Ahead", tone: "ok" }, details: ["Jun 2027", "3 months ahead"], amount: "$18,200", amountNote: "91% of $20,000", progress: { value: 0.91, tone: "ok" }, hue: 150 },
      { key: 22, title: "Japan trip", badge: "Example", chip: { label: "On track", tone: "accent" }, details: ["Oct 2027", "$540 a month"], amount: "$4,300", amountNote: "36% of $12,000", progress: { value: 0.36 }, hue: 12 },
      { key: 23, title: "New car", chip: { label: "At risk", tone: "warn" }, details: ["Jan 2028", "needs $410 more a month"], amount: "$8,900", amountNote: "25% of $36,000", progress: { value: 0.25, tone: "warn" }, hue: 210 },
      { key: 24, title: "Wedding gift", chip: { label: "Completed", tone: "ok" }, details: ["Reached Nov 2026"], amount: "$2,750", amountNote: "110% of $2,500", progress: { value: 1.1, tone: "ok" }, hue: 320 },
    ] },
    { key: "pay", title: "Pay down", color: "#d0543b", total: "$6,842 left", items: [
      { key: 25, title: "Credit cards", chip: { label: "On track", tone: "accent" }, details: ["22.99%", "$500 a month"], amount: "$6,842", amountNote: "Paid off Aug 2027", progress: { value: 0.41 }, hue: 5 },
    ] },
  ];

  const banks: CardGroup[] = [
    { key: "linked", title: "Linked banks", color: "#3f9b6b", items: [
      { key: 31, title: "Chase", chip: { label: "Connected", tone: "ok" }, details: ["3 accounts", "Updated 12 minutes ago"], amount: "1,284", amountNote: "transactions" },
      { key: 32, title: "Fidelity", chip: { label: "Sign in again", tone: "danger" }, details: ["2 accounts", "Last update 9 days ago"], amount: "412", amountNote: "transactions" },
      { key: 33, title: "Ally Bank", chip: { label: "Syncing", tone: "info" }, details: ["1 account", "Started 1 minute ago"] },
    ] },
  ];
  const sets = { accounts, loans, goals, banks };
  const titles = { accounts: "Accounts", loans: "Loans", goals: "Goals", banks: "Banks" } as Record<string, string>;
  let open = $state<string | number | null>(11);
</script>

{#snippet art(item: CardItem)}
  <svg viewBox="0 0 56 56" aria-hidden="true">
    <defs><linearGradient id={`g${item.key}`} x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color={`hsl(${item.hue} 70% 72%)`} /><stop offset="1" stop-color={`hsl(${item.hue} 55% 46%)`} /></linearGradient></defs>
    <rect width="56" height="56" fill={`url(#g${item.key})`} />
    <circle cx="40" cy="16" r="7" fill="rgba(255,255,255,.55)" />
    <path d="M0 44 L16 30 L28 40 L40 26 L56 42 L56 56 L0 56 Z" fill="rgba(255,255,255,.35)" />
    <path d="M0 50 L20 38 L34 48 L56 36 L56 56 L0 56 Z" fill="rgba(0,0,0,.12)" />
  </svg>
{/snippet}
{#snippet actions(item: CardItem)}
  <button class="tb-card-iconbtn tb-hover" aria-label={`Edit ${item.title}`}><svg viewBox="0 0 16 16"><path d="M10.5 2.5l3 3L6 13H3v-3z" /></svg></button>
  <button class="tb-card-iconbtn tb-hover" aria-label={`More for ${item.title}`}><svg viewBox="0 0 16 16"><path d="M3.5 8h.01M8 8h.01M12.5 8h.01" style="stroke-width:2.6" /></svg></button>
{/snippet}
{#snippet loanDetail(item: CardItem)}
  <div class="det"><label>Rate % <input value="22.99" /></label><label>Minimum $ <input value="90" /></label><label>Extra $ <input value="200" /></label><button>Save</button><span class="muted">Paying $200 extra clears it 5 months sooner and saves $612 in interest.</span></div>
{/snippet}

<div class="pv">
  {#each Object.entries(sets).filter(([k]) => which === "all" || which === k) as [k, gs] (k)}
    <section class="screen">
      <h1>{titles[k]}</h1>
      {#if k === "goals"}
        <TbCardList groups={gs} label={titles[k]} noun="goal" size="large" lead={art} {actions} onopen={() => {}} />
      {:else if k === "loans"}
        <TbCardList groups={gs} label={titles[k]} noun="debt" bind:open detail={loanDetail} {actions} />
      {:else}
        <TbCardList groups={gs} label={titles[k]} noun={k === "banks" ? "bank" : "account"} {actions} onopen={() => {}} reorder={k === "accounts"} />
      {/if}
    </section>
  {/each}
</div>

<style>
  .pv { background: var(--canvas); min-height: 100vh; padding: 24px 32px 40px; display: grid; gap: 28px; max-width: 900px; }
  h1 { font-size: 20px; margin: 0 0 12px; color: var(--ink); }
  .det { display: flex; gap: 12px; align-items: end; flex-wrap: wrap; font-size: 12px; }
  .det label { display: inline-flex; flex-direction: column; gap: 4px; color: var(--muted); }
  .det input { width: 80px; }
  .muted { color: var(--muted); }
</style>
