<script lang="ts">
  // Goal settings: picture, name, target, optional date, what goes in each month, where the
  // money is counted from, and whether spending lowers progress. One dialog for new goals,
  // edits and turning an example into a real goal.
  import { Autosave } from "./autosave.svelte";
  import GoalArt from "./GoalArt.svelte";
  import { PICTURES, isPhoto, shrinkImage, suggestPicture } from "./goalArt";
  import { STATUS, goalMeta, monthYear } from "./goalStatus";
  import { removeGoal, setGoal, type AccountRow, type Goal, type GoalKind, type GoalLink, type GoalRow, type Invoke } from "./api";
  import { formatCents, parseDollars } from "./money";
  import { localToday } from "./localDate";

  let {
    invoke,
    goal = null,
    kind = "save",
    example = false,
    accounts = [],
    debtId = 0,
    onclose,
    onsaved,
  }: {
    invoke?: Invoke;
    /** The goal being edited, or an example to make real; null for a new goal. */
    goal?: GoalRow | null;
    kind?: GoalKind;
    example?: boolean;
    accounts?: AccountRow[];
    /** For a new pay-down goal: the debt to start with. */
    debtId?: number;
    onclose: () => void;
    onsaved?: () => void;
  } = $props();

  const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
  // svelte-ignore state_referenced_locally
  const start = goal;
  // svelte-ignore state_referenced_locally
  const editing = !!start && !example;
  const dollars = (c: number | null | undefined) => (c ? String(Math.round(c) / 100) : "");

  // svelte-ignore state_referenced_locally
  let k = $state<GoalKind>(start?.kind ?? kind);
  let name = $state(start?.name ?? "");
  let image = $state(start?.image ?? "");
  let target = $state(start && !(start.kind === "pay_down" && start.targetCents === start.startCents) ? dollars(start.targetCents) : "");
  let month = $state(start?.byDate ? Number(start.byDate.slice(5, 7)) : 0);
  let year = $state(start?.byDate ? Number(start.byDate.slice(0, 4)) : 0);
  let monthly = $state(dollars(start?.monthlyCents));
  let saved = $state(start && !start.links?.length && start.kind !== "pay_down" ? dollars(start.savedCents) : "");
  // svelte-ignore state_referenced_locally
  let debt = $state(String(start?.kind === "pay_down" ? (start.links?.[0]?.accountId ?? "") : debtId || ""));
  /** Account id → "" (all of it) or a set dollar amount; present means counted. */
  let from = $state<Record<string, string>>(Object.fromEntries((start?.kind !== "pay_down" ? (start?.links ?? []) : []).map((l) => [String(l.accountId), dollars(l.cents)])));
  let spendingReduces = $state(start?.spendingReduces ?? true);
  let pickerOpen = $state(false);
  let error = $state("");
  let busy = $state(false);
  let confirmRemove = $state(false);

  const thisYear = localToday().getUTCFullYear();
  const years = Array.from({ length: 41 }, (_, i) => thisYear + i);
  let savers = $derived(accounts.filter((a) => a.balanceCents >= 0));
  let debts = $derived(accounts.filter((a) => a.balanceCents < 0));
  let picked = $derived(debts.find((a) => String(a.id) === debt));
  let byDate = $derived(month && year ? `${year}-${String(month).padStart(2, "0")}-01` : "");

  /** What reaching the date asks each month, from what is typed. */
  let needed = $derived.by(() => {
    if (!byDate) return null;
    const t = k === "pay_down" ? (parseDollars(target) ?? (picked ? -picked.balanceCents : 0)) : (parseDollars(target) ?? 0);
    const have = k === "pay_down" ? (start?.kind === "pay_down" ? start.savedCents : 0) : start && !example ? start.savedCents : (parseDollars(saved) ?? 0);
    const now = localToday();
    const left = (Number(byDate.slice(0, 4)) - now.getUTCFullYear()) * 12 + Number(byDate.slice(5, 7)) - (now.getUTCMonth() + 1);
    if (left <= 0 || t <= have) return null;
    return Math.ceil((t - have) / left);
  });

  /** The preview card on the picture: live from what is typed. */
  let preview = $derived.by(() => {
    const t = k === "pay_down" ? (parseDollars(target) ?? (picked ? -picked.balanceCents : 0)) : (parseDollars(target) ?? 0);
    const have = start && !example ? start.savedCents : k === "pay_down" ? 0 : (parseDollars(saved) ?? 0);
    const pct = t > 0 ? Math.floor((have * 100) / t) : 0;
    const row = start && !example ? { ...start, byDate } : null;
    return { t, have, pct, row };
  });

  function chooseKind(next: GoalKind) {
    if (editing) return;
    k = next;
    error = "";
  }

  async function pickFile(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0];
    if (!f) return;
    try {
      image = await shrinkImage(f);
      pickerOpen = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function toggleFrom(id: number) {
    const key = String(id);
    if (key in from) {
      const { [key]: _, ...rest } = from;
      from = rest;
    } else from = { ...from, [key]: "" };
  }

  /** The goal as typed; throws with a plain message when something is missing or wrong. */
  function build(): Goal {
    const n = name.trim() || (k === "pay_down" && picked ? `Pay off ${picked.name}` : "");
    if (!n) throw new Error("Give the goal a name.");
    const t = target.trim() ? parseDollars(target) : null;
    if (target.trim() && (t === null || t <= 0)) throw new Error("Enter the target as a number, like 10000.");
    if (k === "save" && !t) throw new Error("Enter the amount to save, like 10000.");
    const m = monthly.trim() ? parseDollars(monthly) : null;
    if (monthly.trim() && (m === null || m < 0)) throw new Error("Enter the monthly amount as a number, like 250.");
    if ((month && !year) || (!month && year)) throw new Error("Pick both a month and a year, or clear the date.");
    let links: GoalLink[] = [];
    if (k === "pay_down") {
      if (!debt) throw new Error("Pick the card or loan to pay down.");
      links = [{ accountId: Number(debt) }];
    } else {
      for (const [id, amt] of Object.entries(from)) {
        const c = amt.trim() ? parseDollars(amt) : null;
        if (amt.trim() && (c === null || c <= 0)) throw new Error("Enter a set amount as a number, or leave it blank for all of it.");
        links.push({ accountId: Number(id), ...(c ? { cents: c } : {}) });
      }
    }
    const s = links.length || k === "pay_down" ? 0 : saved.trim() ? parseDollars(saved) : 0;
    if (s === null || s < 0) throw new Error("Enter what's saved so far as a number, like 0.");
    return {
      name: n,
      kind: k,
      targetCents: t ?? 0,
      savedCents: s,
      byDate,
      image: image || suggestPicture(n, k === "pay_down", ""),
      monthlyCents: m || null,
      spendingReduces,
      ...(links.length ? { links } : {}),
      ...(editing && start?.started ? { started: start.started } : {}),
    };
  }

  // An existing goal saves as it is changed; "Done" closes. A new goal is added with Add goal.
  let savedName = start?.name ?? "";
  const auto = new Autosave(
    () => (editing ? JSON.stringify([k, name, image, target, month, year, monthly, saved, debt, from, spendingReduces]) : null),
    async () => {
      const g = build();
      // A rename saves under the new name and drops the old one.
      await setGoal(g, invoke);
      if (savedName && savedName.toLowerCase() !== g.name.toLowerCase()) await removeGoal(savedName, invoke);
      savedName = g.name;
      onsaved?.();
    },
  );

  async function save() {
    error = "";
    if (editing) {
      await auto.flush();
      if (auto.status === "waiting" && auto.dirty) return void (error = auto.message);
      onclose();
      return;
    }
    let g: Goal;
    try {
      g = build();
    } catch (e) {
      return void (error = e instanceof Error ? e.message : String(e));
    }
    busy = true;
    try {
      await setGoal(g, invoke);
      onsaved?.();
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }


  async function remove() {
    if (!start) return;
    busy = true;
    try {
      await removeGoal(start.name, invoke);
      onsaved?.();
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  /** Show the dialog over the whole window, not inside the screen's scrolled area. */
  function toBody(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  $effect(() => {
    const onkeydown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      if (pickerOpen) pickerOpen = false;
      else onclose();
    };
    window.addEventListener("keydown", onkeydown, true);
    return () => window.removeEventListener("keydown", onkeydown, true);
  });
</script>

<div class="tb-scrim" use:toBody role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dlg" role="dialog" aria-modal="true" aria-labelledby="goal-dlg-title" data-testid="goal-dialog">
    <header>
      <h2 id="goal-dlg-title">{editing ? "Goal settings" : example ? "Make this goal yours" : "New goal"}</h2>
      <button class="x" type="button" aria-label="Close" onclick={onclose}>×</button>
    </header>

    <div class="body">
      <div class="hero" data-testid="goal-hero">
        <div class="hero-art"><GoalArt {image} name={name || (k === "pay_down" ? "loan" : "")} payDown={k === "pay_down"} size={128} /></div>
        <button type="button" class="change" onclick={() => (pickerOpen = !pickerOpen)} aria-expanded={pickerOpen} data-testid="goal-change-picture">Change picture</button>
        <div class="card">
          <div class="row1">
            <b>{name || (k === "pay_down" ? (picked ? `Pay off ${picked.name}` : "Pay off a debt") : "Your goal")}</b>
            <span class="num">{formatCents(preview.have)}</span>
          </div>
          <div class="row2">
            {#if preview.row && STATUS[preview.row.status].label}<span class={`chip ${STATUS[preview.row.status].tone}`}>{STATUS[preview.row.status].label}</span>{/if}
            <span class="muted">{preview.row ? goalMeta(preview.row) : byDate ? monthYear(byDate) : "No target date"}</span>
            <span class="muted right">{preview.t ? `${preview.pct}% of ${formatCents(preview.t, { whole: true })}` : ""}</span>
          </div>
          <div class="bar"><i style={`width:${Math.min(100, preview.pct)}%`}></i></div>
        </div>
      </div>

      {#if pickerOpen}
        <div class="pictures" role="listbox" aria-label="Pictures" data-testid="goal-pictures">
          {#each PICTURES as p (p.id)}
            <button type="button" role="option" aria-selected={image === p.id} title={p.label} aria-label={p.label} onclick={() => { image = p.id; pickerOpen = false; }}>
              <GoalArt image={p.id} size={44} />
            </button>
          {/each}
          <label class="own">
            <input type="file" accept="image/*" onchange={pickFile} data-testid="goal-own-picture" />
            <span>Use my own picture…</span>
          </label>
          {#if isPhoto(image)}<button type="button" class="link" onclick={() => (image = "")}>Remove my picture</button>{/if}
        </div>
      {/if}

      {#if !editing}
        <div class="seg" role="radiogroup" aria-label="Kind of goal">
          <button type="button" role="radio" aria-checked={k === "save"} onclick={() => chooseKind("save")}>Save up</button>
          <button type="button" role="radio" aria-checked={k === "pay_down"} onclick={() => chooseKind("pay_down")}>Pay down</button>
        </div>
      {/if}

      <label class="field">Name
        <input bind:value={name} aria-label="Goal name" placeholder={k === "pay_down" ? "Pay off the card" : "Emergency fund"} />
      </label>

      {#if k === "pay_down"}
        <label class="field">Card or loan
          <select bind:value={debt} aria-label="Debt to pay down" disabled={editing}>
            <option value="">Pick one…</option>
            {#each debts as a (a.id)}<option value={String(a.id)}>{a.name} · {formatCents(-a.balanceCents, { whole: true })} owed</option>{/each}
          </select>
        </label>
        {#if !debts.length}<p class="hint">No cards or loans yet. Add one on Loans, or import a statement, and it shows here.</p>{/if}
        <label class="field">Amount to pay off <span class="opt">(optional, all of it if blank)</span>
          <input bind:value={target} aria-label="Goal target" inputmode="decimal" placeholder={picked ? formatCents(-picked.balanceCents, { whole: true }) : "$0"} />
        </label>
      {:else}
        <label class="field">Target amount
          <input bind:value={target} aria-label="Goal target" inputmode="decimal" placeholder="$20,000" />
        </label>
      {/if}

      <div class="field">
        <div class="lab-row"><span>Target date <span class="opt">(optional)</span></span>{#if month || year}<button type="button" class="link" onclick={() => { month = 0; year = 0; }}>Clear</button>{/if}</div>
        <div class="pair">
          <select bind:value={month} aria-label="Target month">
            <option value={0}>Month</option>
            {#each MONTHS as mn, i}<option value={i + 1}>{mn}</option>{/each}
          </select>
          <select bind:value={year} aria-label="Target year">
            <option value={0}>Year</option>
            {#each years as y}<option value={y}>{y}</option>{/each}
          </select>
        </div>
      </div>

      <section class="plan">
        <h3>Each month</h3>
        <label class="field inline">{k === "pay_down" ? "Planned payment" : "Planned contribution"}
          <input bind:value={monthly} aria-label="Planned each month" inputmode="decimal" placeholder="$0" />
        </label>
        {#if needed}<p class="hint" data-testid="goal-needed">{formatCents(needed, { whole: true })} a month reaches it by {monthYear(byDate)}.</p>{/if}
      </section>

      {#if k === "save"}
        <section class="plan">
          <h3>Counted from</h3>
          {#if savers.length}
            <p class="hint">Tick the accounts that hold this money. Each dollar counts toward one goal only.</p>
            <ul class="accts">
              {#each savers as a (a.id)}
                <li>
                  <label><input type="checkbox" checked={String(a.id) in from} onchange={() => toggleFrom(a.id)} aria-label={`Count ${a.name}`} /> {a.name} <span class="muted">{formatCents(a.balanceCents, { whole: true })}</span></label>
                  {#if String(a.id) in from}
                    <input class="amt" bind:value={from[String(a.id)]} aria-label={`Amount from ${a.name}`} placeholder="all of it" inputmode="decimal" />
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}
          {#if !Object.keys(from).length}
            <label class="field inline">Saved so far
              <input bind:value={saved} aria-label="Goal saved so far" inputmode="decimal" placeholder="$0" />
            </label>
          {/if}
        </section>

        <div class="toggle">
          <div>
            <b>Spending lowers progress</b>
            <p>On: money taken out of these accounts lowers the goal, which suits an emergency fund. Off: what you put in stays counted.</p>
          </div>
          <button type="button" role="switch" aria-checked={spendingReduces} aria-label="Spending lowers progress" class="switch" onclick={() => (spendingReduces = !spendingReduces)}><i></i></button>
        </div>
      {/if}

      {#if error}<p class="err" role="alert">{error}</p>{/if}
    </div>

    <footer>
      {#if editing}
        {#if confirmRemove}
          <span class="muted">Remove this goal?</span>
          <button type="button" class="danger" disabled={busy} onclick={remove} data-testid="goal-remove-yes">Remove</button>
          <button type="button" onclick={() => (confirmRemove = false)}>Keep</button>
        {:else}
          <button type="button" class="link danger-link" onclick={() => (confirmRemove = true)} data-testid="goal-remove">Remove goal</button>
        {/if}
      {/if}
      <span class="sp"></span>
      {#if editing}
        <span class="muted">{auto.status === "saving" ? "Saving…" : auto.status === "saved" ? "Saved" : auto.status === "waiting" ? auto.message : "Changes save as you make them."}</span>
      {:else}
        <button type="button" onclick={onclose}>Cancel</button>
      {/if}
      <button type="button" class="primary" disabled={busy} onclick={save} data-testid="goal-save">{editing ? "Done" : "Add goal"}</button>
    </footer>
  </div>
</div>

<style>
  .dlg { width: min(520px, 100%); max-height: min(860px, 100%); display: flex; flex-direction: column; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: var(--shadow-pop); color: var(--body); font-size: 13px; overflow: hidden; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 16px 20px 8px; }
  header h2 { margin: 0; font-size: 16px; color: var(--ink); font-weight: 600; text-transform: none; letter-spacing: -0.01em; }
  .x { height: auto; border: 0; background: none; font-size: 22px; line-height: 1; color: var(--muted); cursor: pointer; padding: 2px 6px; border-radius: var(--r-sm); }
  .x:hover { background: var(--hover); color: var(--ink); }
  .body { overflow: auto; padding: 4px 20px 12px; display: grid; gap: 14px; }
  .hero { position: relative; height: 190px; border-radius: var(--r-md); overflow: hidden; background: linear-gradient(180deg, var(--paper), var(--selected)); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.5), inset 0 -10px 30px rgba(28, 24, 18, 0.06); }
  .hero-art { position: absolute; left: 50%; top: 10px; transform: translateX(-50%); }
  .change { height: auto; position: absolute; right: 10px; top: 10px; font-size: 12px; padding: 4px 10px; border-radius: var(--r-sm); border: 1px solid var(--line); background: var(--surface); color: var(--ink); cursor: pointer; box-shadow: 0 1px 2px rgba(28, 24, 18, 0.1); }
  .card { position: absolute; left: 14px; right: 14px; bottom: 12px; background: var(--surface); border-radius: var(--r-md); padding: 10px 12px; display: grid; gap: 6px; box-shadow: 0 1px 0 rgba(255, 255, 255, 0.6) inset, 0 2px 4px rgba(28, 24, 18, 0.08), 0 10px 24px -10px rgba(28, 24, 18, 0.28); }
  .row1, .row2 { display: flex; align-items: center; gap: 8px; }
  .row1 b { color: var(--ink); font-size: 14px; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row1 .num { color: var(--ink); font-weight: 600; font-variant-numeric: tabular-nums; }
  .row2 { font-size: 12px; }
  .right { margin-left: auto; }
  .bar { height: 6px; border-radius: var(--r-pill); background: var(--selected); overflow: hidden; box-shadow: inset 0 1px 1px rgba(28, 24, 18, 0.12); }
  .bar i { display: block; height: 100%; background: linear-gradient(180deg, color-mix(in srgb, var(--ok) 80%, white), var(--ok)); border-radius: inherit; transition: width 0.2s ease-out; }
  .chip { font-size: 11px; font-weight: 600; padding: 1px 7px; border-radius: var(--r-pill); background: var(--selected); color: var(--body); }
  .chip.ok { background: var(--ok-soft); color: var(--ok); }
  .chip.warn { background: var(--accent-soft); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  .chip.danger { background: color-mix(in srgb, var(--danger) 14%, var(--surface)); color: var(--danger); }
  .pictures { display: flex; flex-wrap: wrap; gap: 8px; padding: 10px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--paper); align-items: center; }
  .pictures button[role="option"] { padding: 2px; border: 2px solid transparent; border-radius: 14px; background: none; cursor: pointer; }
  .pictures button[aria-selected="true"] { border-color: var(--accent); }
  .own { font-size: 12px; color: var(--ink); cursor: pointer; padding: 6px 10px; border: 1px dashed var(--control); border-radius: var(--r-sm); }
  .own input { display: none; }
  .seg { display: inline-flex; padding: 3px; gap: 3px; border-radius: var(--r-md); background: var(--selected); justify-self: start; box-shadow: inset 0 1px 2px rgba(28, 24, 18, 0.1); }
  .seg button { height: auto; border: 0; background: none; padding: 5px 14px; border-radius: 8px; font: 500 13px var(--sans); color: var(--body); cursor: pointer; }
  .seg button[aria-checked="true"] { background: var(--surface); color: var(--ink); box-shadow: 0 1px 2px rgba(28, 24, 18, 0.15); }
  .field { display: grid; gap: 5px; color: var(--ink); font-weight: 500; font-size: 12.5px; }
  .field input, .field select { height: 34px; box-sizing: border-box; font: 400 13px var(--sans); padding: 0 9px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--surface); color: var(--ink); }
  .field.inline { grid-template-columns: 1fr 140px; align-items: center; }
  .opt { color: var(--muted); font-weight: 400; }
  .lab-row { display: flex; justify-content: space-between; align-items: center; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .plan { border-top: 1px solid var(--line); padding-top: 12px; display: grid; gap: 8px; }
  .plan h3 { margin: 0; font-size: 14px; color: var(--ink); font-weight: 600; }
  .hint { margin: 0; font-size: 12px; color: var(--muted); }
  .accts { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .accts li { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .accts label { display: flex; gap: 6px; align-items: center; color: var(--ink); }
  .amt { width: 110px; font: 400 13px var(--sans); padding: 5px 8px; border: 1px solid var(--line); border-radius: var(--r-sm); background: var(--surface); color: var(--ink); }
  .toggle { display: flex; gap: 14px; align-items: center; padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--r-md); background: var(--paper); }
  .toggle b { color: var(--ink); font-size: 13px; }
  .toggle p { margin: 3px 0 0; color: var(--muted); font-size: 12px; }
  .switch { padding: 0; flex: none; width: 38px; height: 22px; border-radius: 11px; border: 0; background: var(--control); position: relative; cursor: pointer; box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.2); }
  .switch[aria-checked="true"] { background: var(--accent); }
  .switch i { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: #fff; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); transition: transform 0.15s ease-out; }
  .switch[aria-checked="true"] i { transform: translateX(16px); }
  footer { display: flex; align-items: center; gap: 8px; padding: 12px 20px 16px; border-top: 1px solid var(--line); }
  footer .sp { flex: 1; }
  footer button:not(.link) { height: 32px; font: 500 13px var(--sans); padding: 7px 14px; border-radius: var(--r-sm); border: 1px solid var(--line); background: var(--surface); color: var(--ink); cursor: pointer; }
  footer button.primary { background: var(--ink); color: var(--on-ink); border-color: var(--ink); }
  footer button.danger { background: var(--danger); color: var(--on-ink); border-color: var(--danger); }
  .link { height: auto; border: 0; background: none; color: var(--body); text-decoration: underline; cursor: pointer; font-size: 12px; padding: 0; }
  .danger-link { color: var(--danger); }
  .muted { color: var(--muted); }
  .err { color: var(--danger); margin: 0; }
</style>
