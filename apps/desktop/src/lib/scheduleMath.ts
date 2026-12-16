import type { ChangeRow } from "./api";
import { formatCents } from "./money";

/** How an amount moves over time: yearly growth above inflation, an optional limit, and steps. */
export interface Schedule {
  growthBp?: number;
  limitCents?: number;
  changes?: ChangeRow[];
}

/**
 * The amount in each year from `first` to `last`, the same way the engine works it out
 * (fin_plan::schedule): growth from the second year, stopped by the limit; then each change in
 * its year sets the amount, steps it by a percentage, and changes the growth from the next year.
 */
export function scheduleAmounts(baseCents: number, s: Schedule, first: number, last: number): { year: number; cents: number }[] {
  const out: { year: number; cents: number }[] = [];
  if (last < first) return out;
  const changes = [...(s.changes ?? [])].sort((a, b) => a.year - b.year);
  let amount = baseCents;
  let growth = (s.growthBp ?? 0) / 10_000;
  let next = 0;
  for (let year = first; year <= last; year++) {
    if (year > first) {
      const grown = amount * (1 + growth);
      const l = s.limitCents;
      if (l == null) amount = grown;
      else if (growth > 0 && amount <= l) amount = Math.min(grown, l);
      else if (growth < 0 && amount >= l) amount = Math.max(grown, l);
    }
    while (next < changes.length && changes[next].year <= year) {
      const c = changes[next];
      if (c.setCents != null) amount = c.setCents;
      if (c.stepBp != null) amount *= 1 + c.stepBp / 10_000;
      if (c.growthBp != null) growth = c.growthBp / 10_000;
      next++;
    }
    amount = Math.max(0, amount);
    out.push({ year, cents: Math.round(amount) });
  }
  return out;
}

/** Whether the amount never changes. */
export function isFlat(s: Schedule): boolean {
  return !s.growthBp && !(s.changes?.length);
}

const pct = (bp: number) => `${Number((bp / 100).toFixed(2))}%`;

/** One line describing the schedule, for the closed editor. */
export function describeSchedule(s: Schedule): string {
  const parts: string[] = [];
  const g = s.growthBp ?? 0;
  parts.push(g === 0 ? "Keeps pace with inflation" : g > 0 ? `Grows ${pct(g)} a year above inflation` : `Falls ${pct(-g)} a year behind inflation`);
  if (g !== 0 && s.limitCents != null) parts.push(`${g > 0 ? "up to" : "down to"} ${formatCents(s.limitCents, { whole: true })}`);
  const n = s.changes?.length ?? 0;
  if (n > 0) parts.push(n === 1 ? `1 change (${s.changes![0].year})` : `${n} changes`);
  return parts.join(", ");
}

/** What one change does, in words. */
export function describeChange(c: ChangeRow): string {
  const parts: string[] = [];
  if (c.setCents != null) parts.push(`becomes ${formatCents(c.setCents, { whole: true })} a year`);
  if (c.stepBp != null) parts.push(c.stepBp >= 0 ? `rises ${pct(c.stepBp)}` : `drops ${pct(-c.stepBp)}`);
  if (c.growthBp != null) parts.push(c.growthBp === 0 ? "then keeps pace with inflation" : c.growthBp > 0 ? `then grows ${pct(c.growthBp)} a year` : `then falls ${pct(-c.growthBp)} a year`);
  return `${c.year}: ${parts.join(", ")}`;
}

/** A percentage typed by a person ("2", "-3.5", "+10%") as hundredths of a percent, or null when empty. */
export function parsePercent(text: string, label: string, min: number, max: number): number | null {
  const t = text.trim().replace(/%$/, "").replace(/^\+/, "");
  if (t === "") return null;
  const n = Number(t);
  if (!Number.isFinite(n) || n < min || n > max) throw new Error(`${label}: enter a percentage from ${min} to ${max}.`);
  return Math.round(n * 100);
}

/** Ready-made patterns so nobody has to work out the numbers. */
export const PRESETS: { id: string; label: string; forIncome: boolean; make: (thisYear: number, baseCents: number) => Schedule }[] = [
  { id: "flat", label: "Keeps pace with inflation", forIncome: true, make: () => ({}) },
  { id: "career", label: "Raises early in a career, then level", forIncome: true, make: (y) => ({ growthBp: 300, changes: [{ year: y + 10, growthBp: 50, note: "Mid-career" }] }) },
  { id: "steady", label: "1% a year above inflation", forIncome: true, make: () => ({ growthBp: 100 }) },
  { id: "kids", label: "Drops 15% when the kids leave home", forIncome: false, make: (y) => ({ changes: [{ year: y + 10, stepBp: -1500, note: "Kids leave home" }] }) },
  { id: "smile", label: "Spending slows by 1% a year in 20 years", forIncome: false, make: (y) => ({ changes: [{ year: y + 20, growthBp: -100, note: "Travel slows" }] }) },
];
