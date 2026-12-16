import { describe, expect, it } from "vitest";
import { lifetimeByRate } from "./taxLifetime";

describe("lifetimeByRate", () => {
  it("adds up income and tax per bracket over the plan", () => {
    const rows = [
      { year: 2026, agiCents: 10_000_000, taxableCents: 7_000_000, taxCents: 790_000, effectiveRate: 0.079, slices: [{ rate: 0, cents: 3_000_000 }, { rate: 0.1, cents: 2_500_000 }, { rate: 0.12, cents: 4_500_000 }, { rate: 0.22, cents: 0 }] },
      { year: 2027, agiCents: 4_000_000, taxableCents: 1_000_000, taxCents: 100_000, effectiveRate: 0.025, slices: [{ rate: 0, cents: 3_000_000 }, { rate: 0.1, cents: 1_000_000 }, { rate: 0.12, cents: 0 }, { rate: 0.22, cents: 0 }] },
    ];
    const l = lifetimeByRate(rows);
    expect(l.incomeCents).toBe(14_000_000);
    expect(l.taxCents).toBe(890_000);
    expect(l.averageRate).toBeCloseTo(890_000 / 14_000_000);
    expect(l.brackets.map((b) => b.rate)).toEqual([0, 0.1, 0.12]);
    expect(l.brackets[1]).toMatchObject({ incomeCents: 3_500_000, taxCents: 350_000, years: 2 });
    expect(l.brackets[2].years).toBe(1);
    expect(l.brackets[0].share).toBeCloseTo(6 / 14);
  });

  it("is empty with no years", () => {
    expect(lifetimeByRate([])).toEqual({ incomeCents: 0, taxCents: 0, averageRate: 0, brackets: [] });
  });
});
