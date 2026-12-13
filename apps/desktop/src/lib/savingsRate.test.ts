import { describe, expect, it } from "vitest";
import { formatRate, overallSavingsRate, savingsRate } from "./savingsRate";

describe("savings rate", () => {
  it("is net over income, rounded", () => {
    expect(savingsRate(500_000, 115_000)).toBe(23);
    expect(savingsRate(300_000, -30_000)).toBe(-10);
  });
  it("is empty without income", () => {
    expect(savingsRate(0, -20_000)).toBeNull();
    expect(formatRate(null)).toBe("—");
  });
  it("weights periods by income across the window", () => {
    // 50% of 1,000 and 0% of 9,000 is 5%, not the 25% average of the rates.
    expect(overallSavingsRate([{ incomeCents: 100_000, netCents: 50_000 }, { incomeCents: 900_000, netCents: 0 }])).toBe(5);
  });
  it("shows a minus sign for spending more than earned", () => {
    expect(formatRate(-8)).toBe("−8%");
    expect(formatRate(12)).toBe("12%");
  });
});
