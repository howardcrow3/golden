// Types for js/tb-category-picker.js (docs/CATEGORY-PICKER.md).

export type CategoryKind = 'income' | 'transfer' | 'expense';

export interface PickerItem {
  name: string;
  kind: CategoryKind;
  /** Its parent category, for a subcategory. Two levels at most. */
  parent?: string | null;
  /** Left out of the list unless it is the current value. */
  hidden?: boolean;
}

export interface NewCategory {
  name: string;
  kind: CategoryKind;
  parent: string | null;
}

export type PickerRow =
  | { type: 'head'; key: string; title: string }
  | { type: 'option'; key: string; name: string; kind: CategoryKind; parent: string | null; depth: 0 | 1; isParent: boolean; score: number }
  | { type: 'create'; key: string; name: string; kind: CategoryKind; parent: string | null; title: string };

export interface PickerNode {
  name: string;
  kind: CategoryKind;
  parent: string | null;
  children: PickerNode[];
}

export type Titles = Partial<Record<CategoryKind | 'recent', string>>;

export const KIND_TITLES: Record<CategoryKind, string>;
export function sectionOrder(sign?: number): CategoryKind[];
export function kindForSign(sign?: number): CategoryKind;
export function fold(s: string): string;
export function matchScore(name: string, query: string): number;
export function buildTree(items: PickerItem[], keep?: string): Record<CategoryKind, PickerNode[]>;
export function pushRecent(list: string[], name: string, max?: number): string[];
export function loadRecents(key: string, storage?: Pick<Storage, 'getItem'>): string[];
export function saveRecents(key: string, list: string[], storage?: Pick<Storage, 'setItem'>): void;
export function parseCreate(query: string, items: PickerItem[], sign?: number): NewCategory | null;
export function pickerRows(opts: {
  items?: PickerItem[];
  query?: string;
  sign?: number;
  recents?: string[];
  value?: string;
  titles?: Titles;
  allowCreate?: boolean;
  maxRecent?: number;
}): { rows: PickerRow[]; active: number };
export function moveActive(rows: PickerRow[], i: number, delta: number): number;
export function edgeActive(rows: PickerRow[], last?: boolean): number;
export function pathText(name: string, items: PickerItem[]): string;
