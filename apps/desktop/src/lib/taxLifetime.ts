// Lifetime totals by federal bracket: how much of a whole plan's income lands at each rate,
// the tax it costs, and in how many years the bracket is reached.
import type { YearByRate } from "./api";

export interface LifetimeBracket {
  rate: number;
  incomeCents: number;
  taxCents: number;
  /** Share of all income over the plan. */
  share: number;
  /** Years in which some income reached this rate. */
  years: number;
}

export interface Lifetime {
  incomeCents: number;
  taxCents: number;
  /** Lifetime tax over lifetime income. */
  averageRate: number;
  brackets: LifetimeBracket[];
}

export function lifetimeByRate(rows: YearByRate[]): Lifetime {
  const by = new Map<number, LifetimeBracket>();
  let income = 0;
  for (const r of rows) {
    for (const s of r.slices) {
      const b = by.get(s.rate) ?? { rate: s.rate, incomeCents: 0, taxCents: 0, share: 0, years: 0 };
      b.incomeCents += s.cents;
      b.taxCents += Math.round(s.cents * s.rate);
      if (s.cents > 0) b.years += 1;
      by.set(s.rate, b);
      income += s.cents;
    }
  }
  const tax = rows.reduce((n, r) => n + r.taxCents, 0);
  const brackets = [...by.values()].filter((b) => b.incomeCents > 0).sort((a, b) => a.rate - b.rate);
  for (const b of brackets) b.share = income ? b.incomeCents / income : 0;
  return { incomeCents: income, taxCents: tax, averageRate: income ? tax / income : 0, brackets };
}
