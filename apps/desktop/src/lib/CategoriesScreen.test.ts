import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import CategoriesScreen from "./CategoriesScreen.svelte";
import type { CategoryNode, CategoryOverview } from "./api";

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const node = (name: string, cents: number, budgetCents: number | null, children: CategoryNode[] = [], kind: CategoryNode["kind"] = "expense"): CategoryNode =>
  ({ name, kind, cents, ownCents: children.length ? 0 : cents, budgetCents, budgetFromChildren: false, hidden: false, children });

const overview: CategoryOverview = {
  period: "2026-12",
  spentCents: 61000,
  budgetCents: 60000,
  incomeCents: 500000,
  expense: [
    { ...node("Food", 50000, 40000, [node("Groceries", 39400, 90000), node("Dining out", 10600, 10000)]), budgetFromChildren: false },
    node("Pets", 11000, null),
  ],
  income: [node("Salary", 500000, null, [], "income")],
  excluded: [node("Transfer", 0, null, [], "transfer")],
};

function setup() {
  const invoke = vi.fn(async (cmd: string, _args?: Record<string, unknown>): Promise<unknown> => {
    if (cmd === "category_overview") return overview;
    if (cmd === "business_enabled") return false;
    if (cmd === "all_transactions") return [{ id: 1, day: "2026-12-05", payee: "Chipotle", memo: "", amountCents: -1500, category: "Dining out", account: "Card", note: "", tags: [], splits: [] }];
    if (cmd === "smart_rules") return [{ id: 1, name: "Food", enabled: true, when: {}, then: { category: "Dining out" }, summary: 'Payee contains "Chipotle" → Dining out' }];
    if (cmd === "budget_status") return [];
    return null;
  });
  render(CategoriesScreen, { invoke, today: "2026-12-17" });
  return invoke;
}

describe("Categories screen", () => {
  it("shows the spent and budget header and parents with their subcategories", async () => {
    setup();
    const head = await screen.findByRole("region", { name: "Spent and budget" });
    expect(head.textContent).toContain("$610");
    expect(head.textContent).toContain("$600");
    expect(head.textContent).toContain("spent in Dec 2026");
    const spend = screen.getByRole("region", { name: "Spending categories" });
    expect(within(spend).getByText("Groceries")).toBeTruthy();
    expect(within(spend).getByText("Food")).toBeTruthy();
  });

  it("folds a parent's subcategories away and keeps excluded folded at first", async () => {
    setup();
    const btn = await screen.findByRole("button", { name: "Hide Food subcategories" });
    await fireEvent.click(btn);
    expect(screen.queryByText("Groceries")).toBeNull();
    expect(screen.queryByRole("region", { name: "Excluded categories" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: /^Excluded/ }));
    const ex = screen.getByRole("region", { name: "Excluded categories" });
    expect(within(ex).getByText("Transfer")).toBeTruthy();
  });

  it("sets a budget from a row, stored monthly", async () => {
    const invoke = setup();
    const b = await screen.findByRole("button", { name: "Budget for Pets" });
    await fireEvent.click(b);
    const input = screen.getByRole("textbox", { name: "Budget for Pets" });
    await fireEvent.input(input, { target: { value: "120" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_budget", { category: "Pets", monthlyCents: 12000 }));
  });

  it("lists income first, then spending, then excluded", async () => {
    setup();
    await screen.findByRole("region", { name: "Spending categories" });
    const labels = screen.getAllByRole("region").map((r) => r.getAttribute("aria-label"));
    expect(labels.filter((l) => l?.endsWith("categories"))).toEqual(["Income categories", "Spending categories"]);
  });

  it("moves a category into the parent above it with the arrow keys", async () => {
    const invoke = setup();
    const grip = await screen.findByRole("button", { name: "Move Pets" });
    await fireEvent.keyDown(grip, { key: "ArrowRight" });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("move_category", { name: "Pets", parent: "Food", order: ["Food", "Groceries", "Dining out", "Pets"] }));
  });

  it("adds a category by typing in the blank row", async () => {
    const invoke = setup();
    const input = await screen.findByPlaceholderText("Add a category");
    await fireEvent.input(input, { target: { value: "Kids" } });
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("add_category", { name: "Kids", kind: "expense", group: null }));
  });

  it("opens a details panel from a category name", async () => {
    const invoke = setup();
    await fireEvent.click(await screen.findByRole("button", { name: "Food" }));
    const dlg = await screen.findByRole("dialog");
    expect(dlg.textContent).toContain("Parent of 2");
    expect(dlg.textContent).toContain("Dining out");
    await waitFor(() => expect(within(dlg).getByText(/Payee contains "Chipotle"/)).toBeTruthy());
    expect(within(dlg).getByText("Chipotle")).toBeTruthy();
    const budget = within(dlg).getByRole("textbox", { name: "Monthly budget" });
    await fireEvent.input(budget, { target: { value: "600" } });
    await fireEvent.keyDown(budget, { key: "Enter" });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_budget", { category: "Food", monthlyCents: 60000 }));
    await fireEvent.click(within(dlg).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("steps to the previous month", async () => {
    const invoke = setup();
    await fireEvent.click(await screen.findByRole("button", { name: "Earlier" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("category_overview", { day: "2026-11-01", grain: "month" }));
  });
});
