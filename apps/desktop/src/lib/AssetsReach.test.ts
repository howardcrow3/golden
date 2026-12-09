import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import AssetsReach from "./AssetsReach.svelte";
import type { QuickPlanResult } from "./api";

afterEach(cleanup);

const result = {
  successRate: 0.9, depletedYear: null, p10Cents: 0, p50Cents: 0, p90Cents: 0, realReturn: 0.04, volatility: 0.1, horizonAge: 95, ssClaimAge: 67,
  years: [
    { year: 2026, age: 45, balanceCents: 50_000_000, spendingCents: 0, taxesCents: 0, p50Cents: 50_000_000 },
    { year: 2030, age: 49, balanceCents: 90_000_000, spendingCents: 0, taxesCents: 0, p50Cents: 105_000_000 },
  ],
} as QuickPlanResult;

describe("AssetsReach", () => {
  it("finds the year the middle outcome reaches the target", async () => {
    render(AssetsReach, { result });
    expect(screen.getByTestId("assets-reach-answer").textContent).toContain("In 2030, at age 49");
    await fireEvent.input(screen.getByLabelText("Savings target"), { target: { value: "5,000,000" } });
    expect(screen.getByTestId("assets-reach-answer").textContent).toContain("never reaches $5,000,000");
  });

  it("offers to retire when the target comes before the planned age", async () => {
    const onretire = vi.fn();
    render(AssetsReach, { props: { result, retireAge: 60, onretire } });
    await fireEvent.click(screen.getByRole("button", { name: "Retire at 49 instead of 60" }));
    expect(onretire).toHaveBeenCalledWith(49);
  });

  it("offers nothing when the target comes after retiring", () => {
    render(AssetsReach, { props: { result, retireAge: 48, onretire: vi.fn() } });
    expect(screen.queryByRole("button")).toBeNull();
  });
});
