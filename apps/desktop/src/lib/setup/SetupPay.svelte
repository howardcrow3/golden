<script lang="ts">
  // Setup, stage 2: the paychecks Golden found, and whose pay each one is. The names start the
  // household in stage 3.
  import TbList from "../../turtlebox/TbList.svelte";
  import type { Column } from "../../turtlebox/tb-list";
  import { MONEY, track } from "../dataChanges.svelte";
  import { addPaystub, getLineSources, getRecurring, getRecurringLines, listAccounts, listAllTransactions, onboarding, removePaySource, savePaySource, setNotPay, setOnboardingPayName, vaultOpen, type Invoke, type Onboarding, type PaySource, type Recurring, type TxnRow } from "../api";
  import { parseDollars } from "../money";
  import LineDetail from "./LineDetail.svelte";
  import { formatCents } from "../money";
  import SetupStat from "./SetupStat.svelte";
  import { cadenceLabel, lastYear, recurringWindow, merchantName, merchantGroups, notPayRows, payLandsIn, looksLikeInvesting, looksLikePayroll, payRows, perMonth, type MerchantGroup } from "./setupData";

  let { invoke }: { invoke?: Invoke } = $props();
  let all = $state<Recurring[]>([]);
  let rows = $derived(payRows(all));
  let notPay = $derived(notPayRows(all));
  let expanded = $state<string | null>(null);
  let names = $state<Record<string, string>>({});
  let error = $state("");

  $effect(() => {
    track(...MONEY);
    getRecurring(...recurringWindow(), invoke)
      .then((r) => (all = Array.isArray(r) ? r : []))
      .catch(() => (all = []));
  });
  let sources = $state<PaySource[]>([]);
  let openSource = $state<string | null>(null);
  function took(o: Onboarding) {
    names = { ...(o.payNames ?? {}) };
    sources = o.paySources ?? [];
  }
  $effect(() => {
    onboarding(invoke).then(took).catch(() => {});
  });
  /** Money that came in where pay lands (checking, savings, a cash brokerage account) over the last year, for when no pay was found. */
  let deposits = $state<TxnRow[]>([]);
  let cash = $state<Set<string>>(new Set());
  $effect(() => {
    track(...MONEY);
    listAllTransactions(...lastYear(), invoke)
      .then((r) => (deposits = (Array.isArray(r) ? r : []).filter((l) => l.amountCents > 0 && !l.hidden)))
      .catch(() => (deposits = []));
    listAccounts(invoke)
      .then((a) => (cash = new Set((Array.isArray(a) ? a : []).filter((x) => payLandsIn(x.name, x.kind)).map((x) => x.name))))
      .catch(() => (cash = new Set()));
  });
  const CADENCES: [string, string, number][] = [
    ["weekly", "Every week", 52],
    ["biweekly", "Every 2 weeks", 26],
    ["semimonthly", "Twice a month", 24],
    ["monthly", "Every month", 12],
    ["irregular", "When it comes (a month's worth)", 12],
    ["yearly", "Once a year", 1],
  ];
  const perYearOf = (c: string) => CADENCES.find((x) => x[0] === c)?.[2] ?? 0;
  const sourceMonthly = (p: PaySource) => Math.round((p.netCents * perYearOf(p.cadence)) / 12);
  // Deposits not already counted as pay, by merchant, biggest first.
  // Money out of investments (a 529, an IRA, a sale) is never pay. Transfers stay listed:
  // an owner's draw from their own business is one.
  let added = $derived(new Set([...sources.map((p) => p.label.toLowerCase()), ...rows.map((r) => merchantName(r.payee).toLowerCase())]));
  let payroll = $derived(new Set(deposits.filter((l) => looksLikePayroll(l.payee)).map((l) => merchantName(l.payee).toLowerCase())));
  let cameIn = $derived(
    merchantGroups(
      deposits
        .filter((l) => (cash.has(l.account) || cash.size === 0) && !looksLikeInvesting(l.payee))
        .map((l) => ({ ...l, amountCents: -l.amountCents })),
    )
      .filter((g) => !added.has(g.merchant.toLowerCase()))
      // What says payroll first, then the biggest.
      .sort((a, b) => Number(payroll.has(b.merchant.toLowerCase())) - Number(payroll.has(a.merchant.toLowerCase())) || b.monthlyCents - a.monthlyCents)
      .slice(0, 10),
  );
  function guessCadence(count: number): string {
    if (count >= 45) return "weekly";
    if (count >= 25) return "biweekly";
    if (count >= 22) return "semimonthly";
    if (count >= 10) return "monthly";
    return "irregular";
  }
  async function act(p: Promise<Onboarding>) {
    error = "";
    try {
      took(await p);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  function isPay(g: MerchantGroup) {
    const cadence = guessCadence(g.count);
    const total = g.monthlyCents * 12;
    const net = cadence === "irregular" ? Math.round(total / 12) : Math.round(total / g.count);
    return act(savePaySource({ id: "", label: g.merchant, whose: "", cadence, netCents: net, grossCents: 0, retirementCents: 0, source: "deposits" }, invoke));
  }
  const update = (p: PaySource, change: Partial<PaySource>) => act(savePaySource({ ...p, ...change }, invoke));
  // Paystubs: one or more PDFs, scans or photos.
  let reading = $state("");
  function readBytes(f: File): Promise<Uint8Array> {
    return new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(new Uint8Array(r.result as ArrayBuffer));
      r.onerror = () => reject(new Error(`Couldn't read ${f.name}.`));
      r.readAsArrayBuffer(f);
    });
  }
  async function stubs(files: File[]) {
    if (!files.length) return;
    error = "";
    const problems: string[] = [];
    for (const f of files) {
      reading = `Reading ${f.name}…`;
      try {
        took(await addPaystub(f.name, await readBytes(f), invoke));
      } catch (e) {
        problems.push(e instanceof Error ? e.message : String(e));
      }
    }
    reading = "";
    error = problems.join(" ");
  }
  // By hand.
  let byHand = $state(false);
  let handLabel = $state("");
  let handCadence = $state("biweekly");
  let handNet = $state("");
  async function addByHand() {
    const cents = parseDollars(handNet) ?? 0;
    await act(savePaySource({ id: "", label: handLabel, whose: "", cadence: handCadence, netCents: cents, grossCents: 0, retirementCents: 0, source: "hand" }, invoke));
    if (!error) {
      byHand = false;
      handLabel = "";
      handNet = "";
    }
  }
  const SOURCE: Record<string, string> = { paystub: "From a paystub", hand: "Added by hand", deposits: "Picked from deposits" };
  async function name(payee: string, value: string) {
    error = "";
    try {
      names = { ...(await setOnboardingPayName(payee, value || null, invoke)).payNames };
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  async function markNotPay(payee: string, value: boolean) {
    error = "";
    try {
      await setNotPay(payee, value, invoke);
      if (value && expanded === payee) expanded = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const toggle = (r: Recurring) => (expanded = expanded === r.payee ? null : r.payee);
  let monthly = $derived(rows.reduce((a, r) => a + perMonth(r.yearlyCents), 0) + sources.reduce((a, p) => a + sourceMonthly(p), 0));
  let known = $derived([...new Set([...Object.values(names), ...sources.map((p) => p.whose).filter(Boolean)])]);
  let n = $derived(rows.length + sources.length);
  const sourceColumns: Column<PaySource>[] = [
    { id: "label", label: "Pay", cell: srcName, nowrap: false },
    { id: "cadence", label: "How often", cell: srcCadence, width: "190px", sortable: false },
    { id: "whose", label: "Whose", cell: srcWhose, width: "150px", sortable: false },
    { id: "netCents", label: "Each time", align: "right", cell: srcNet, width: "130px", sortable: false },
  ];
  const cameColumns: Column<MerchantGroup>[] = [
    { id: "merchant", label: "Came in from", cell: cameName, nowrap: false },
    { id: "count", label: "Times", align: "right", kind: "number", width: "90px" },
    { id: "monthlyCents", label: "A month", align: "right", cell: cameMonth, width: "120px" },
  ];
  let openCame = $state<string | null>(null);
  const columns: Column<Recurring>[] = [
    { id: "payee", label: "Deposit", cell: payeeCell, nowrap: false },
    { id: "cadence", label: "Schedule", format: (c: string) => cadenceLabel(c), width: "170px" },
    { id: "whose", label: "Whose", cell: whoseCell, width: "170px", sortable: false },
    { id: "typicalCents", label: "Each time", align: "right", cell: eachCell, width: "120px" },
  ];
</script>

{#snippet payeeCell(r: Recurring)}<span class="name"><span class="chev" aria-hidden="true">{expanded === r.payee ? "▾" : "▸"}</span>{merchantName(r.payee)}</span>{#if r.account}<span class="acct">Into {r.account}</span>{/if}{/snippet}
{#snippet notPayBtn(r: Recurring)}<button type="button" class="quiet" aria-label={`${merchantName(r.payee)} is not pay`} onclick={() => markNotPay(r.payee, true)}>Not pay</button>{/snippet}
{#snippet drill(r: Recurring)}
  <LineDetail {invoke} label={`Lines behind ${merchantName(r.payee)}`} load={() => getRecurringLines(r.payee, true, ...recurringWindow(), invoke)} />
{/snippet}
{#snippet eachCell(r: Recurring)}<b class="amt">{formatCents(r.typicalCents, { whole: true })}</b>{/snippet}
{#snippet whoseCell(r: Recurring)}
  <input class="who" list="setup-pay-names" value={names[r.payee] ?? ""} placeholder="Choose" aria-label={`Whose pay is ${r.payee}`} data-plain onchange={(e) => name(r.payee, e.currentTarget.value)} />
{/snippet}

{#snippet srcName(p: PaySource)}<span class="name">{p.label}</span><span class="acct">{SOURCE[p.source] ?? ""}{#if p.payDate}, paid {p.payDate}{/if}{#if p.grossCents}. {formatCents(p.grossCents, { whole: true })} before tax{#if p.retirementCents}, {formatCents(p.retirementCents, { whole: true })} to retirement{/if}{/if}{#if p.documentId} · <button type="button" class="undo" onclick={() => vaultOpen(p.documentId!, invoke)}>Open the paystub</button>{/if}</span>{/snippet}
{#snippet srcLines(p: PaySource)}
  {#if p.lines?.length}
    <table class="stub" aria-label={`${p.label} paycheck, line by line`} data-testid="paystub-lines">
      <tbody>
        {#each p.lines as l (l.category)}<tr><td>{l.category}</td><td class="amt" class:neg={l.cents < 0}>{formatCents(l.cents)}</td></tr>{/each}
        <tr class="net"><td>Net pay</td><td class="amt">{formatCents(p.lines.reduce((a, l) => a + l.cents, 0))}</td></tr>
      </tbody>
    </table>
  {:else}
    <p class="acct">Add the paystub to see gross pay, taxes and deductions line by line.</p>
  {/if}
{/snippet}
{#snippet srcCadence(p: PaySource)}
  <select class="who" aria-label={`How often ${p.label} is paid`} value={p.cadence} onchange={(e) => update(p, { cadence: e.currentTarget.value })}>
    {#each CADENCES as c (c[0])}<option value={c[0]}>{c[1]}</option>{/each}
  </select>
{/snippet}
{#snippet srcWhose(p: PaySource)}<input class="who" list="setup-pay-names" value={p.whose} placeholder="Choose" aria-label={`Whose pay is ${p.label}`} data-plain onchange={(e) => update(p, { whose: e.currentTarget.value })} />{/snippet}
{#snippet srcNet(p: PaySource)}<input class="who amt-in" inputmode="decimal" value={(p.netCents / 100).toFixed(2)} aria-label={`What ${p.label} pays each time`} data-plain onchange={(e) => update(p, { netCents: parseDollars(e.currentTarget.value) ?? p.netCents })} />{/snippet}
{#snippet srcRemove(p: PaySource)}<button type="button" class="quiet" aria-label={`Remove ${p.label}`} onclick={() => act(removePaySource(p.id, invoke))}>Remove</button>{/snippet}
{#snippet cameName(g: MerchantGroup)}<span class="name"><span class="chev" aria-hidden="true">{openCame === g.merchant ? "▾" : "▸"}</span>{g.merchant}</span>{#if payroll.has(g.merchant.toLowerCase())}<span class="acct">Looks like pay</span>{:else if g.category}<span class="acct">{g.category}</span>{/if}{/snippet}
{#snippet cameMonth(g: MerchantGroup)}<b class="amt">{formatCents(g.monthlyCents, { whole: true })}</b>{/snippet}
{#snippet cameIsPay(g: MerchantGroup)}<button type="button" class="quiet" aria-label={`${g.merchant} is pay`} onclick={() => isPay(g)}>This is pay</button>{/snippet}
{#snippet cameDrill(g: MerchantGroup)}<LineDetail {invoke} label={`Lines behind ${g.merchant}`} load={() => getLineSources(g.ids, invoke)} />{/snippet}

<SetupStat value={formatCents(monthly, { whole: true })} unit="net a month" sub={`Monthly net income: what lands in your accounts after tax, from ${n} ${n === 1 ? "source of pay" : "sources of pay"}.`} badge={String(n)} badgeLabel={n === 1 ? "pay source" : "pay sources"} />
<datalist id="setup-pay-names">{#each known as k (k)}<option value={k}></option>{/each}</datalist>
<TbList {rows} {columns} key={(r) => r.payee} bind:expanded onopen={toggle} expand={drill} actions={notPayBtn} label="Pay Golden found" noun={{ one: "paycheck", many: "paychecks" }} search={false} density="comfortable" emptyTitle="No regular paychecks found in your statements" emptyBody="Add a paystub or add pay by hand below, or pick your pay from the money that came in." />
{#if sources.length}
  <h3 class="head">Pay you added</h3>
  <TbList rows={sources} columns={sourceColumns} key={(p) => p.id} actions={srcRemove} bind:expanded={openSource} onopen={(p) => (openSource = openSource === p.id ? null : p.id)} expand={srcLines} label="Pay you added" noun={{ one: "pay", many: "pay" }} search={false} density="comfortable" />
{/if}
<div class="adds">
  <label class="tb-setup-link add">Add paystubs<input type="file" multiple accept=".pdf,image/*,.heic,.txt" aria-label="Add paystubs" onchange={(e) => { const picked = Array.from(e.currentTarget.files ?? []); e.currentTarget.value = ""; stubs(picked); }} /></label>
  <button type="button" class="tb-setup-link add" onclick={() => (byHand = !byHand)}>Add pay by hand</button>
  {#if reading}<span class="muted" role="status">{reading}</span>{/if}
</div>
<p class="line small">Paystubs are read on this computer and kept in Documents under Paystubs. Golden takes the employer, pay before and after tax, 401(k) and pay date from each one.</p>
{#if byHand}
  <form class="hand" onsubmit={(e) => { e.preventDefault(); addByHand(); }}>
    <label>Pay from<input bind:value={handLabel} placeholder="Employer, or your business" aria-label="Pay from" /></label>
    <label>How often<select bind:value={handCadence} aria-label="How often">{#each CADENCES as c (c[0])}<option value={c[0]}>{c[1]}</option>{/each}</select></label>
    <label>Take-home each time<input bind:value={handNet} inputmode="decimal" placeholder="Dollars" aria-label="Take-home each time" /></label>
    <button type="submit" class="tb-setup-go small">Add</button>
  </form>
{/if}
{#if cameIn.length}
  <h3 class="head">{rows.length ? "Other money that came in over the last year" : "Money that came in over the last year"}</h3>
  <p class="line small">{rows.length ? "Pay Golden missed may be here, such as a new job's first paychecks." : "None of it looked like a regular paycheck."} If one of these is your pay (for example draws from your business), choose This is pay. Money taken out of investments, such as a 529, is left out. Click one to see each deposit.</p>
  <TbList rows={cameIn} columns={cameColumns} key={(g) => g.merchant} bind:expanded={openCame} onopen={(g) => (openCame = openCame === g.merchant ? null : g.merchant)} expand={cameDrill} actions={cameIsPay} label="Money that came in" noun={{ one: "source", many: "sources" }} search={false} density="comfortable" />
{/if}
{#if notPay.length}
  <p class="later">Not counted as pay:
    {#each notPay as r, i (r.payee)}{#if i}, {/if}{merchantName(r.payee)} <button type="button" class="undo" aria-label={`Count ${merchantName(r.payee)} as pay again`} onclick={() => markNotPay(r.payee, false)}>Undo</button>{/each}
  </p>
{/if}
<p class="line">Click a deposit to see each line and the statement it came from. If one isn't pay, choose Not pay. Whose pay comes from the deposit's name when Golden can tell, and Golden saves the names for stage 3.</p>
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .stub { border-collapse: collapse; margin: 4px 0 8px 22px; font-size: 13px; min-width: 300px; }
  .stub td { padding: 3px 12px 3px 0; }
  .stub .amt { text-align: right; font-variant-numeric: tabular-nums; }
  .stub .neg { color: var(--muted); }
  .stub .net td { border-top: 1px solid var(--line); font-weight: 600; padding-top: 6px; }
  .name { color: var(--ink); font-weight: 500; }
  .chev { display: inline-block; width: 14px; color: var(--muted); font-size: 11px; }
  .acct { display: block; padding-left: 14px; font-size: 12px; color: var(--muted); }
  .quiet { font-size: 12.5px; }
  .later { margin: 0; font-size: 13px; color: var(--muted); }
  .undo { all: unset; cursor: pointer; color: var(--ink); text-decoration: underline; text-underline-offset: 2px; align-self: center; }
  .amt { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .who { width: 100%; height: 28px; }
  .line { margin: 0; padding-top: 14px; border-top: 1px solid var(--line); font-size: 13px; color: var(--muted); }
  .err { color: var(--danger); }
  .head { margin: 8px 0 0; font-size: 15px; color: var(--ink); }
  .adds { display: flex; flex-wrap: wrap; gap: 8px 18px; align-items: center; }
  .add { position: relative; cursor: pointer; }
  .add input[type="file"] { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .small { font-size: 12.5px; border-top: 0; padding-top: 0; }
  .hand { display: flex; flex-wrap: wrap; gap: 10px; align-items: flex-end; }
  .hand label { display: grid; gap: 4px; font-size: 12.5px; color: var(--muted); }
  .amt-in { text-align: right; }
  .muted { color: var(--muted); font-size: 13px; }
</style>
