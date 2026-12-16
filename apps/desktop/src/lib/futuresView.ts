// Pure helpers for the Simulated futures screen.
import type { SimulatedFutures } from "./api";

/** The group a future (by position) belongs to, or -1. */
export function groupOf(v: SimulatedFutures, pos: number): number {
  return v.groups.findIndex((g) => g.members.includes(pos));
}

/** Bar heights from 0 to `h` for counts, tallest bar full height. */
export function barHeights(counts: number[], h: number): number[] {
  const top = Math.max(1, ...counts);
  return counts.map((c) => (c === 0 ? 0 : Math.max(2, (c / top) * h)));
}

/** An SVG polyline for values across a w×h box, with zero at the bottom and a shared `max`. */
export function sparkPoints(values: number[], w: number, h: number, max?: number): string {
  if (values.length === 0) return "";
  const top = Math.max(1, max ?? Math.max(...values));
  const step = values.length > 1 ? w / (values.length - 1) : 0;
  return values
    .map((v, i) => {
      const y = h - (Math.max(0, v) / top) * h;
      return `${(i * step).toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** "Ran out at 84" or "Ends with $1.2M". */
export function outcome(depletedAge: number | null, finalLabel: string): string {
  return depletedAge !== null ? `Ran out at ${depletedAge}` : `Ends with ${finalLabel}`;
}

/** "Worst", "Median", "Best", or "Top 30%"-style words for a percentile. */
export function rankWords(p: number): string {
  if (p <= 0) return "Worst";
  if (p >= 100) return "Best";
  if (Math.abs(p - 50) < 0.5) return "Median";
  return p < 50 ? `Bottom ${Math.max(1, Math.round(p))}%` : `Top ${Math.max(1, Math.round(100 - p))}%`;
}

/** Parse a runs box: a whole number, or null for the default. */
export function parseRuns(s: string): number | null {
  const t = s.trim();
  if (t === "") return null;
  const n = Number(t.replace(/,/g, ""));
  return Number.isInteger(n) && n > 0 ? n : NaN;
}

/** "$1.2M", "$450K", "$900": short money for tight spots. */
export function shortMoney(cents: number): string {
  const d = cents / 100;
  const a = Math.abs(d);
  const sign = d < 0 ? "-" : "";
  if (a >= 1_000_000) return `${sign}$${(a / 1_000_000).toFixed(1)}M`;
  if (a >= 1_000) return `${sign}$${Math.round(a / 1_000)}K`;
  return `${sign}$${Math.round(a)}`;
}
