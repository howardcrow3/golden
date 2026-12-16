import type { ReplacementRow } from "./api";

/** Ready-made items; mirrors fin_plan::recurring::PRESETS (typical 2026 mid-range prices). */
export const REPLACEMENT_PRESETS: { key: string; label: string; cents: number; everyYears: number }[] = [
  { key: "car", label: "Replace the car", cents: 3_500_000, everyYears: 8 },
  { key: "roof", label: "New roof", cents: 1_500_000, everyYears: 20 },
  { key: "hvac", label: "Heating and cooling system", cents: 1_200_000, everyYears: 15 },
  { key: "appliances", label: "Kitchen and laundry appliances", cents: 600_000, everyYears: 10 },
  { key: "tech", label: "Phones and computers", cents: 300_000, everyYears: 4 },
];

/** The year of the next purchase: the saved one, or one cycle from now. */
export function nextYear(r: ReplacementRow, thisYear: number): number {
  let y = r.firstYear ?? thisYear + r.everyYears;
  if (y < thisYear && r.everyYears > 0) y += Math.ceil((thisYear - y) / r.everyYears) * r.everyYears;
  return y;
}

/**
 * Each purchase until the plan ends (the first person at 95) or the item's end age, priced in
 * today's dollars with any growth above inflation. Mirrors fin_plan::recurring.
 */
export function occurrences(r: ReplacementRow, thisYear: number, firstBirthYear: number): { year: number; cents: number }[] {
  if (r.off || r.everyYears < 1 || r.cents <= 0) return [];
  const planEnd = firstBirthYear + 95;
  const end = r.endAge != null ? Math.min(planEnd, firstBirthYear + r.endAge) : planEnd;
  const g = (r.growthBp ?? 0) / 10_000;
  const out: { year: number; cents: number }[] = [];
  for (let y = nextYear(r, thisYear); y <= end; y += r.everyYears) {
    out.push({ year: y, cents: Math.round(r.cents * Math.pow(1 + g, y - thisYear)) });
  }
  return out;
}

/** "every year", "every 8 years". */
export function everyText(n: number): string {
  return n === 1 ? "every year" : `every ${n} years`;
}
