// Small helpers the guided setup steps share.
import type { Recurring } from "../api";

const iso = (d: Date) => d.toISOString().slice(0, 10);
/** The last 12 months, up to today, as from/to days. */
export function lastYear(today = new Date()): [string, string] {
  const from = new Date(today);
  from.setFullYear(from.getFullYear() - 1);
  return [iso(from), iso(today)];
}
/** Regular money in that is pay: into checking or savings, and not marked "not pay". */
export const payRows = (r: Recurring[]) => r.filter((x) => (x.pay === undefined ? x.typicalCents > 0 : x.pay)).sort((a, b) => b.yearlyCents - a.yearlyCents);
/** Money in on a schedule into checking or savings that the person said is not pay. */
export const notPayRows = (r: Recurring[]) => r.filter((x) => x.pay === false && x.typicalCents > 0 && ["checking", "savings", "other", ""].includes(x.accountKind ?? ""));
/** Money out on a schedule that isn't a transfer: bills and subscriptions. */
export const billRows = (r: Recurring[]) => r.filter((x) => x.typicalCents < 0 && x.category !== "Transfer").sort((a, b) => a.yearlyCents - b.yearlyCents);
/** Money moved between your own accounts on a schedule: saving, investing, card payments. */
export const transferRows = (r: Recurring[]) => r.filter((x) => x.typicalCents < 0 && x.category === "Transfer").sort((a, b) => a.yearlyCents - b.yearlyCents);
/** A yearly total as a month. */
export const perMonth = (yearlyCents: number) => Math.round(Math.abs(yearlyCents) / 12);
/** "Monthly", "Every 2 weeks"... from the cadence the app reports. */
export function cadenceLabel(c: string): string {
  const k = c.toLowerCase();
  const map: Record<string, string> = { weekly: "Every week", biweekly: "Every 2 weeks", semimonthly: "Twice a month", monthly: "Every month", quarterly: "Every 3 months", yearly: "Every year", annual: "Every year" };
  return map[k] ?? c.charAt(0).toUpperCase() + c.slice(1);
}

/** "ACME CORP PAYROLL" reads as "Acme Corp payroll"; names already in mixed case stay as they are. */
export function niceName(s: string): string {
  if (s !== s.toUpperCase() || !/[A-Z]/.test(s)) return s;
  const small = new Set(["payroll", "payment", "deposit", "transfer", "from", "to", "and", "of"]);
  return s
    .split(/\s+/)
    .map((W, i) => {
      // Short words and ones with & or digits are likely initials (PG&E, IRS, 401K): keep them.
      if (W.length <= 3 && !small.has(W.toLowerCase())) return W;
      if (/[&0-9]/.test(W)) return W;
      const w = W.toLowerCase();
      return i > 0 && small.has(w) ? w : w.charAt(0).toUpperCase() + w.slice(1);
    })
    .join(" ");
}

/** "The 1st", "The 22nd": the day of the month a monthly bill comes, from when it's next due. */
export function dayOfMonth(day: string): string {
  const d = Number(day.slice(8, 10));
  if (!d) return "";
  const suffix = d % 10 === 1 && d !== 11 ? "st" : d % 10 === 2 && d !== 12 ? "nd" : d % 10 === 3 && d !== 13 ? "rd" : "th";
  return `The ${d}${suffix}`;
}
/** When a bill comes: the day of the month for monthly ones, else how often. */
export const whenLabel = (r: Recurring) => (r.cadence.toLowerCase() === "monthly" ? dayOfMonth(r.nextExpected || r.lastSeen) || cadenceLabel(r.cadence) : cadenceLabel(r.cadence));

/** A transfer that pays off a card rather than saving. */
export const isCardPayment = (r: Recurring) => /\b(amex|american express|card|visa|mastercard|discover|capital one|citi|payment)\b/i.test(r.payee);

export interface SpendGroup {
  category: string;
  merchants: string;
  count: number;
  monthlyCents: number;
}
/** Spending lines grouped by category, biggest first, with the merchants that make each one up. */
export function spendGroups(lines: { payee: string; amountCents: number; category: string | null }[], months = 12): SpendGroup[] {
  const m = new Map<string, { count: number; cents: number; payees: Map<string, number> }>();
  for (const l of lines) {
    if (!l.category) continue;
    const g = m.get(l.category) ?? { count: 0, cents: 0, payees: new Map() };
    g.count += 1;
    g.cents += -l.amountCents;
    const p = niceName(l.payee);
    g.payees.set(p, (g.payees.get(p) ?? 0) - l.amountCents);
    m.set(l.category, g);
  }
  return [...m.entries()]
    .map(([category, g]) => {
      const names = [...g.payees.entries()].sort((a, b) => b[1] - a[1]).map(([n]) => n);
      const shown = names.slice(0, 3);
      const rest = names.length - shown.length;
      const merchants = rest > 0 ? `${shown.join(", ")} and ${rest} more` : shown.length > 1 ? `${shown.slice(0, -1).join(", ")} and ${shown[shown.length - 1]}` : (shown[0] ?? "");
      return { category, merchants, count: g.count, monthlyCents: Math.round(g.cents / months) };
    })
    .sort((a, b) => b.monthlyCents - a.monthlyCents);
}
