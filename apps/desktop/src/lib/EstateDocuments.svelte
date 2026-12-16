<script lang="ts">
  // Estate documents: a checklist worked out from the household, and a will worksheet to take to an
  // attorney. Works before anything is entered: the example household stands in, and says so.
  import { getEstateDocuments, getHousehold, householdIsSaved, saveEstateDocuments, type EstateDoc, type EstateDocs, type Household, type Invoke, type WillPlan } from "./api";
  import { STATUS_LABELS, blankWill, buildChecklist, personName, suggestedWill, summarize, willText, withEntry, type CheckRow } from "./estateDocs";

  let { invoke, onnavigate, today = new Date() }: { invoke?: Invoke; onnavigate?: (page: string) => void; today?: Date } = $props();

  let household = $state<Household | null>(null);
  let example = $state(false);
  let saved = $state<EstateDocs>({ docs: [], wills: [] });
  let error = $state("");
  let view = $state<"checklist" | "will">("checklist");
  let open = $state<string | null>(null);
  let copied = $state("");

  $effect(() => {
    (async () => {
      try {
        const [h, isSaved, docs] = await Promise.all([getHousehold(invoke), householdIsSaved(invoke).catch(() => true), getEstateDocuments(invoke)]);
        household = h;
        example = !isSaved;
        saved = docs;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    })();
  });

  let rows = $derived(household ? buildChecklist(household, saved, today) : []);
  let summary = $derived(summarize(rows));
  let people = $derived(household?.people.length ? household.people.map(personName) : ["You"]);
  let groups = $derived([...people.map((p) => ({ title: p, person: p })), { title: "The household", person: "" }]);
  let minors = $derived((household?.children ?? []).filter((c) => today.getFullYear() - (Number(c.birthDate?.slice(0, 4)) || c.birthYear) < 18));
  let childNames = $derived((household?.children ?? []).map((c, i) => c.name.trim() || `Child ${i + 1}`));
  let willFor = $state("");
  let willPerson = $derived(people.includes(willFor) ? willFor : people[0]);
  let savedWill = $derived(saved.wills.find((w) => w.person === willPerson));
  let will = $derived<WillPlan>(savedWill ?? suggestedWill(willPerson, people.filter((p) => p !== willPerson), childNames, minors.length > 0));

  const key = (r: CheckRow) => `${r.kind}|${r.person}`;

  async function store(next: EstateDocs) {
    const before = saved;
    saved = next;
    error = "";
    try {
      saved = await saveEstateDocuments(next, invoke);
    } catch (e) {
      saved = before;
      error = e instanceof Error ? e.message : String(e);
    }
  }
  function setEntry(r: CheckRow, patch: Partial<EstateDoc>) {
    void store(withEntry(saved, { ...r.entry, ...patch }));
  }
  function setWill(patch: Partial<WillPlan>) {
    const next = { ...blankWill(willPerson), ...will, ...patch, person: willPerson };
    void store({ ...saved, wills: [...saved.wills.filter((w) => w.person !== willPerson), next] });
  }
  async function copyWill() {
    try {
      await navigator.clipboard.writeText(willText(will));
      copied = "Copied. Paste it into an email or a document.";
    } catch {
      copied = "Could not reach the clipboard.";
    }
  }
  const pct = (s: typeof summary) => (s.suggested ? Math.round((s.done / s.suggested) * 100) : 0);
</script>

<h1>Estate documents</h1>
<div class="tb-seg tabs" role="group" aria-label="Estate documents">
  <button type="button" aria-pressed={view === "checklist"} onclick={() => (view = "checklist")}>Checklist</button>
  <button type="button" aria-pressed={view === "will"} onclick={() => (view = "will")}>Will worksheet</button>
</div>

{#if example}
  <p class="assume" data-testid="ed-example">
    The list below is worked out for an example household. <button type="button" class="link" onclick={() => onnavigate?.("Retirement")}>Enter your own details</button>
    and it will follow your family, home and savings.
  </p>
{/if}
{#if error}<p class="err" role="alert">{error}</p>{/if}

{#if !household}
  {#if !error}<p class="hint">Loading…</p>{/if}
{:else if view === "checklist"}
  <section class="tiles" aria-label="Summary">
    <div class="tile"><span class="big" data-testid="ed-done">{summary.done} of {summary.suggested}</span><span>suggested documents in place</span></div>
    <div class="tile"><span class="big" data-testid="ed-todo">{summary.toDo}</span><span>to get or update</span></div>
    <div class="tile"><span class="big" data-testid="ed-unanswered">{summary.unanswered}</span><span>not answered yet</span></div>
    <div class="tile"><span class="big" data-testid="ed-due">{summary.due}</span><span>due for a fresh look</span></div>
  </section>
  <div class="bar" role="progressbar" aria-label="Documents in place" aria-valuenow={pct(summary)} aria-valuemin="0" aria-valuemax="100"><span style:width="{pct(summary)}%"></span></div>

  {#each groups as g}
    {@const mine = rows.filter((r) => r.person === g.person)}
    <section class="group" aria-label={g.title}>
      <h2>{g.title}</h2>
      <ul>
        {#each mine as r (key(r))}
          <li class:muted={!r.suggested} data-testid="ed-row-{r.kind}-{r.person || 'household'}">
            <div class="head">
              <div class="name">
                <strong>{r.label}</strong>
                {#if !r.suggested}<span class="tag">Maybe not needed</span>{/if}
                {#if r.due}<span class="tag due" data-testid="ed-due-{r.kind}">Review: {r.due}</span>{/if}
                <p class="what">{r.what} <span class="why">{r.why}</span></p>
              </div>
              <label class="status">
                <span class="sr">{r.label}{r.person ? ` for ${r.person}` : ""}</span>
                <select value={r.entry.status} onchange={(e) => setEntry(r, { status: (e.currentTarget as HTMLSelectElement).value as EstateDoc["status"] })}>
                  {#each Object.entries(STATUS_LABELS) as [v, label]}<option value={v}>{label}</option>{/each}
                </select>
              </label>
              <button type="button" class="link" aria-expanded={open === key(r)} onclick={() => (open = open === key(r) ? null : key(r))}>Details</button>
            </div>
            {#if open === key(r)}
              <div class="details">
                <label>Signed or last reviewed <input type="month" value={r.entry.reviewed.slice(0, 7)} onchange={(e) => setEntry(r, { reviewed: (e.currentTarget as HTMLInputElement).value })} /></label>
                <label>Where the original is <input type="text" placeholder="Fire safe at home" value={r.entry.kept} onchange={(e) => setEntry(r, { kept: (e.currentTarget as HTMLInputElement).value })} /></label>
                <label>Attorney or who has a copy <input type="text" placeholder="Name and phone" value={r.entry.contact} onchange={(e) => setEntry(r, { contact: (e.currentTarget as HTMLInputElement).value })} /></label>
                <label class="wide">Note <input type="text" value={r.entry.note} onchange={(e) => setEntry(r, { note: (e.currentTarget as HTMLInputElement).value })} /></label>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  <p class="note">
    Golden keeps track of your documents; it does not write them or give legal advice. Rules differ by state, so check with an estate attorney.
    Keep scans of each one in <button type="button" class="link" onclick={() => onnavigate?.("Documents")}>Documents</button>.
  </p>
{:else}
  <p class="hint">Write down the choices a will needs, then take this to an attorney or a will-writing service.{savedWill ? "" : " The first answers are suggestions from your household."}</p>
  {#if people.length > 1}
    <div class="tb-seg" role="group" aria-label="Whose will">
      {#each people as p}<button type="button" aria-pressed={willPerson === p} onclick={() => (willFor = p)}>{p}</button>{/each}
    </div>
  {/if}
  <form class="will" onsubmit={(e) => e.preventDefault()} data-testid="ed-will">
    {#if !savedWill}<p class="assume wide" data-testid="ed-will-suggested">Suggested starting answers. Change any of them and they are saved as yours.</p>{/if}
    <label>Executor (settles the estate) <input type="text" value={will.executor} onchange={(e) => setWill({ executor: (e.currentTarget as HTMLInputElement).value })} /></label>
    <label>Backup executor <input type="text" value={will.backupExecutor} onchange={(e) => setWill({ backupExecutor: (e.currentTarget as HTMLInputElement).value })} /></label>
    {#if minors.length || will.guardian}
      <label>Guardian for children under 18 <input type="text" value={will.guardian} onchange={(e) => setWill({ guardian: (e.currentTarget as HTMLInputElement).value })} /></label>
      <label>Backup guardian <input type="text" value={will.backupGuardian} onchange={(e) => setWill({ backupGuardian: (e.currentTarget as HTMLInputElement).value })} /></label>
    {/if}
    <label class="wide">Particular gifts, one per line <textarea rows="3" placeholder="Grandmother's ring to Kim" value={will.gifts} onchange={(e) => setWill({ gifts: (e.currentTarget as HTMLTextAreaElement).value })}></textarea></label>
    <label class="wide">Everything else goes to <input type="text" value={will.rest} onchange={(e) => setWill({ rest: (e.currentTarget as HTMLInputElement).value })} /></label>
    <label class="wide">Other wishes (funeral, pets, charities) <textarea rows="3" value={will.wishes} onchange={(e) => setWill({ wishes: (e.currentTarget as HTMLTextAreaElement).value })}></textarea></label>
  </form>
  <div class="actions">
    <button type="button" onclick={copyWill}>Copy worksheet</button>
    {#if copied}<span class="hint" role="status">{copied}</span>{/if}
  </div>
  <p class="note">This worksheet is not a will. A will must be signed and witnessed the way your state requires.</p>
{/if}

<style>
  .tabs { margin: 4px 0 12px; }
  .assume { background: var(--selected); border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px 12px; margin: 0 0 12px; font-size: 12.5px; }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 10px; margin-bottom: 8px; }
  .tile { border: 1px solid var(--line); border-radius: var(--r-md); padding: 10px 12px; display: grid; gap: 2px; font-size: 12.5px; color: var(--muted); }
  .big { font-size: 20px; font-weight: 600; color: var(--ink); }
  .bar { height: 6px; background: var(--line); border-radius: 3px; overflow: hidden; margin-bottom: 16px; }
  .bar span { display: block; height: 100%; background: var(--accent); }
  .group h2 { font-size: 15px; margin: 14px 0 6px; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  li { border: 1px solid var(--line); border-radius: var(--r-md); padding: 8px 12px; }
  li.muted { opacity: 0.7; }
  .head { display: grid; grid-template-columns: 1fr auto auto; gap: 12px; align-items: center; }
  .what { margin: 2px 0 0; font-size: 12.5px; color: var(--muted); }
  .why { font-style: italic; }
  .tag { font-size: 11px; border: 1px solid var(--line); border-radius: 10px; padding: 0 6px; margin-left: 6px; color: var(--muted); }
  .tag.due { color: var(--warn, #a15c00); border-color: currentColor; }
  .details, .will { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px 12px; margin-top: 8px; font-size: 12.5px; }
  .details label, .will label { display: grid; gap: 2px; }
  .wide { grid-column: 1 / -1; }
  .actions { display: flex; gap: 10px; align-items: center; margin: 10px 0; }
  .note { color: var(--muted); font-size: 12px; margin-top: 12px; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  .err { color: var(--danger, #b00020); }
  .hint { color: var(--muted); font-size: 12.5px; }
</style>
