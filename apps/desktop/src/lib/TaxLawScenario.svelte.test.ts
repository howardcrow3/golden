import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import TaxLawScenario from "./TaxLawScenario.svelte";
import type { TaxLawRow, TaxLawView } from "./api";

afterEach(cleanup);

const higher: TaxLawRow = { on: false, preset: "higher", fromYear: 2030, rateChangeBp: 1000, pre2018Rates: false, deductionChangeBp: 0 };
const presets = [
  { key: "higher", label: "Rates 10% higher", detail: "Every rate a tenth higher.", law: { fromYear: 2030, rateChange: 0.1, pre2018Rates: false, deductionChange: 0 } },
  { key: "pre2018", label: "Back to pre-2018 rates", detail: "Old rates.", law: { fromYear: 2030, rateChange: 0, pre2018Rates: true, deductionChange: -0.15 } },
];
function view(over: Partial<TaxLawView> = {}): TaxLawView {
  return {
    taxLaw: higher,
    assumed: true,
    presets,
    todayRates: [0.1, 0.12, 0.22],
    changedRates: [0.11, 0.132, 0.242],
    todayLaw: { successRate: 0.85, p50Cents: 1, finalCents: 100_000_000, lifetimeTaxesCents: 50_000_000, depletedYear: null },
    changedLaw: { successRate: 0.82, p50Cents: 1, finalCents: 95_000_000, lifetimeTaxesCents: 54_000_000, depletedYear: null },
    years: [
      { year: 2029, todayLawCents: 100, changedLawCents: 100 },
      { year: 2030, todayLawCents: 100, changedLawCents: 110 },
    ],
    example: false,
    ...over,
  };
}

describe("TaxLawScenario", () => {
  it("compares the default what-if with no data entered", async () => {
    const invoke = vi.fn(async () => view());
    render(TaxLawScenario, { invoke });
    await waitFor(() => expect(screen.getByTestId("tax-law-answer").textContent).toContain("$40,000 more"));
    expect(screen.getByTestId("tax-law-assumed")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("tax_law", { law: null });
    expect(screen.getByTestId("tax-law-compare").textContent).toContain("82%");
  });

  it("picks a ready-made change and previews it", async () => {
    const invoke = vi.fn(async () => view());
    render(TaxLawScenario, { invoke });
    await waitFor(() => screen.getByTestId("tax-law-compare"));
    await fireEvent.click(screen.getByLabelText("Back to pre-2018 rates"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("tax_law", { law: { on: false, preset: "pre2018", fromYear: 2030, rateChangeBp: 0, pre2018Rates: true, deductionChangeBp: -1500 } }),
    );
  });

  it("assumes the change in the plan", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "save_tax_law" ? null : view({ assumed: false })));
    const onchange = vi.fn();
    const props = $state({ invoke, onchange, law: undefined as TaxLawRow | undefined });
    render(TaxLawScenario, { props });
    await waitFor(() => screen.getByTestId("tax-law-compare"));
    await fireEvent.click(screen.getByText("Assume this change in my plan"));
    await waitFor(() => expect(onchange).toHaveBeenCalled());
    expect(invoke).toHaveBeenCalledWith("save_tax_law", { law: { ...higher, on: true } });
    expect(props.law?.on).toBe(true);
  });
});
