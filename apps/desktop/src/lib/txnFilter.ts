import type { SideFilter, TxnRow } from "./api";

/** Lines whose payee, memo, note, tag, category, account or amount contain every word typed.
 * A parent category's name finds the lines in its subcategories too. */
export function filterTxns(rows: TxnRow[], query: string, parents: Record<string, string> = {}): TxnRow[] {
  const all = query.toLowerCase().split(/\s+/).filter(Boolean);
  // "-word" leaves out lines that have the word.
  const without = all.filter((w) => w.length > 1 && w.startsWith("-")).map((w) => w.slice(1));
  const words = all.filter((w) => !(w.length > 1 && w.startsWith("-")));
  if (words.length === 0 && without.length === 0) return rows;
  return rows.filter((r) => {
    const hay = [r.payee, r.merchant ?? "", r.memo, r.category ?? "", parents[r.category ?? ""] ?? "", ...(r.splits ?? []).flatMap((p) => [p.category, parents[p.category] ?? ""]), r.account, r.note ?? "", (r.tags ?? []).join(" "), (Math.abs(r.amountCents) / 100).toFixed(2), r.day].join(" ").toLowerCase();
    return words.every((w) => hay.includes(w)) && !without.some((w) => hay.includes(w));
  });
}

/** Money in, money out and the net of the lines shown. */
export function sumTxns(rows: TxnRow[]): { inCents: number; outCents: number; netCents: number } {
  let inCents = 0;
  let outCents = 0;
  for (const r of rows) {
    if (r.hidden) continue;
    if (r.amountCents >= 0) inCents += r.amountCents;
    else outCents += -r.amountCents;
  }
  return { inCents, outCents, netCents: inCents - outCents };
}

export type Lane = { category: string | null; rows: TxnRow[]; totalCents: number };

/** Groups lines into board lanes: uncategorised first, then categories by size of spend. */
export function groupByCategory(rows: TxnRow[]): Lane[] {
  const lanes = new Map<string | null, Lane>();
  for (const r of rows) {
    const key = r.category ?? null;
    const lane = lanes.get(key) ?? { category: key, rows: [], totalCents: 0 };
    lane.rows.push(r);
    lane.totalCents += r.amountCents;
    lanes.set(key, lane);
  }
  return [...lanes.values()].sort((a, b) => (a.category === null ? -1 : b.category === null ? 1 : Math.abs(b.totalCents) - Math.abs(a.totalCents)));
}

/** Lines on one side; "all" keeps every line. A line without a side counts as Personal. */
export function filterBySide(rows: TxnRow[], side: SideFilter): TxnRow[] {
  if (side === "all") return rows;
  return rows.filter((r) => (r.side ?? "personal") === side);
}

/** Lines from the accounts in one group; null keeps every line. */
export function filterByAccounts(rows: TxnRow[], accounts: string[] | null): TxnRow[] {
  if (accounts === null) return rows;
  const set = new Set(accounts);
  return rows.filter((r) => set.has(r.account));
}

/** Group name to its account names, from the account list. */
export function accountGroups(accounts: { name: string; group?: string | null }[]): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const a of accounts) {
    if (!a.group) continue;
    out.set(a.group, [...(out.get(a.group) ?? []), a.name]);
  }
  return new Map([...out.entries()].sort(([a], [b]) => a.localeCompare(b)));
}
