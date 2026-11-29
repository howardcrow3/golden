import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import PlanFromBooks from "./PlanFromBooks.svelte";

afterEach(cleanup);

function fake(over: Record<string, unknown> = {}) {
  const calls: string[] = [];
  let state = {
    from: "2025-12-01",
    to: "2026-11-30",
    monthsWithData: 12,
    spendingCents: 6_000_000,
    planSpendingCents: 9_000_000,
    businessProfitCents: 3_300_000,
    planBusinessCents: null as number | null,
    business: true,
    ...over,
  };
  const invoke = async (cmd: string) => {
    calls.push(cmd);
    if (cmd === "plan_from_books") return state;
    if (cmd === "use_books_spending") { state = { ...state, planSpendingCents: state.spendingCents! }; return state.spendingCents; }
    if (cmd === "use_books_business") { state = { ...state, planBusinessCents: state.businessProfitCents }; return state.businessProfitCents; }
    return null;
  };
  return { invoke, calls };
}

describe("Plan from your statements", () => {
  it("offers personal spending and business profit, and puts one in the plan", async () => {
    const { invoke, calls } = fake();
    let used = 0;
    render(PlanFromBooks, { invoke, onused: () => used++ });
    expect((await screen.findByTestId("books-spending")).textContent).toMatch(/Personal spending is about \$60,000/);
    expect(screen.getByTestId("books-business").textContent).toMatch(/has no business income/);
    await fireEvent.click(screen.getByRole("button", { name: "Use $33,000" }));
    await waitFor(() => expect(screen.getByTestId("plan-from-books-done").textContent).toMatch(/Business income in the plan is now \$33,000/));
    expect(calls).toContain("use_books_business");
    await waitFor(() => expect(used).toBe(1));
    expect(screen.queryByTestId("books-business")).toBeNull();
  });

  it("offers no business income with business mode off", async () => {
    const { invoke } = fake({ business: false, businessProfitCents: null });
    render(PlanFromBooks, { invoke });
    expect((await screen.findByTestId("books-spending")).textContent).toMatch(/^\s*Spending is about/);
    expect(screen.queryByTestId("books-business")).toBeNull();
  });

  it("stays hidden when the plan already matches the statements", async () => {
    const { invoke, calls } = fake({ planSpendingCents: 6_100_000, planBusinessCents: 3_300_000 });
    render(PlanFromBooks, { invoke });
    await waitFor(() => expect(calls).toContain("plan_from_books"));
    expect(screen.queryByTestId("plan-from-books")).toBeNull();
  });
});
