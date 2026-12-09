import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import TaxPlanSearch from "./TaxPlanSearch.svelte";

afterEach(cleanup);

const data = {
  tried: 20,
  rows: [
    { withdrawalOrder: "traditional_first", conversion: "Fill the 22% bracket", lifetimeTaxCents: 40_000_000, legacyCents: 210_000_000, successRate: 0.9, current: false },
    { withdrawalOrder: "standard", conversion: "No conversions", lifetimeTaxCents: 50_000_000, legacyCents: 200_000_000, successRate: 0.9, current: true },
  ],
};

describe("TaxPlanSearch", () => {
  it("ranks the combinations and applies a better order", async () => {
    const onuse = vi.fn();
    render(TaxPlanSearch, { invoke: vi.fn(async () => data), onuse });
    await fireEvent.click(screen.getByText("Search"));
    expect((await screen.findByText("Tried 20 combinations.")).textContent).toBeTruthy();
    expect(screen.getByText("+$100,000")).toBeTruthy();
    expect(screen.getByText("Yours")).toBeTruthy();
    await fireEvent.click(screen.getByText("Use this order"));
    expect(onuse).toHaveBeenCalledWith("traditional_first");
  });
});
