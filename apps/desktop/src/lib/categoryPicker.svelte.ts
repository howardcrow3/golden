/** The categories every category picker shows (kind, parent, hidden, in the person's order),
 *  loaded once and shared, reloaded when categories change anywhere. */
import { addCategory, categoryChoices, categoryList, type CategoryInfo, type Invoke } from "./api";
import { revision } from "./dataChanges.svelte";
import type { NewCategory, PickerItem } from "../turtlebox/tb-category-picker.js";

/** Where recent picks are kept (one list for the whole app). */
export const RECENT_KEY = "golden.categoryPicker.recent";

const store = $state<{ items: PickerItem[]; rev: number }>({ items: [], rev: -1 });
let loading: Promise<void> | null = null;

/** Merge the category list with the ordered names; names it doesn't know are spending. */
export function toItems(list: CategoryInfo[], order: string[]): PickerItem[] {
  const byName = new Map(list.map((c) => [c.name, c]));
  const names = [...order, ...list.map((c) => c.name).filter((n) => !order.includes(n))];
  const seen = new Set<string>();
  const out: PickerItem[] = [];
  for (const n of names) {
    if (!n || seen.has(n)) continue;
    seen.add(n);
    const c = byName.get(n);
    out.push({ name: n, kind: c?.kind ?? "expense", parent: c?.parent ?? c?.group ?? null, hidden: c?.hidden ?? false });
  }
  return out;
}

/** The shared items, loading (or reloading after a change) in the background. Read it inside an
 *  effect or template so the picker updates when the load lands. */
export function pickerItems(invoke?: Invoke): PickerItem[] {
  const rev = revision("categories");
  if (store.rev !== rev && !loading) {
    loading = Promise.all([categoryList(invoke), categoryChoices(invoke)])
      .then(([list, order]) => {
        store.items = toItems(Array.isArray(list) ? list : [], Array.isArray(order) ? order : []);
      })
      .catch(() => {})
      .finally(() => {
        store.rev = rev;
        loading = null;
      });
  }
  return store.items;
}

/** Make a category from the picker's "Create …" row. */
export async function createCategory(c: NewCategory, invoke?: Invoke): Promise<void> {
  await addCategory(c.name, c.kind, c.parent, invoke);
  store.items = [...store.items.filter((i) => i.name !== c.name), { name: c.name, kind: c.kind, parent: c.parent, hidden: false }];
}

/** Forget the cache (tests). */
export function resetPickerItems(): void {
  store.items = [];
  store.rev = -1;
  loading = null;
}
