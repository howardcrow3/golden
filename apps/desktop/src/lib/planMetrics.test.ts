import { describe, expect, it } from "vitest";
import { planMetrics } from "./planMetrics";
import type { Household, QuickPlanResult } from "./api";

const h: Household = {
  people: [{ name: "A", birthDate: "1971-01-01", retireAge: 60, ssAnnualCents: 3_000_000 }],
  streams: [{ label: "Pay", person: 0, annualCents: 10_000_000, startYear: null, endYear: null, contributionCents: 1_000_000, employerMatchCents: 300_000, hsaCents: 200_000 }],
  filing: "single", state: "TX", spendingCents: 6_000_000, cashCents: 2_000_000, taxableCents: 0,
  traditionalCents: 100_000_000, rothCents: 0, picks: {},
};
const r = (over: Partial<QuickPlanResult> = {}): QuickPlanResult => ({
  successRate: 0.85, depletedYear: null, p10Cents: 0, p50Cents: 0, p90Cents: 0,
  years: [{ year: 2031, age: 60, balanceCents: 150_000_000, spendingCents: 6_000_000, taxesCents: 0 }, { year: 2050, age: 79, balanceCents: 0, spendingCents: 6_000_000, taxesCents: 0 }],
  realReturn: 0.04, volatility: 0.11, horizonAge: 95, ssClaimAge: 67, ...over,
});

describe("planMetrics", () => {
  it("rates a healthy plan", () => {
    const m = Object.fromEntries(planMetrics(h, r(), 2026).map((x) => [x.key, x]));
    expect(m.success.rating).toBe("good");
    expect(m.savings.value).toBe("15%");
    expect(m.savings.rating).toBe("good");
    expect(m.withdrawal.value).toBe("4%");
    expect(m.withdrawal.rating).toBe("good");
    expect(m.lasts.value).toBe("Past age 95");
    expect(m.cash.value).toBe("4 months");
    expect(m.cash.rating).toBe("watch");
  });
  it("flags a plan that runs out early", () => {
    const m = Object.fromEntries(planMetrics({ ...h, streams: [] }, r({ successRate: 0.4, depletedYear: 2050 }), 2026).map((x) => [x.key, x]));
    expect(m.success.rating).toBe("act");
    expect(m.lasts.value).toBe("At age 79");
    expect(m.lasts.rating).toBe("act");
    expect(m.savings).toBeUndefined();
  });
});
