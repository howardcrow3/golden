<script lang="ts">
  // Golden's category picker: the shared TbCategoryPicker fed with Golden's categories (kinds,
  // parents, hidden ones, the person's order), with recent picks and "Create …" wired to
  // add_category. Use it everywhere a category is chosen.
  import TbCategoryPicker from "../turtlebox/TbCategoryPicker.svelte";
  import type { Invoke } from "./api";
  import { createCategory, pickerItems, RECENT_KEY } from "./categoryPicker.svelte";
  import type { PickerItem } from "../turtlebox/tb-category-picker.js";

  let {
    value = "",
    onpick,
    invoke,
    names = [],
    amountCents = 0,
    label = "Category",
    placeholder = "Choose…",
    variant = "field",
    allowCreate = true,
    allowClear = false,
    only,
    exclude = [],
    disabled = false,
    suggested = false,
    testid = "category-picker",
  }: {
    value?: string | null;
    onpick: (name: string) => void;
    invoke?: Invoke;
    /** Extra names to offer (from the screen's own list), shown as spending unless known. */
    names?: string[];
    /** The line's amount: money in lists Income first, money out lists Spending first. */
    amountCents?: number;
    label?: string;
    placeholder?: string;
    variant?: "field" | "cell";
    allowCreate?: boolean;
    allowClear?: boolean;
    /** Only these kinds (a budget picks spending, an income plan picks income). */
    only?: ("income" | "expense" | "transfer")[];
    /** Names to leave out (merging a category into itself). */
    exclude?: string[];
    disabled?: boolean;
    /** `value` is Golden's guess: shown as chosen with a "Suggested" tag until confirmed. */
    suggested?: boolean;
    testid?: string;
  } = $props();

  let items = $derived.by((): PickerItem[] => {
    const base = pickerItems(invoke);
    const known = new Set(base.map((i) => i.name));
    const extra = names.filter((n) => n && !known.has(n)).map((n): PickerItem => ({ name: n, kind: "expense", parent: null }));
    return [...base, ...extra].filter((i) => (!only || only.includes(i.kind)) && !exclude.includes(i.name));
  });
</script>

<TbCategoryPicker
  value={value ?? ""}
  {items}
  sign={Math.sign(amountCents)}
  {label}
  {placeholder}
  {variant}
  {allowCreate}
  {allowClear}
  {disabled}
  {suggested}
  {testid}
  recentKey={RECENT_KEY}
  {onpick}
  oncreate={(c) => createCategory(c, invoke)}
/>
