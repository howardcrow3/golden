// Shapes for the Pay down chart: stacked balance areas over time, and principal vs interest
// per year. Pure functions so they can be tested without drawing.
import type { PayDownPoint } from "./api";

/** One colour per debt: warm reds and ambers first (cards), then cooler teal and violet (loans). */
export const COLORS = ["#d0674f", "#e09a4a", "#4aa3b5", "#8a76cf", "#3f9b6b", "#d65a8a", "#c9a227", "#6b8fd6"];

/** At most `max` points, always keeping the first and last. */
export function thin(points: PayDownPoint[], max = 120): PayDownPoint[] {
  if (points.length <= max) return points;
  const step = Math.ceil((points.length - 1) / (max - 1));
  const out = points.filter((_, i) => i % step === 0);
  if (out[out.length - 1] !== points[points.length - 1]) out.push(points[points.length - 1]);
  return out;
}

/** The largest total owed in any month. */
export function highest(points: PayDownPoint[]): number {
  return Math.max(1, ...points.map((p) => p.balances.reduce((a, b) => a + b, 0)));
}

/** SVG paths for each debt's band, stacked bottom up, in a w×h box. */
export function stackedAreas(points: PayDownPoint[], w: number, h: number, scaleTop?: number): { paths: string[]; lines: string[]; top: number } {
  const n = points[0]?.balances.length ?? 0;
  const top = scaleTop ?? highest(points);
  const x = (i: number) => (points.length < 2 ? 0 : (i / (points.length - 1)) * w);
  const y = (v: number) => h - (v / top) * h;
  const paths: string[] = [];
  const lines: string[] = [];
  for (let d = 0; d < n; d++) {
    const lo = points.map((p) => p.balances.slice(0, d).reduce((a, b) => a + b, 0));
    const hi = points.map((p, i) => lo[i] + p.balances[d]);
    const upper = hi.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
    const lower = lo.map((v, i) => `L${x(i).toFixed(1)},${y(v).toFixed(1)}`).reverse().join("");
    paths.push(`${upper}${lower}Z`);
    lines.push(upper);
  }
  return { paths, lines, top };
}

/** Principal and interest paid per calendar year. */
export function perYear(points: PayDownPoint[]): { year: string; principal: number; interest: number }[] {
  const by = new Map<string, { principal: number; interest: number }>();
  for (const p of points.slice(1)) {
    const y = p.month.slice(0, 4);
    const v = by.get(y) ?? { principal: 0, interest: 0 };
    v.principal += p.principalCents;
    v.interest += p.interestCents;
    by.set(y, v);
  }
  return [...by.entries()].map(([year, v]) => ({ year, ...v }));
}

/** A rounded axis top and its ticks (4 steps). */
export function ticks(top: number): number[] {
  const raw = top / 4;
  const mag = 10 ** Math.floor(Math.log10(Math.max(1, raw)));
  const step = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
  return [0, 1, 2, 3, 4].map((i) => i * step);
}
