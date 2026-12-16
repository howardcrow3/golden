import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";
import CashFlowScreen from "./CashFlowScreen.svelte";
import BudgetScreen from "./BudgetScreen.svelte";
import RecurringScreen from "./RecurringScreen.svelte";
import GoalsScreen from "./GoalsScreen.svelte";
import InvestmentsScreen from "./InvestmentsScreen.svelte";
import LoansScreen from "./LoansScreen.svelte";
import SuggestionsScreen from "./SuggestionsScreen.svelte";

afterEach(cleanup);
// No database in tests: every call fails, and each card falls back to its empty state.
const invoke = vi.fn(async () => {
  throw new Error("no database");
});

describe("money and plan screens", () => {
  it.each([
    [CashFlowScreen, "Cash flow"],
    [BudgetScreen, "Budget"],
    [RecurringScreen, "Recurring"],
    [GoalsScreen, "Goals"],
    [InvestmentsScreen, "Investments"],
    [LoansScreen, "Loans"],
    [SuggestionsScreen, "Suggestions"],
  ])("%# shows its heading", (C, title) => {
    render(C as typeof GoalsScreen, { invoke });
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(title);
  });
  it("hints what to do when a screen has nothing yet", async () => {
    render(RecurringScreen, { invoke });
    expect(await screen.findByTestId("screen-empty")).toBeTruthy();
    cleanup();
    render(LoansScreen, { invoke });
    expect((await screen.findByTestId("screen-empty")).textContent).toContain("card or loan statement");
    cleanup();
    render(BudgetScreen, { invoke });
    expect((await screen.findByTestId("screen-empty")).textContent).toContain("No limits yet");
  });
  it("says suggestions are not financial advice", () => {
    render(SuggestionsScreen, { invoke });
    expect(screen.getByText(/not financial advice/)).toBeTruthy();
  });
});
