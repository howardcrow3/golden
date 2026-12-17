import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import PlanVsActual from "./PlanVsActual.svelte";
import type { PlanVsActual as View } from "./api";

afterEach(cleanup);

const months = [
  { month: "2026-01", end: "2026-01-31", actualCents: 10000000, netWorthCents: 12000000, planCents: 10000000, lowCents: 10000000, highCents: 10000000 },
  { month: "2026-02", end: "2026-02-28", actualCents: 10500000, netWorthCents: 12500000, planCents: 10100000, lowCents: 9800000, highCents: 10400000 },
];
function view(over: Partial<View> = {}): View {
  return {
    example: false,
    start: "2026-01-01",
    defaultStart: "2026-01-01",
    startSource: "statements",
    inflation: 0.025,
    defaultInflation: 0.025,
    startSavingsCents: 10000000,
    months,
    aheadPath: [{ date: "2027-01-31", age: 61, planCents: 11000000, lowCents: 9000000, highCents: 13000000 }],
    aheadCents: 400000,
    aheadShare: 0.0396,
    status: "ahead",
    withinRange: false,
    checkIns: [],
    ...over,
  };
}

function fake(v: View) {
  return vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "plan_vs_actual") return v;
    if (cmd === "save_plan_vs_actual") {
      const s = args!.settings as { start: string | null; inflation: number | null };
      if (s.start === "2099-01-01") throw new Error("Start date: pick a day that has already happened.");
      return null;
    }
    throw new Error(cmd);
  });
}

describe("PlanVsActual", () => {
  it("says how far ahead you are and draws your line", async () => {
    render(PlanVsActual, { invoke: fake(view()) });
    const h = await screen.findByTestId("pva-headline");
    expect(h.textContent).toContain("$4,000");
    expect(h.textContent).toContain("ahead of the plan");
    expect(screen.getByTestId("pva-actual")).toBeTruthy();
    expect(screen.getByText(/your first statement/)).toBeTruthy();
    expect(screen.getByText("Default assumptions")).toBeTruthy();
  });

  it("works with no data: the example plan's path and a way to add balances", async () => {
    const nav = vi.fn();
    render(PlanVsActual, {
      invoke: fake(view({ example: true, months: [], status: "no data", startSource: "today", start: "2026-12-16", aheadCents: 0 })),
      onnavigate: nav,
    });
    await screen.findByTestId("pva-nodata");
    expect(screen.getByTestId("pva-example")).toBeTruthy();
    expect(screen.queryByTestId("pva-actual")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Import statements" }));
    expect(nav).toHaveBeenCalledWith("Documents");
  });

  it("saves a start date and inflation, and shows a refusal", async () => {
    const invoke = fake(view());
    render(PlanVsActual, { invoke });
    await screen.findByTestId("pva-headline");
    await fireEvent.click(screen.getByRole("button", { name: "Change" }));
    await fireEvent.input(screen.getByLabelText("Inflation a year"), { target: { value: "lots" } });
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.getByRole("alert").textContent).toContain("Inflation");
    await fireEvent.input(screen.getByLabelText("Inflation a year"), { target: { value: "3" } });
    await fireEvent.input(screen.getByLabelText("Start date"), { target: { value: "2099-01-01" } });
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("already happened"));
    await fireEvent.input(screen.getByLabelText("Start date"), { target: { value: "2026-02-01" } });
    await fireEvent.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("save_plan_vs_actual", { settings: { start: "2026-02-01", inflation: 0.03 } }));
  });

  it("shows behind in the danger colour", async () => {
    render(PlanVsActual, { invoke: fake(view({ status: "behind", aheadCents: -500000, aheadShare: -0.05, withinRange: true })) });
    const h = await screen.findByTestId("pva-headline");
    expect(h.textContent).toContain("behind the plan");
    expect(h.textContent).toContain("inside the plan's usual range");
  });
});
