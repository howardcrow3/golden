import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import BudgetFill from "./BudgetFill.svelte";

afterEach(cleanup);

const fill = {
  months: 6,
  fromMonth: "2026-06",
  toMonth: "2026-11",
  totalAverageCents: 41500,
  rows: [
    { category: "Groceries", averageCents: 38500, lastMonthCents: 41000, monthsWithSpending: 6, currentCents: null },
    { category: "Fitness", averageCents: 3000, lastMonthCents: 0, monthsWithSpending: 3, currentCents: 9900 },
  ],
};

function fake(f: unknown = fill) {
  return vi.fn(async (c: string) => (c === "budget_fill" ? f : undefined));
}

describe("BudgetFill", () => {
  it("shows averages and picks only categories without a budget", async () => {
    const invoke = fake();
    render(BudgetFill, { day: "2026-12-09", invoke });
    const rows = await screen.findAllByTestId("fill-row");
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain("$385");
    expect(rows[1].textContent).toContain("(3 of 6 months)");
    expect((screen.getByLabelText("Set Groceries") as HTMLInputElement).checked).toBe(true);
    expect((screen.getByLabelText("Set Fitness") as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText("Set 1 budget")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("budget_fill", { day: "2026-12-09", months: 6 });
  });

  it("asks again with another window", async () => {
    const invoke = fake();
    render(BudgetFill, { day: "2026-12-09", invoke, side: "business" });
    await screen.findAllByTestId("fill-row");
    await fireEvent.change(screen.getByLabelText("Months to average"), { target: { value: "3" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("budget_fill", { day: "2026-12-09", months: 3, side: "business" }));
  });

  it("sets the picked budgets with edited amounts and the total", async () => {
    const invoke = fake();
    const ondone = vi.fn();
    render(BudgetFill, { day: "2026-12-09", invoke, ondone });
    await screen.findAllByTestId("fill-row");
    await fireEvent.click(screen.getByLabelText("Set Fitness"));
    await fireEvent.input(screen.getByLabelText("Budget for Groceries"), { target: { value: "400" } });
    await fireEvent.click(screen.getByText("Set 2 budgets"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("apply_budget_fill", {
        picks: [
          { category: "Groceries", monthlyCents: 40000 },
          { category: "Fitness", monthlyCents: 3000 },
        ],
        total: true,
      }),
    );
    await waitFor(() => expect(ondone).toHaveBeenCalledWith(2));
  });

  it("refuses an amount that isn't money", async () => {
    const invoke = fake();
    render(BudgetFill, { day: "2026-12-09", invoke });
    await screen.findAllByTestId("fill-row");
    await fireEvent.input(screen.getByLabelText("Budget for Groceries"), { target: { value: "lots" } });
    await fireEvent.click(screen.getByText("Set 1 budget"));
    expect((await screen.findByRole("alert")).textContent).toContain("Groceries");
    expect(invoke).not.toHaveBeenCalledWith("apply_budget_fill", expect.anything());
  });

  it("explains when there is no whole month yet", async () => {
    render(BudgetFill, { day: "2026-12-09", invoke: fake({ ...fill, months: 0, rows: [], fromMonth: null, toMonth: null }) });
    expect(await screen.findByText(/isn't a whole month of history/)).toBeTruthy();
  });
});
