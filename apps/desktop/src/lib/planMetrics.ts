// A few health numbers for the plan, each rated good, watch or act, so the person sees at a
// glance where the plan is strong and where it needs work.
import type { Household, QuickPlanResult } from "./api";

export type Rating = "good" | "watch" | "act";
export interface Metric { key: string; label: string; value: string; rating: Rating; why: string }

const pct = (x: number) => `${Math.round(x * 1000) / 10}%`;

export function planMetrics(h: Household, r: QuickPlanResult, thisYear: number): Metric[] {
  const out: Metric[] = [];
  const s = r.successRate;
  out.push({
    key: "success",
    label: "Chance the money lasts",
    value: `${Math.round(s * 100)}%`,
    rating: s >= 0.8 ? "good" : s >= 0.6 ? "watch" : "act",
    why: "Across the simulated futures. 80% or more leaves room for bad markets.",
  });

  const jobs = h.streams.filter((x) => !x.kind && x.annualCents > 0 && (x.endYear ?? thisYear) >= thisYear && (x.startYear ?? thisYear) <= thisYear);
  const pay = jobs.reduce((n, x) => n + x.annualCents, 0);
  if (pay > 0) {
    const saved = jobs.reduce((n, x) => n + x.contributionCents + (x.employerMatchCents ?? 0) + (x.hsaCents ?? 0), 0);
    const rate = saved / pay;
    out.push({
      key: "savings",
      label: "Savings rate",
      value: pct(rate),
      rating: rate >= 0.15 ? "good" : rate >= 0.1 ? "watch" : "act",
      why: "401(k), employer match and HSA as a share of pay. 15% is a common target.",
    });
  }

  const born = h.people.map((p) => Number(/^(\d{4})/.exec(p.birthDate)?.[1])).filter((y) => y > 1900);
  const retireYears = h.people
    .map((p, i) => (born[i] ? born[i] + p.retireAge : NaN))
    .filter((y) => Number.isFinite(y));
  const retireYear = retireYears.length ? Math.max(thisYear, Math.min(...retireYears)) : NaN;
  const atRetire = r.years.find((y) => y.year === retireYear);
  if (atRetire && atRetire.balanceCents > 0) {
    const wr = atRetire.spendingCents / atRetire.balanceCents;
    out.push({
      key: "withdrawal",
      label: "Spending as a share of savings when you retire",
      value: pct(wr),
      rating: wr <= 0.04 ? "good" : wr <= 0.05 ? "watch" : "act",
      why: "Before Social Security and pensions. Around 4% has lasted 30 years in most of history.",
    });
  }

  if (r.depletedYear === null) {
    out.push({ key: "lasts", label: "Money lasts", value: `Past age ${r.horizonAge}`, rating: "good", why: "In the middle outcome, savings outlast the plan." });
  } else {
    const row = r.years.find((y) => y.year === r.depletedYear);
    const age = row?.age ?? r.depletedYear;
    out.push({
      key: "lasts",
      label: "Money runs out",
      value: row ? `At age ${age}` : `In ${r.depletedYear}`,
      rating: row && row.age >= 90 ? "watch" : "act",
      why: "In the middle outcome. Spending less, working longer or claiming Social Security later all help.",
    });
  }

  if (h.spendingCents > 0) {
    const months = h.cashCents / (h.spendingCents / 12);
    out.push({
      key: "cash",
      label: "Cash on hand",
      value: `${Math.floor(months * 10) / 10} months`,
      rating: months >= 6 ? "good" : months >= 3 ? "watch" : "act",
      why: "Months of spending in cash, so a bad year doesn't force selling investments.",
    });
  }
  return out;
}
