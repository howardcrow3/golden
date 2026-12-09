import { describe, expect, it } from "vitest";
import { monthlyPayment, rental } from "./rentalMath";

describe("rental property", () => {
  it("works out the mortgage payment", () => {
    // $240,000 at 6% over 30 years is about $1,438.92 a month.
    expect(monthlyPayment(24_000_000, 6, 30)).toBe(143_892);
    expect(monthlyPayment(1_200_000, 0, 1)).toBe(100_000);
    expect(monthlyPayment(0, 6, 30)).toBe(0);
  });
  it("computes income, cap rate and cash flow", () => {
    const r = rental({
      priceCents: 30_000_000, downPct: 20, ratePct: 6, years: 30,
      rentMonthlyCents: 250_000, vacancyPct: 5, fixedYearlyCents: 600_000,
      maintenancePct: 8, managementPct: 0,
    });
    expect(r.grossRentCents).toBe(2_850_000);
    expect(r.operatingCostsCents).toBe(840_000);
    expect(r.noiCents).toBe(2_010_000);
    expect(r.capRate).toBeCloseTo(0.067, 3);
    expect(r.mortgageYearlyCents).toBe(143_892 * 12);
    expect(r.cashFlowCents).toBe(2_010_000 - 143_892 * 12);
    expect(r.cashInCents).toBe(6_000_000);
    expect(r.cashOnCash).toBeCloseTo((2_010_000 - 143_892 * 12) / 6_000_000, 6);
  });
});
