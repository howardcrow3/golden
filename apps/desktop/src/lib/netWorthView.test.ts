import { describe, expect, it } from "vitest";
import type { NetWorthSeries, QuickPlanResult } from "./api";
import { historyRows, markerSlots, markers, panelLines, periodLabels, projectionRows, shortDollars, taxMix, ticks } from "./netWorthView";

const series: NetWorthSeries = {
  grain: "year",
  assetClasses: ["Cash", "Taxable investments", "Tax-deferred", "Tax-free", "Home and property", "Other assets"],
  debtClasses: ["Credit cards", "Mortgage", "Loans and other debts"],
  periods: [
    { period: "2025", end: "2025-12-31", assets: [100, 200, 300, 400, 1000, 0], debts: [50, 500, 0], assetsCents: 2000, debtsCents: 550, netWorthCents: 1450, changeCents: 100, incomeCents: 1000, spendingCents: 800 },
    { period: "2026", end: "2026-11-16", assets: [100, 300, 300, 300, 1000, 0], debts: [0, 400, 0], assetsCents: 2000, debtsCents: 400, netWorthCents: 1600, changeCents: 150, incomeCents: 1000, spendingCents: 850 },
  ],
  accounts: [],
  firstDay: "2025-01-02",
  owners: [],
  business: false,
};

const plan = {
  successRate: 0.9,
  depletedYear: null,
  p10Cents: 0,
  p50Cents: 0,
  p90Cents: 0,
  realReturn: 0.04,
  volatility: 0.1,
  horizonAge: 95,
  ssClaimAge: 67,
  years: [
    { year: 2026, age: 50, balanceCents: 1000, spendingCents: 0, taxesCents: 0 },
    { year: 2027, age: 51, balanceCents: 1100, p10Cents: 900, p50Cents: 1200, p90Cents: 1500, spendingCents: 700, taxesCents: 60, agiCents: 600, earnedCents: 900, socialSecurityCents: 0, withdrawalsCents: 50 },
    { year: 2028, age: 52, balanceCents: 1300, p50Cents: 1400, spendingCents: 720, taxesCents: 70, agiCents: 700 },
  ],
  milestones: [{ key: "retire", label: "Work ends", year: 2028, age: 52 }],
} as QuickPlanResult;

describe("net worth view", () => {
  it("labels periods short and long", () => {
    expect(periodLabels("2026-11", "2026-11-30")).toEqual({ label: "Nov", head: "November 2026" });
    expect(periodLabels("2027-01", "2027-01-31").label).toBe("Jan 27");
    expect(periodLabels("2026-Q4", "2026-12-31")).toEqual({ label: "Q4 26", head: "Q4 2026" });
    expect(periodLabels("2026-W47", "2026-11-22").head).toBe("Week ending November 22, 2026");
    expect(periodLabels("2026", "2026-12-31").label).toBe("2026");
  });

  it("builds past rows with investable assets", () => {
    const rows = historyRows(series, 1976);
    expect(rows).toHaveLength(2);
    expect(rows[1].investableCents).toBe(1000);
    expect(rows[1].age).toBe(50);
    expect(rows[1].projected).toBe(false);
  });

  it("projects later years from the plan and keeps today's other holdings", () => {
    const today = historyRows(series)[1];
    const rows = projectionRows(plan, today, null);
    expect(rows.map((r) => r.year)).toEqual([2027, 2028]);
    const y = rows[0];
    expect(y.projected).toBe(true);
    expect(y.investableCents).toBe(1200);
    // Investable split in today's shares: 10/30/30/30.
    expect(y.assets.slice(0, 4)).toEqual([120, 360, 360, 360]);
    expect(y.netWorthCents).toBe(1200 + 1000 - 400);
    expect(y.changeCents).toBe(y.netWorthCents - today.netWorthCents);
    expect(y.lowCents).toBe(900 + 600);
    expect(y.highCents).toBe(1500 + 600);
    expect(y.incomeCents).toBe(900);
  });

  it("pays a known mortgage down", () => {
    const today = historyRows(series)[1];
    const home = { valueCents: 1000, basisCents: 0, mortgageBalanceCents: 400, mortgageRateBp: 400, mortgageYearsLeft: 2, sellingCostBp: 0, replacementCostCents: 0, rentAfterCents: 0 };
    const rows = projectionRows(plan, today, { home } as never);
    expect(rows[0].debts[1]).toBe(200);
    expect(rows[1].debts[1]).toBe(0);
  });

  it("panel shows plan-only lines for projected years", () => {
    const today = historyRows(series)[1];
    const [y] = projectionRows(plan, today, null);
    const past = panelLines(today).map((l) => l.label);
    expect(past).not.toContain("Taxes");
    expect(past).toContain("Savings rate");
    const lines = panelLines(y, today);
    const get = (n: string) => lines.find((l) => l.label === n)!;
    expect(get("Taxes").cents).toBe(60);
    expect(get("Effective tax rate").rate).toBeCloseTo(0.1);
    expect(get("Withdrawal rate").rate).toBeCloseTo(0.05);
    expect(get("Savings rate").rate).toBeCloseTo(200 / 900);
  });

  it("places markers from milestones and household events", () => {
    const h = { children: [{ name: "Ada", birthYear: 2010, childcareCents: 0, collegeCents: 1 }], events: [{ label: "New car", year: 2027, cents: 1 }, { label: "Off", year: 2027, cents: 1, off: true }] } as never;
    const ms = markers(plan, h);
    expect(ms.map((m) => m.label)).toEqual(["New car", "Ada starts college", "Work ends"]);
    const rows = [...historyRows(series), ...projectionRows(plan, historyRows(series)[1], null)];
    const slots = markerSlots(rows, ms);
    expect(slots.get(2)?.[0].label).toBe("New car");
    expect(slots.get(3)?.map((m) => m.label)).toEqual(["Ada starts college", "Work ends"]);
    expect([...slots.values()].flat()).toHaveLength(3);
  });

  it("tax mix and axis helpers", () => {
    expect(taxMix(historyRows(series)[1]).map((m) => m.cents)).toEqual([400, 300, 300]);
    expect(shortDollars(125_000_000)).toBe("$1.3M");
    expect(shortDollars(-4_000_000)).toBe("-$40K");
    const t = ticks(-50_000, 400_000);
    expect(t[0]).toBeLessThanOrEqual(-50_000);
    expect(t[t.length - 1]).toBeGreaterThanOrEqual(400_000);
    expect(t).toContain(0);
  });

  it("takes people's ages from the family timeline when there is one", () => {
    const h = { children: [{ name: "Ada", birthYear: 2010, childcareCents: 0, collegeCents: 1 }], events: [] } as never;
    const timeline = [
      { key: "retire", whoId: "a", who: "Ana", kind: "adult", label: "Ana retires", year: 2031, age: "55" },
      { key: "ss_claim", whoId: "a", who: "Ana", kind: "adult", label: "Social Security claim", year: 2043, age: "67" },
      { key: "qcd", whoId: "a", who: "Ana", kind: "adult", label: "QCDs allowed", year: 2046, age: "70½" },
      { key: "college_start", whoId: "c", who: "Ada", kind: "child", label: "Ada starts college", year: 2028, age: "18" },
    ] as never;
    const ms = markers(plan, h, timeline);
    expect(ms.map((m) => m.label)).toEqual(["Ada starts college (age 18)", "Ana retires (age 55)", "Ana: Social Security claim (age 67)"]);
    // Without a timeline the plan's own milestone stays.
    expect(markers(plan, null, []).map((m) => m.key)).toEqual(["retire"]);
  });
});
