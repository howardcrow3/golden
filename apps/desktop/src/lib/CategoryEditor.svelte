<script lang="ts">
  import { track } from "./dataChanges.svelte";
  import { addCategory, categoryList, mergeCategory, renameCategory, setCategoryGroup, setCategoryHidden, type CategoryInfo, type Invoke } from "./api";

  /** Add, rename, merge, hide and group categories. `onchange` runs after any change. */
  let { invoke, onchange }: { invoke?: Invoke; onchange?: () => void } = $props();
  let cats = $state<CategoryInfo[]>([]);
  let error = $state("");
  let note = $state("");
  let newName = $state("");
  let newKind = $state("expense");
  let newGroup = $state("");
  /** The row being renamed or merged, and what is typed or picked for it. */
  let editing = $state<{ name: string; mode: "rename" | "merge"; value: string } | null>(null);
  /** A merge waiting on the rules question. */
  let asking = $state<{ from: string; into: string } | null>(null);
  let showHidden = $state(false);

  let groups = $derived([...new Set(cats.map((c) => c.group).filter((g): g is string => !!g))].sort());
  let shown = $derived(cats.filter((c) => showHidden || !c.hidden));
  let byGroup = $derived.by(() => {
    const m = new Map<string, CategoryInfo[]>();
    for (const c of shown) {
      const g = c.group ?? "";
      m.set(g, [...(m.get(g) ?? []), c]);
    }
    return [...m.entries()].sort(([a], [b]) => (a === "" ? 1 : b === "" ? -1 : a.localeCompare(b)));
  });

  async function load() {
    try {
      const l = await categoryList(invoke);
      cats = Array.isArray(l) ? l : [];
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    track("categories");
    void load();
  });

  async function act(f: () => Promise<unknown>, done?: string) {
    error = "";
    note = "";
    try {
      await f();
      if (done) note = done;
      await load();
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function add() {
    const name = newName.trim();
    if (!name) return;
    await act(() => addCategory(name, newKind, newGroup.trim() || null, invoke), `Added ${name}.`);
    newName = "";
  }

  async function finishEdit() {
    if (!editing) return;
    const { name, mode, value } = editing;
    const v = value.trim();
    if (!v || v === name) {
      editing = null;
      return;
    }
    if (mode === "rename") {
      // Close first, so Enter then the blur that follows can't rename twice.
      editing = null;
      await act(() => renameCategory(name, v, invoke), `Renamed ${name} to ${v}.`);
    } else {
      asking = { from: name, into: v };
      editing = null;
    }
  }

  async function merge(rewrite: boolean) {
    if (!asking) return;
    const { from, into } = asking;
    asking = null;
    let res = { moved: 0, rulesRewritten: 0 };
    await act(async () => {
      res = await mergeCategory(from, into, rewrite, invoke);
    });
    if (!error) {
      note = `Merged ${from} into ${into}: ${res.moved} line${res.moved === 1 ? "" : "s"} moved` + (rewrite ? `, ${res.rulesRewritten} remembered rule${res.rulesRewritten === 1 ? "" : "s"} now file into ${into}.` : ". Remembered rules were left as they were.");
    }
  }
</script>

<section class="cats" data-testid="category-editor">
  <h2>Categories</h2>
  <form class="add" onsubmit={(e) => { e.preventDefault(); void add(); }}>
    <input bind:value={newName} aria-label="New category name" placeholder="New category" />
    <select bind:value={newKind} aria-label="New category kind">
      <option value="expense">Spending</option>
      <option value="income">Income</option>
    </select>
    <input bind:value={newGroup} aria-label="New category group" placeholder="Group (optional)" list="cat-groups" />
    <button type="submit" disabled={!newName.trim()}>Add</button>
  </form>
  <datalist id="cat-groups">{#each groups as g}<option value={g}></option>{/each}</datalist>
  <label class="check"><input type="checkbox" bind:checked={showHidden} aria-label="Show hidden categories" /> Show hidden</label>

  {#if asking}
    <div class="ask" role="alertdialog" aria-label="Merge rules question">
      <p>Merge <strong>{asking.from}</strong> into <strong>{asking.into}</strong>. Should merchants you taught Golden to file under {asking.from} go to {asking.into} from now on?</p>
      <button type="button" onclick={() => merge(true)}>Yes, update my rules</button>
      <button type="button" onclick={() => merge(false)}>No, keep my rules</button>
      <button type="button" class="link" onclick={() => (asking = null)}>Cancel</button>
    </div>
  {/if}

  {#each byGroup as [group, list]}
    <h3>{group || "No group"}</h3>
    <ul>
      {#each list as c (c.name)}
        <li data-testid="category-row" class:hidden={c.hidden}>
          {#if editing?.name === c.name && editing.mode === "rename"}
            <!-- Saves on Enter or when the field is left; Escape keeps the old name. -->
            <input bind:value={editing.value} aria-label={`New name for ${c.name}`} onkeydown={(e) => { if (e.key === "Enter") void finishEdit(); else if (e.key === "Escape") editing = null; }} onblur={() => { if (editing?.mode === "rename") void finishEdit(); }} />
          {:else if editing?.name === c.name && editing.mode === "merge"}
            Merge {c.name} into
            <select bind:value={editing.value} aria-label={`Merge ${c.name} into`}>
              <option value="">Choose…</option>
              {#each cats.filter((o) => o.name !== c.name && !o.locked) as o}<option value={o.name}>{o.name}</option>{/each}
            </select>
            <button type="button" onclick={finishEdit} disabled={!editing.value}>Merge now</button>
            <button type="button" class="link" onclick={() => (editing = null)}>Cancel</button>
          {:else}
            <span class="name">{c.name}</span>
            <span class="meta">{c.kind === "income" ? "Income" : c.kind === "transfer" ? "Transfer" : "Spending"} · {c.lines} line{c.lines === 1 ? "" : "s"}{c.hidden ? " · hidden" : ""}</span>
            {#if !c.locked}
              <button type="button" class="link" onclick={() => (editing = { name: c.name, mode: "rename", value: c.name })}>Rename</button>
              <button type="button" class="link" onclick={() => (editing = { name: c.name, mode: "merge", value: "" })}>Merge</button>
              <button type="button" class="link" onclick={() => act(() => setCategoryHidden(c.name, !c.hidden, invoke))}>{c.hidden ? "Show" : "Hide"}</button>
              <input class="group" value={c.group ?? ""} aria-label={`Group for ${c.name}`} placeholder="Group" list="cat-groups" onchange={(e) => act(() => setCategoryGroup(c.name, (e.currentTarget as HTMLInputElement).value.trim() || null, invoke))} />
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  {/each}
  {#if note}<p class="note" role="status">{note}</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</section>

<style>
  .cats { margin: 12px 0 20px; }
  .add { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 8px; }
  ul { list-style: none; padding: 0; margin: 0 0 10px; }
  li { display: flex; gap: 8px; align-items: center; padding: 4px 0; border-bottom: 1px solid var(--line, #eee); font-size: 13px; }
  li.hidden .name { color: var(--muted); }
  .meta { color: var(--muted); font-size: 12px; margin-right: auto; }
  .group { width: 110px; }
  .link { background: none; border: 0; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
  .ask { border: 1px solid var(--line, #ddd); border-radius: 8px; padding: 10px; margin: 8px 0; }
  h3 { font-size: 13px; margin: 10px 0 4px; color: var(--muted); }
</style>
