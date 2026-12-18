<script lang="ts">
  // Setup, stage 3: who is in the household, as in the onboarding mock. Adults (started from the
  // names on the pay) with the year they were born and when they plan to stop working, children
  // with their birth year and college, then how you file taxes and where you live. Saves as you type.
  import { onDestroy } from "svelte";
  import { getHousehold, onboarding, saveHousehold, type Household, type Invoke } from "../api";
  import { fromForm, newChild, newPerson, toForm, type Form } from "../household";
  import { addPeople } from "../familyPrefill";
  import { US_STATES } from "./usStates";
  import { niceName } from "./setupData";

  let { invoke }: { invoke?: Invoke } = $props();
  let f = $state<Form | null>(null);
  let fromPay = $state<string[]>([]);
  /** Whose pay each paycheck is, by payee, to say where a name came from. */
  let payNames = $state<Record<string, string>>({});
  let loaded: Household | null = null;
  let snapshot = "";
  let error = $state("");
  let waiting = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  const thisYear = new Date().getFullYear();

  $effect(() => {
    (async () => {
      try {
        const [o, h] = await Promise.all([onboarding(invoke).catch(() => null), getHousehold(invoke)]);
        loaded = h;
        const form = toForm(h);
        snapshot = JSON.stringify(form);
        // The names chosen for each paycheck become the adults, once.
        const names = [...new Set(Object.values(o?.payNames ?? {}))];
        addPeople(form, names.map((name) => ({ name, role: "owner", accounts: [] })), thisYear);
        fromPay = names;
        payNames = o?.payNames ?? {};
        form.people.forEach((p, i) => (p.relationship = i === 0 ? "" : p.relationship === "partner" ? "partner" : "spouse"));
        f = form;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });
  // Every change saves itself a moment after typing stops.
  $effect(() => {
    if (!f) return;
    const now = JSON.stringify(f);
    if (now === snapshot) return;
    clearTimeout(timer);
    timer = setTimeout(() => void save(), 600);
  });
  onDestroy(() => {
    clearTimeout(timer);
    if (f && JSON.stringify(f) !== snapshot) void save();
  });
  async function save() {
    if (!f) return;
    const now = JSON.stringify(f);
    let h: Household;
    try {
      h = fromForm($state.snapshot(f) as Form);
    } catch (e) {
      waiting = e instanceof Error ? e.message : String(e);
      return;
    }
    waiting = "";
    error = "";
    try {
      await saveHousehold(h, invoke, loaded);
      loaded = h;
      snapshot = now;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const yearOf = (d: string | undefined) => (/^\d{4}/.test(d ?? "") ? (d ?? "").slice(0, 4) : "");
  /** Typing a birth year keeps the month and day already known, else uses July 1. */
  function setYear(p: Form["people"][number], y: string) {
    const year = y.replace(/\D/g, "").slice(0, 4);
    if (year.length !== 4) return;
    p.birthDate = /^\d{4}-\d{2}-\d{2}$/.test(p.birthDate) ? `${year}${p.birthDate.slice(4)}` : `${year}-07-01`;
  }
  const initial = (n: string) => (n.trim()[0] ?? "?").toUpperCase();
  const paidBy = (n: string) =>
    Object.entries(payNames)
      .filter(([, who]) => who.trim().toLowerCase() === n.trim().toLowerCase())
      .map(([payee]) => niceName(payee))
      .join(", ");
  const isFromPay = (n: string) => fromPay.some((x) => x.trim().toLowerCase() === n.trim().toLowerCase());
  const FILINGS: [Household["filing"], string][] = [
    ["married_joint", "Married filing jointly"],
    ["single", "Single"],
    ["head_of_household", "Head of household"],
    ["married_separate", "Married filing separately"],
  ];
  /** Add a partner (up to two adults), a child, or a dependent such as a parent you support. */
  function addPerson(as: "partner" | "child" | "dependent") {
    if (!f) return;
    if (as === "partner") f.people.push({ ...newPerson(), relationship: "spouse" });
    else f.children.push({ ...newChild(thisYear), relationship: as === "dependent" ? "dependent" : "" });
  }
  const RELATIONS: [string, string][] = [
    ["", "Child"],
    ["grandchild", "Grandchild"],
    ["dependent", "Other dependent"],
  ];
</script>

{#if f}
  <div class="group">
    <p class="gh">Adults</p>
    {#each f.people as p, i (i)}
      <div class="person">
        <span class="av" aria-hidden="true">{initial(p.name)}</span>
        <div class="who">
          <span class="nm"><input class="name" size={Math.max(6, p.name.length + 1)} bind:value={p.name} placeholder={i === 0 ? "Your name" : "Name"} aria-label={`Adult ${i + 1} name`} data-plain />{#if p.name && isFromPay(p.name)}<span class="tag">From your statements</span>{/if}</span>
          {#if p.name && paidBy(p.name)}<span class="paid">{paidBy(p.name)}</span>{/if}
        </div>
        <label>Born in<input value={yearOf(p.birthDate)} inputmode="numeric" maxlength="4" placeholder="Year" aria-label={`${p.name || `Adult ${i + 1}`} born in`} data-plain oninput={(e) => setYear(p, e.currentTarget.value)} /></label>
        <label>Plans to stop working at<input type="number" min="40" max="90" bind:value={p.retireAge} aria-label={`${p.name || `Adult ${i + 1}`} plans to stop working at`} data-plain /></label>
      </div>
    {/each}
  </div>
  {#if f.children.length}
    <div class="group">
      <p class="gh">Children and dependents</p>
      {#each f.children as c, i (i)}
        <div class="person">
          <span class="av" aria-hidden="true">{initial(c.name)}</span>
          <div class="who">
            <input class="name" bind:value={c.name} placeholder="Name" aria-label={`Child ${i + 1} name`} data-plain />
            <select class="rel" bind:value={c.relationship} aria-label={`${c.name || `Person ${i + 1}`} is your`}>
              {#each RELATIONS as [v, l] (v)}<option value={v}>{l}</option>{/each}
            </select>
          </div>
          <label>Born in<input bind:value={c.birthYear} inputmode="numeric" maxlength="4" placeholder="Year" aria-label={`${c.name || `Child ${i + 1}`} born in`} data-plain /></label>
          <label>College, a year<input bind:value={c.college} inputmode="numeric" placeholder="Dollars" aria-label={`${c.name || `Child ${i + 1}`} college a year`} /></label>
        </div>
      {/each}
    </div>
  {/if}
  <div class="adds">
    {#if f.people.length < 2}<button type="button" class="add" onclick={() => addPerson("partner")}>+ Add a partner</button>{/if}
    <button type="button" class="add" onclick={() => addPerson("child")}>+ Add a child</button>
    <button type="button" class="add" onclick={() => addPerson("dependent")} title="Someone you support, such as a parent. Counts for taxes and the plan.">+ Add a dependent</button>
  </div>
  <div class="tax">
    <label>How you file taxes
      <select bind:value={f.filing} aria-label="How you file taxes">
        {#each FILINGS as [v, l] (v)}<option value={v}>{l}</option>{/each}
      </select>
    </label>
    <label>Where you live
      <select bind:value={f.state} aria-label="State you live in">
        <option value="">Choose</option>
        {#each US_STATES as [code, name] (code)}<option value={code}>{name}</option>{/each}
      </select>
    </label>
  </div>
  {#if waiting}<p class="wait">{waiting}</p>{/if}
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

<style>
  .group { display: flex; flex-direction: column; }
  .gh { margin: 0; padding-bottom: 10px; border-bottom: 1px solid var(--line); font-size: 11.5px; font-weight: 600; letter-spacing: .1em; text-transform: uppercase; color: var(--muted); }
  .person { display: grid; grid-template-columns: 44px minmax(0, 1fr) 160px 200px; align-items: end; gap: 16px; padding: 16px 0; border-bottom: 1px solid var(--line); }
  .person:last-child { border-bottom: 0; }
  @container (max-width: 640px) { .person { grid-template-columns: 44px minmax(0, 1fr); } }
  .av { width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; align-self: center; background: var(--accent-soft); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); font-weight: 700; }
  .who { align-self: center; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .nm { display: flex; align-items: center; gap: 8px; }
  .paid { display: block; margin-top: 2px; font-size: 12.5px; color: var(--body); }
  .name { width: auto; min-width: 0; height: 32px; font-size: 15px; font-weight: 600; background: transparent; box-shadow: none; padding: 0 4px; margin-left: -4px; }
  .tag { flex: none; font-size: 11.5px; font-weight: 600; padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: color-mix(in srgb, var(--accent) 45%, var(--ink)); }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--body); }
  label input, label select { height: 44px; width: 100%; box-sizing: border-box; font-size: 15px; }
  .adds { display: flex; flex-wrap: wrap; gap: 8px; }
  .rel { align-self: flex-start; height: 26px; min-height: 0; padding: 0 24px 0 8px; font-size: 12px; border-radius: 8px; width: auto; }
  .add { align-self: flex-start; height: 40px; padding: 0 20px; border-radius: 999px; background: var(--raised); box-shadow: inset 0 0 0 1px var(--line); font-size: 14px; }
  .tax { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; padding-top: 16px; border-top: 1px solid var(--line); }
  .wait { margin: 0; font-size: 12.5px; color: var(--muted); }
  .err { margin: 0; color: var(--danger); }
</style>
