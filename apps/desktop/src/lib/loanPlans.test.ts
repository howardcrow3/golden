import { describe, expect, it } from "vitest";
import { centsOrUndefined, cheapest, endsText, intOrUndefined, isIncomeDriven, newLoan, planLabel, PLANS, rateOrUndefined } from "./loanPlans";

describe("loan plan helpers", () => {
  it("lists every plan the engine knows, with SAVE gone", () => {
    expect(PLANS.map((p) => p.key)).toEqual(["standard", "tiered_standard", "graduated", "extended", "rap", "ibr", "ibr_old", "paye", "icr", "private"]);
    expect(isIncomeDriven("rap")).toBe(true);
    expect(isIncomeDriven("standard")).toBe(false);
    expect(planLabel("rap")).toContain("RAP");
  });

  it("makes a loan from a balance-sheet debt", () => {
    expect(newLoan({ name: "Navient", balanceCents: 4_200_000, rateBp: 550, paymentCents: null, monthsLeft: 96 })).toEqual({
      name: "Navient", person: 0, balanceCents: 4_200_000, rateBp: 550, plan: "standard", monthsLeft: 96, account: "Navient",
    });
    expect(newLoan().rateBp).toBeUndefined();
  });

  it("picks the lowest-cost plan that ends", () => {
    const o = (plan: string, cost: number, ends = true) => ({ plan, firstMonthlyCents: 1, totalPaidCents: cost, paidOffYear: ends ? 2035 : null, forgivenYear: null, forgivenBy: null, forgivenCents: 0, taxableForgivenCents: 0, costCents: cost });
    expect(cheapest([o("standard", 40), o("rap", 30), o("extended", 10, false)])).toBe("rap");
    expect(cheapest([])).toBeNull();
  });

  it("says how a loan ends", () => {
    expect(endsText({ paidOffYear: 2035, forgivenYear: null, forgivenBy: null, forgivenCents: 0 })).toBe("Paid off in 2035");
    expect(endsText({ paidOffYear: null, forgivenYear: 2031, forgivenBy: "pslf", forgivenCents: 5_000_000 })).toBe("$50,000 forgiven in 2031 (PSLF, tax-free)");
    expect(endsText({ paidOffYear: null, forgivenYear: 2056, forgivenBy: "idr", forgivenCents: 100 })).toContain("taxable");
  });

  it("parses typed fields", () => {
    expect(centsOrUndefined(" ", "x")).toBeUndefined();
    expect(centsOrUndefined("1,200", "x")).toBe(120_000);
    expect(rateOrUndefined("6.5%")).toBe(650);
    expect(() => rateOrUndefined("45")).toThrow("0 to 30");
    expect(intOrUndefined("12", "x", 0, 120)).toBe(12);
    expect(() => intOrUndefined("500", "Months", 1, 360)).toThrow("Months");
  });
});
