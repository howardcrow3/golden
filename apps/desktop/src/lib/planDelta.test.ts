import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import { lifetimeTax, planDelta } from "./planDelta";
import PlanDelta from "./PlanDelta.svelte";
import type { QuickPlanResult } from "./api";

afterEach(cleanup);

const base = (over: Partial<QuickPlanResult> = {}): QuickPlanResult => ({
  successRate: 0.78,
  depletedYear: null,
  p10Cents: 0,
  p50Cents: 50_000_000,
  p90Cents: 0,
  years: [
    { year: 2026, age: 45, balanceCents: 0, spendingCents: 0, taxesCents: 1_000_000 },
    { year: 2027, age: 46, balanceCents: 0, spendingCents: 0, taxesCents: 2_000_000 },
  ],
  realReturn: 0.04,
  volatility: 0.11,
  horizonAge: 95,
  ssClaimAge: 67,
  legacy: { grossCents: 0, exemptionCents: 0, estateTaxCents: 0, inheritedIraPerYearCents: 0, heirIncomeTaxCents: 0, netToHeirsCents: 40_000_000 } as QuickPlanResult["legacy"],
  ...over,
});

describe("planDelta", () => {
  it("adds up lifetime taxes", () => {
    expect(lifetimeTax(base())).toBe(3_000_000);
  });

  it("reports each real change with whether it is good news", () => {
    const after = base({ successRate: 0.84, p50Cents: 60_000_000, years: base().years.map((y) => ({ ...y, taxesCents: y.taxesCents + 500_000 })) });
    const d = planDelta(base(), after);
    expect(d.map((x) => x.key)).toEqual(["success", "middle", "tax"]);
    expect(d[0]).toMatchObject({ before: "78%", after: "84%", tone: "good" });
    expect(d[1]).toMatchObject({ before: "$500,000", after: "$600,000", tone: "good" });
    expect(d[2]).toMatchObject({ before: "$30,000", after: "$40,000", tone: "bad" });
  });

  it("leaves out noise", () => {
    expect(planDelta(base(), base({ successRate: 0.781, p50Cents: 50_000_050 }))).toEqual([]);
  });

  it("says when the money starts or stops running out", () => {
    const d = planDelta(base(), base({ depletedYear: 2071 }));
    expect(d[0]).toMatchObject({ key: "runsOut", before: "lasts", after: "runs out in 2071", tone: "bad" });
    const back = planDelta(base({ depletedYear: 2071 }), base({ depletedYear: 2075 }));
    expect(back[0].tone).toBe("good");
  });

  it("tracks money left to heirs", () => {
    const after = base({ legacy: { ...base().legacy!, netToHeirsCents: 30_000_000 } });
    expect(planDelta(base(), after)).toEqual([{ key: "heirs", label: "Left to heirs after tax", before: "$400,000", after: "$300,000", tone: "bad" }]);
  });
});

describe("PlanDelta", () => {
  it("shows the changes", () => {
    render(PlanDelta, { before: base(), after: base({ successRate: 0.9 }) });
    expect(screen.getByTestId("plan-delta").textContent).toContain("78% → 90%");
  });
  it("says when nothing really changed", () => {
    render(PlanDelta, { before: base(), after: base() });
    expect(screen.getByText("No real change in the results.")).toBeTruthy();
  });
});
