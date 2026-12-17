// Subcategories (two levels: parent > child) and rolling amounts up into parents.
// Each dollar is counted once: a child's amount is added to its parent, and grand totals sum
// top-level categories only.
import type { CategoryNode } from "./api";
import type { Grain } from "./grain";

export type Parents = Record<string, string>;

/** The category an amount rolls up into: its parent, or itself. */
export function topOf(category: string, parents: Parents): string {
  return parents[category] ?? category;
}

/** Totals with each child's amount added into its parent too. Children keep their own amounts. */
export function rollUp(totals: Record<string, number>, parents: Parents): Record<string, number> {
  const out: Record<string, number> = { ...totals };
  for (const [c, v] of Object.entries(totals)) {
    const p = parents[c];
    if (p) out[p] = (out[p] ?? 0) + v;
  }
  return out;
}

/** Totals by top-level category only: children folded into their parents. Sums to the same grand total. */
export function byTop(totals: Record<string, number>, parents: Parents): Record<string, number> {
  const out: Record<string, number> = {};
  for (const [c, v] of Object.entries(totals)) {
    const t = topOf(c, parents);
    out[t] = (out[t] ?? 0) + v;
  }
  return out;
}

/** A category and its subcategories: what a filter on `category` should match. */
export function withChildren(category: string, parents: Parents): string[] {
  return [category, ...Object.keys(parents).filter((c) => parents[c] === category).sort()];
}

/** Group a flat list of category names as parent > children, parents (and loose ones) sorted. */
export function treeOf(names: string[], parents: Parents): { name: string; children: string[] }[] {
  const all = new Set(names);
  for (const c of names) if (parents[c]) all.add(parents[c]);
  const tops = [...all].filter((n) => !parents[n] || !all.has(n)).sort((a, b) => a.localeCompare(b));
  return tops.map((name) => ({ name, children: [...all].filter((c) => parents[c] === name).sort((a, b) => a.localeCompare(b)) }));
}

/** How full a budget bar is (0..1) and whether it is over. No budget: no bar. */
export function barOf(n: Pick<CategoryNode, "cents" | "budgetCents">): { fill: number; over: boolean } | null {
  if (n.budgetCents == null || n.budgetCents <= 0) return null;
  return { fill: Math.min(1, Math.max(0, n.cents / n.budgetCents)), over: n.cents > n.budgetCents };
}

