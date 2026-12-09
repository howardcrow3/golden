import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import BudgetGroups from "./BudgetGroups.svelte";

afterEach(cleanup);

const groups = [
  { kind: "fixed", label: "Fixed", budgetCents: 150000, spentCents: 150000, remainingCents: 0, rows: [{ category: "Rent", kind: "fixed", guessed: true, budgetCents: 150000, spentCents: 150000, remainingCents: 0, yearBudgetCents: 0, yearSpentCents: 0 }] },
  { kind: "nonMonthly", label: "Non-monthly", budgetCents: 10000, spentCents: 0, remainingCents: 10000, rows: [{ category: "Car insurance", kind: "nonMonthly", guessed: false, budgetCents: 10000, spentCents: 0, remainingCents: 10000, yearBudgetCents: 120000, yearSpentCents: 120000 }] },
];

describe("BudgetGroups", () => {
  it("shows each group with its total and the year so far for non-monthly", async () => {
    const invoke = vi.fn(async (cmd: string, _args?: Record<string, unknown>) => (cmd === "budget_groups" ? groups : undefined));
    render(BudgetGroups, { day: "2026-12-20", invoke });
    expect((await screen.findAllByTestId("budget-group")).length).toBe(2);
    expect(screen.getByRole("heading", { name: /Fixed/ })).toBeTruthy();
    expect(screen.getByTestId("year-so-far").textContent).toContain("$1,200 of $1,200");
    expect((screen.getByLabelText("Group for Rent") as HTMLSelectElement).value).toBe("");
    expect((screen.getByLabelText("Group for Car insurance") as HTMLSelectElement).value).toBe("nonMonthly");
  });

  it("moves a category to another group and reloads", async () => {
    const invoke = vi.fn(async (cmd: string, _args?: Record<string, unknown>) => (cmd === "budget_groups" ? groups : undefined));
    render(BudgetGroups, { day: "2026-12-20", invoke });
    const sel = await screen.findByLabelText("Group for Rent");
    await fireEvent.change(sel, { target: { value: "flexible" } });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_budget_kind", { category: "Rent", kind: "flexible" }));
    await waitFor(() => expect(invoke.mock.calls.filter(([c]) => c === "budget_groups").length).toBe(2));
  });
});
