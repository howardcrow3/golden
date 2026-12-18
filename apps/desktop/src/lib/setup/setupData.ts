// Small helpers the guided setup steps share.
import type { Recurring } from "../api";

const iso = (d: Date) => d.toISOString().slice(0, 10);
/** The last 12 months, up to today, as from/to days. */
export function lastYear(today = new Date()): [string, string] {
  const from = new Date(today);
  from.setFullYear(from.getFullYear() - 1);
  return [iso(from), iso(today)];
}
/** Money in on a schedule: paychecks and the like. */
export const payRows = (r: Recurring[]) => r.filter((x) => x.typicalCents > 0).sort((a, b) => b.yearlyCents - a.yearlyCents);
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