/** Move a YYYY-MM-DD day by `n` periods of `grain`. */
export function shiftDay(day: string, grain: Grain, n: number): string {
  const [y, m, d] = day.split("-").map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (grain === "week") dt.setUTCDate(dt.getUTCDate() + 7 * n);
  else {
    const months = grain === "month" ? n : grain === "quarter" ? 3 * n : 12 * n;
    dt.setUTCDate(1);
    dt.setUTCMonth(dt.getUTCMonth() + months);
  }
  return dt.toISOString().slice(0, 10);
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "Dec 2026", "Q4 2026", "2026" or "Week 51, 2026" for an engine period key. */
export function periodLabel(period: string): string {
  let m = /^(\d{4})-(\d{2})$/.exec(period);
  if (m) return `${MONTHS[Number(m[2]) - 1]} ${m[1]}`;
  m = /^(\d{4})-Q(\d)$/.exec(period);
  if (m) return `Q${m[2]} ${m[1]}`;
  m = /^(\d{4})-W(\d{2})$/.exec(period);
  if (m) return `Week ${Number(m[2])}, ${m[1]}`;
  return period;
}

// Phosphor icon and medallion hue for a category name.
const ICONS: [RegExp, string, number][] = [
  [/grocer/i, "basket", 140],
  [/dining|restaurant|eating|coffee/i, "fork-knife", 20],
  [/^food/i, "basket", 140],
  [/hous|rent|mortgage/i, "house-line", 35],
  [/^home/i, "house", 35],
  [/utilit|electric|water/i, "lightning", 45],
  [/phone|internet/i, "wifi-high", 200],
  [/gas|fuel/i, "gas-pump", 0],
  [/transport|car|auto|parking/i, "car", 0],
  [/insur/i, "shield-check", 230],
  [/subscri|stream/i, "television", 260],
  [/bill/i, "receipt", 260],
  [/travel|vacation/i, "airplane-tilt", 210],
  [/gift|christmas|holiday/i, "gift", 330],
  [/fun|entertain|hobb/i, "confetti", 300],
  [/shop|cloth/i, "shopping-bag", 300],
  [/health|medic|doctor|pharm/i, "first-aid", 350],
  [/fitness|gym/i, "barbell", 15],
  [/pet/i, "paw-print", 25],
  [/kid|child|school|educat/i, "graduation-cap", 220],
  [/tax/i, "bank", 250],
  [/salary|payroll|wage|paycheck/i, "money", 150],
  [/bonus/i, "star", 150],
  [/work|job|business/i, "briefcase", 150],
  [/interest|dividend|invest/i, "trend-up", 200],
  [/income/i, "coins", 150],
  [/transfer/i, "arrows-left-right", 40],
  [/giving|tith|charit|donat/i, "hand-heart", 330],
  [/book/i, "book-open", 30],
  [/uncategor/i, "question", 40],
];

/** A Phosphor icon and a hue for a category's medallion. */
export function iconOf(name: string): { icon: string; hue: number } {
  for (const [re, icon, hue] of ICONS) if (re.test(name)) return { icon, hue };
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return { icon: "tag", hue: h };
}

export interface TreeNode { name: string; children: string[] }

/** Where a dragged category lands: under `parent` (null = top level), just before `before` (null = last). */
export interface Drop { parent: string | null; before: string | null }

/** The tree after moving `name` to `drop`. Two levels: a category with subcategories stays top level. */
export function applyDrop(tree: TreeNode[], name: string, drop: Drop): TreeNode[] {
  const moving = tree.find((t) => t.name === name);
  if (moving && moving.children.length > 0 && drop.parent) return tree;
  if (drop.parent === name || drop.before === name) return tree;
  // Take it out wherever it is.
  let out: TreeNode[] = tree
    .filter((t) => t.name !== name)
    .map((t) => ({ name: t.name, children: t.children.filter((c) => c !== name) }));
  const kids = moving?.children ?? [];
  if (drop.parent === null) {
    const at = drop.before ? out.findIndex((t) => t.name === drop.before) : -1;
    const node = { name, children: kids };
    if (at < 0) out.push(node);
    else out.splice(at, 0, node);
  } else {
    if (!out.some((t) => t.name === drop.parent)) out.push({ name: drop.parent, children: [] });
    out = out.map((t) => {
      if (t.name !== drop.parent) return t;
      const c = [...t.children];
      const at = drop.before ? c.indexOf(drop.before) : -1;
      if (at < 0) c.push(name);
      else c.splice(at, 0, name);
      return { name: t.name, children: c };
    });
  }
  return out;
}

/** The tree as one list: each top-level category followed by its subcategories. */
export function flatOrder(tree: TreeNode[]): string[] {
  return tree.flatMap((t) => [t.name, ...t.children]);
}

/** Where a row was hit, as a drop: top or bottom third goes before or after it, the middle of a
 * top-level row goes inside it (as its last subcategory) when `name` can be a subcategory. */
export function dropAt(tree: TreeNode[], name: string, over: string, fraction: number): Drop | null {
  if (over === name) return null;
  const movingHasKids = (tree.find((t) => t.name === name)?.children.length ?? 0) > 0;
  const top = tree.find((t) => t.name === over);
  const parentOf = (c: string) => tree.find((t) => t.children.includes(c))?.name ?? null;
  const nextTop = (n: string) => tree[tree.findIndex((t) => t.name === n) + 1]?.name ?? null;
  if (top) {
    if (!movingHasKids && fraction > 0.3 && fraction < 0.7) return { parent: over, before: null };
    if (fraction <= 0.5) return { parent: null, before: over };
    // Below an open parent with subcategories: first child of it, unless this is a parent moving.
    if (top.children.length > 0 && !movingHasKids) return { parent: over, before: top.children[0] === name ? (top.children[1] ?? null) : top.children[0] };
    return { parent: null, before: nextTop(over) };
  }
  const p = parentOf(over);
  if (!p) return null;
  if (movingHasKids) return { parent: null, before: fraction <= 0.5 ? p : nextTop(p) };
  const sibs = tree.find((t) => t.name === p)!.children;
  const i = sibs.indexOf(over);
  return { parent: p, before: fraction <= 0.5 ? over : (sibs[i + 1] === name ? (sibs[i + 2] ?? null) : (sibs[i + 1] ?? null)) };
}

/** Keyboard moves: up/down among its siblings, right into the top-level category above it, left out to the top level. */
export function keyMove(tree: TreeNode[], name: string, key: "up" | "down" | "in" | "out"): Drop | null {
  const p = tree.find((t) => t.children.includes(name))?.name ?? null;
  const sibs = p ? tree.find((t) => t.name === p)!.children : tree.map((t) => t.name);
  const i = sibs.indexOf(name);
  if (key === "up") return i > 0 ? { parent: p, before: sibs[i - 1] } : null;
  if (key === "down") return i < sibs.length - 1 ? { parent: p, before: sibs[i + 2] ?? null } : null;
  if (key === "out") {
    if (!p) return null;
    const pi = tree.findIndex((t) => t.name === p);
    return { parent: null, before: tree[pi + 1]?.name ?? null };
  }
  if (p || (tree.find((t) => t.name === name)?.children.length ?? 0) > 0 || i === 0) return null;
  return { parent: sibs[i - 1], before: null };
}

/** Category rows folded into their top-level category (children added into parents), biggest first. */
export function rollRows<T extends { category: string; cents: number }>(rows: T[], parents: Parents): { category: string; cents: number }[] {
  const t: Record<string, number> = {};
  for (const r of rows) t[topOf(r.category, parents)] = (t[topOf(r.category, parents)] ?? 0) + r.cents;
  return Object.entries(t)
    .map(([category, cents]) => ({ category, cents }))
    .sort((a, b) => b.cents - a.cents || a.category.localeCompare(b.category));
}

/** The rows that make up one parent: its own lines and each subcategory, biggest first. */
export function partsOf<T extends { category: string; cents: number }>(rows: T[], parents: Parents, parent: string): T[] {
  return rows.filter((r) => topOf(r.category, parents) === parent).sort((a, b) => b.cents - a.cents);
}

/** Fetch subcategory -> parent links; an older engine without them means no parents. */
export async function loadParents(fetch: () => Promise<Parents>): Promise<Parents> {
  try {
    const p = await fetch();
    return p && typeof p === "object" && !Array.isArray(p) ? p : {};
  } catch {
    return {};
  }
}

/** Rows that each count once: a subcategory row is left out when its parent has a row too (the parent covers it). */
export function onceEach<T extends { category: string }>(rows: T[], parents: Parents): T[] {
  const have = new Set(rows.map((r) => r.category));
  return rows.filter((r) => !(parents[r.category] && have.has(parents[r.category])));
}

/** Parents first, each followed by its subcategories, keeping the given order within each level. */
export function nestRows<T extends { category: string }>(rows: T[], parents: Parents): (T & { depth: 0 | 1 })[] {
  const have = new Set(rows.map((r) => r.category));
  const out: (T & { depth: 0 | 1 })[] = [];
  for (const r of rows) {
    if (parents[r.category] && have.has(parents[r.category])) continue;
    out.push({ ...r, depth: 0 });
    for (const c of rows) if (parents[c.category] === r.category) out.push({ ...c, depth: 1 });
  }
  return out;
}
