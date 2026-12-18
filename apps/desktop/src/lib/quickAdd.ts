// The blank row at the top of Transactions (docs/DATA-ENTRY.md in turtlebox-ui): what it
// suggests as you type a payee, and how it reads what you typed.
import type { TxnRow } from "./api";

export interface PayeeSuggestion {
  payee: string;
  /** The category this payee is filed under most often, if any. */
  category: string | null;
  /** The usual amount (median), signed as it usually is: negative for money out. */
  typicalCents: number;
  /** How many lines in the list are from this payee. */
  count: number;
}

const name = (r: TxnRow) => (r.merchant ?? r.payee ?? "").trim();

function median(xs: number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : Math.round((s[m - 1] + s[m]) / 2);
}

/** Payees from the list that match what was typed: names starting with it first, then names
 *  containing it, each by how often they appear. Nothing until something is typed. */
export function payeeSuggestions(rows: TxnRow[], typed: string, limit = 4): PayeeSuggestion[] {
  const q = typed.trim().toLowerCase();
  if (!q) return [];
  const by = new Map<string, TxnRow[]>();
  for (const r of rows) {
    const n = name(r);
    if (!n || !n.toLowerCase().includes(q)) continue;
    const k = n.toLowerCase();
    (by.get(k) ?? by.set(k, []).get(k)!).push(r);
  }
  const out = [...by.values()].map((rs) => {
    const cats = new Map<string, number>();
    for (const r of rs) if (r.category) cats.set(r.category, (cats.get(r.category) ?? 0) + 1);
    const category = [...cats.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0]?.[0] ?? null;
    const outs = rs.filter((r) => r.amountCents < 0).length;
    const sign = outs * 2 >= rs.length ? -1 : 1;
    const typicalCents = sign * median(rs.map((r) => Math.abs(r.amountCents)));
    return { payee: name(rs[0]), category, typicalCents, count: rs.length };
  });
  const starts = (s: PayeeSuggestion) => (s.payee.toLowerCase().startsWith(q) ? 0 : 1);
  return out
    .sort((a, b) => starts(a) - starts(b) || b.count - a.count || a.payee.localeCompare(b.payee))
    .slice(0, limit);
}

/** What was typed in the amount cell, in cents. Plain numbers are money out (negative), a
 *  leading + is money in. "$1,234.5" works. Null when it isn't an amount, or is zero. */
export function parseAmount(typed: string): number | null {
  const t = typed.replace(/[$,\s]/g, "");
  const m = /^([+-]?)(\d+(?:\.\d{0,2})?|\.\d{1,2})$/.exec(t);
  if (!m) return null;
  const cents = Math.round(parseFloat(m[2]) * 100);
  if (!cents) return null;
  return m[1] === "+" ? cents : -cents;
}

/** The amount shown back in the cell: "−38.00" for money out, "+38.00" for money in. */
export function amountText(cents: number): string {
  const v = (Math.abs(cents) / 100).toFixed(2);
  return cents < 0 ? `-${v}` : `+${v}`;
}

/** The blank row can add a line once it has a payee, an amount and an account. */
export function canAdd(d: { payee: string; amount: string; account: number | null }): boolean {
  return !!d.payee.trim() && parseAmount(d.amount) !== null && d.account !== null;
}

const LAST = "golden.lastAccount";
/** The account the last hand-entered line went to, so the next one defaults to it. */
export function lastAccount(ids: number[]): number | null {
  let saved: number | null = null;
  try {
    const v = Number(localStorage.getItem(LAST));
    if (Number.isFinite(v) && v > 0) saved = v;
  } catch {
    /* no storage: fall through */
  }
  if (saved !== null && ids.includes(saved)) return saved;
  return ids[0] ?? null;
}
export function rememberAccount(id: number) {
  try {
    localStorage.setItem(LAST, String(id));
  } catch {
    /* no storage */
  }
}
