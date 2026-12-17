<script lang="ts">
  import { familyTimeline, getHousehold, householdIsSaved, saveHousehold, type Invoke, type LifeEvent } from "./api";
  import { fromForm, newChild, newPerson, removePerson, toForm, type Form } from "./household";
  import { addPeople, takeFamilyPeople } from "./familyPrefill";

  let { invoke }: { invoke?: Invoke } = $props();
  let f = $state<Form | null>(null);
  let events = $state<LifeEvent[]>([]);
  let example = $state(false);
  let error = $state("");
  let note = $state("");
  /** Says who was just added from a statement, until saved. */
  let addedNote = $state("");
  let busy = $state(false);
  let showAll = $state(false);
  const thisYear = new Date().getFullYear();
  /** How many timeline rows show before "Show all". */
  const FIRST = 12;

  function fail(e: unknown) {
    error = e instanceof Error ? e.message : String(e);
  }

  async function load() {
    try {
      const [h, t, saved] = await Promise.all([getHousehold(invoke), familyTimeline(invoke), householdIsSaved(invoke)]);
      f = normalize(toForm(h));
      events = t;
      example = !saved;
      const added = addPeople(f, takeFamilyPeople(), thisYear);
      if (added.length) addedNote = `Added ${added.join(", ")} from a statement. Add birth dates, then Save.`;
    } catch (e) {
      fail(e);
    }
  }

  async function save() {
    if (!f) return;
    error = "";
    note = "";
    busy = true;
    try {
      await saveHousehold(fromForm(f), invoke);
      f = normalize(toForm(await getHousehold(invoke)));
      events = await familyTimeline(invoke);
      example = false;
      note = "Saved. The plan and timeline use these details.";
      addedNote = "";
      window.dispatchEvent(new CustomEvent("golden:household-saved"));
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  /** The first adult is "you" (stored empty); anyone after is a spouse unless they are a partner. */
  function normalize(form: Form): Form {
    form.people.forEach((p, i) => {
      if (i === 0) p.relationship = "";
      else if (p.relationship !== "partner") p.relationship = "spouse";
    });
    return form;
  }

  /** Whole years old today, or "" when the date is not complete. */
  function ageNow(date: string | undefined): string {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec((date ?? "").trim());
    if (!m) return "";
    const now = new Date();
    let a = now.getFullYear() - Number(m[1]);
    if (now.getMonth() + 1 < Number(m[2]) || (now.getMonth() + 1 === Number(m[2]) && now.getDate() < Number(m[3]))) a -= 1;
    return a >= 0 ? `age ${a}` : "not born yet";
  }

  function childAge(c: Form["children"][number]): string {
    if ((c.birthDate ?? "").trim()) return ageNow(c.birthDate);
    const y = Number(c.birthYear);
    return Number.isInteger(y) && y > 1900 ? (y > thisYear ? "not born yet" : `about ${thisYear - y}`) : "";
  }

  let shown = $derived(showAll ? events : events.slice(0, FIRST));
  /** Timeline rows grouped by year, keeping order. */
  let byYear = $derived.by(() => {
    const out: { year: number; items: LifeEvent[] }[] = [];
    for (const e of shown) {
      const last = out[out.length - 1];
      if (last && last.year === e.year) last.items.push(e);
      else out.push({ year: e.year, items: [e] });
    }
    return out;
  });

  $effect(() => {
    load();
  });
</script>

<h1>Family</h1>
{#if error}<p class="err" role="alert">{error}</p>{/if}
{#if f}
  <p class="muted">
    Everyone in your household. Golden uses these birth dates to know when college, retirement, Social Security, Medicare and required withdrawals come up.
    The Retirement plan uses the same details, so a change here shows there too.
  </p>
  {#if addedNote}<p class="hint" role="status" data-testid="family-added">{addedNote}</p>{/if}
  {#if example}<p class="hint" data-testid="family-example">These are example details until you save your own.</p>{/if}

  <form onsubmit={(e) => { e.preventDefault(); save(); }}>
    <section class="tb-section" aria-label="Adults">
      <h2>Adults</h2>
      {#each f.people as p, i}
        <div class="row" data-testid="family-adult">
          <label>Name <input bind:value={p.name} aria-label={`Adult ${i + 1} name`} placeholder={i === 0 ? "You" : "Name"} /></label>
          <label>Relationship
            <select bind:value={p.relationship} aria-label={`Adult ${i + 1} relationship`}>
              {#if i === 0}<option value="">You</option>{:else}<option value="spouse">Spouse</option><option value="partner">Partner</option>{/if}
            </select>
          </label>
          <label>Birth date{ageNow(p.birthDate) ? ` · ${ageNow(p.birthDate)}` : ""} <input type="date" bind:value={p.birthDate} aria-label={`Adult ${i + 1} birth date`} /></label>
          <label>Retire at <input type="number" class="num" min="18" max="100" bind:value={p.retireAge} aria-label={`Adult ${i + 1} retirement age`} /></label>
          {#if i > 0}<button type="button" onclick={() => (f = removePerson(f!, i))} aria-label={`Remove ${p.name || `adult ${i + 1}`}`}>Remove</button>{/if}
        </div>
      {/each}
      {#if f.people.length < 4}<div><button type="button" onclick={() => f!.people.push({ ...newPerson(), relationship: "spouse" })}>Add an adult</button></div>{/if}
      {#if f.people.length > 1}<p class="hint">Income for a removed adult is removed too.</p>{/if}
    </section>

    <section class="tb-section" aria-label="Children and dependents">
      <h2>Children and dependents</h2>
      <p class="hint">Costs are on top of everyday spending. Leave college age and years empty for 18 and 4 years. Childcare runs from birth through age 12.</p>
      {#each f.children as c, i}
        <div class="row" data-testid="family-child">
          <label>Name <input bind:value={c.name} aria-label={`Dependent ${i + 1} name`} /></label>
          <label>Relationship
            <select bind:value={c.relationship} aria-label={`Dependent ${i + 1} relationship`}>
              <option value="">Child</option>
              <option value="grandchild">Grandchild</option>
              <option value="dependent">Other dependent</option>
            </select>
          </label>
          <label>Birth date{childAge(c) ? ` · ${childAge(c)}` : ""} <input type="date" bind:value={c.birthDate} aria-label={`Dependent ${i + 1} birth date`} /></label>
          {#if !(c.birthDate ?? "").trim()}
            <label>or year <input class="num" bind:value={c.birthYear} aria-label={`Dependent ${i + 1} birth year`} size="5" /></label>
          {/if}
          {#if c.relationship !== "dependent"}
            <label>College at <input class="num" bind:value={c.collegeAge} placeholder="18" aria-label={`Dependent ${i + 1} college start age`} /></label>
            <label>Years <input class="num" bind:value={c.collegeYears} placeholder="4" aria-label={`Dependent ${i + 1} college years`} /></label>
            <label>College/yr <input bind:value={c.college} inputmode="numeric" aria-label={`Dependent ${i + 1} college cost`} /></label>
            <label>Childcare/yr <input bind:value={c.childcare} inputmode="numeric" aria-label={`Dependent ${i + 1} childcare cost`} /></label>
          {/if}
          <button type="button" onclick={() => f!.children.splice(i, 1)} aria-label={`Remove ${c.name || `dependent ${i + 1}`}`}>Remove</button>
        </div>
      {/each}
      <div><button type="button" onclick={() => f!.children.push(newChild(thisYear))}>Add a child or dependent</button></div>
    </section>

    <p class="actions">
      <button type="submit" class="primary" disabled={busy}>{busy ? "Saving…" : "Save"}</button>
      {#if note}<span class="muted" role="status">{note}</span>{/if}
    </p>
  </form>

  <section class="tb-section" aria-label="Family timeline">
    <h2>What's coming up</h2>
    {#if events.length === 0}
      <p class="muted" data-testid="timeline-empty">Add birth dates to see when each milestone comes up.</p>
    {:else}
      <table class="timeline" data-testid="family-timeline">
        <tbody>
          {#each byYear as g (g.year)}
            {#each g.items as e, j (e.whoId + e.key)}
              <tr class:first={j === 0} class:now={g.year === thisYear} data-testid={`life-${e.whoId}-${e.key}`}>
                <th scope="row">{j === 0 ? g.year : ""}</th>
                <td class="who">{e.who} <span class="age">{e.age}</span></td>
                <td>{e.label}</td>
              </tr>
            {/each}
          {/each}
        </tbody>
      </table>
      {#if events.length > FIRST}
        <button type="button" class="link" onclick={() => (showAll = !showAll)}>{showAll ? "Show fewer" : `Show all ${events.length}`}</button>
      {/if}
      <p class="hint">Ages that change with the law (Social Security, required withdrawals) follow each person's birth year. The planned Social Security claim age comes from Retirement assumptions.</p>
    {/if}
  </section>
{/if}

<style>
  .row { display: flex; gap: 10px; flex-wrap: wrap; align-items: end; padding-bottom: 10px; border-bottom: 1px solid var(--line, rgba(127, 127, 127, 0.15)); }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  input { width: 120px; }
  input[type="date"] { width: 140px; }
  input.num { width: 56px; }
  select { width: auto; min-width: 100px; }
  .age { color: var(--muted); font-size: 11px; }
  .actions { display: flex; gap: 12px; align-items: center; margin: 0 0 20px; }
  .timeline { border-collapse: collapse; width: 100%; font-size: 13px; }
  .timeline th { text-align: left; font-weight: 600; width: 60px; vertical-align: top; padding: 4px 8px 4px 0; }
  .timeline td { padding: 4px 8px 4px 0; vertical-align: top; }
  .timeline tr.first td, .timeline tr.first th { border-top: 1px solid var(--line, rgba(127, 127, 127, 0.2)); }
  .timeline tr.now th { color: var(--accent, inherit); }
  .who { width: 160px; white-space: nowrap; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); cursor: pointer; text-decoration: underline; }
</style>
