import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { nestGrid, ordinal, rangeTitle, STARTER, sum, sumOnce, when, windowStart, withStarter } from "./budgetGrid";
import BudgetGrid from "./BudgetGrid.svelte";
import type { BudgetGridData, GridCell, GridRow } from "./api";

afterEach(cleanup);

const cell = (a: number, p: number, source: GridCell["source"] = "budget"): GridCell => ({ actualCents: a, plannedCents: p, source });
const grid: BudgetGridData = {
  grain: "month",
  periods: ["2026-11", "2026-12", "2027-01"],
  current: 1,
  rows: [
    { category: "Paychecks", group: "income", dueDay: 1, budgeted: true, cells: [cell(500000, 500000, "recurring"), cell(500000, 500000, "recurring"), cell(0, 500000, "recurring")] },
    { category: "Rent", group: "fixed", dueDay: 3, budgeted: true, cells: [cell(150000, 150000), cell(150000, 150000), cell(0, 150000)] },
    { category: "Groceries", group: "flexible", dueDay: null, budgeted: true, cells: [cell(60000, 50000), cell(20000, 50000), cell(0, 50000)] },
    { category: "Gifts", group: "flexible", dueDay: null, budgeted: false, cells: [cell(8000, 0, ""), cell(0, 0, ""), cell(0, 0, "")] },
  ],
};

describe("budget grid helpers", () => {
  it("picks windows, titles and ordinals", () => {
    const t = new Date(2026, 11, 16);
    expect(windowStart(t, "month", 0)).toBe("2026-10");
    expect(windowStart(t, "month", 4)).toBe("2027-02");
    expect(windowStart(t, "year", 0)).toBe("2025");
    expect(windowStart(t, "decade", -1)).toBe("2010");
    expect(rangeTitle(["2026-01", "2026-12"])).toBe("2026");
    expect(rangeTitle(["2026-10", "2027-09"])).toBe("Oct 2026 – Sep 2027");
    expect(rangeTitle(["2020", "2029"])).toBe("2020 – 2029");
    expect(["1st", "2nd", "3rd", "4th", "11th", "12th", "21st", "22nd"]).toEqual([1, 2, 3, 4, 11, 12, 21, 22].map(ordinal));
  });
  it("counts actuals up to now and plans after", () => {
    expect([0, 1, 2].map((i) => when(grid, i, "2026-12"))).toEqual([-1, 0, 1]);
    expect(when({ ...grid, current: -1, periods: ["2030"] }, 0, "2026-12")).toBe(1);
    const exp = grid.rows.slice(1);
    expect(sum(exp, 0, -1)).toBe(218000);
    expect(sum(exp, 2, 1)).toBe(200000);
  });
});

describe("budget grid", () => {
  it("shows groups, due days, unbudgeted rows and saves a month ahead", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "budget_grid") return grid;
      return undefined;
    });
    render(BudgetGrid, { invoke, today: new Date(2026, 11, 16) });
    expect(await screen.findByText("Total income")).toBeTruthy();
    expect(screen.getByText("(1st)")).toBeTruthy();
    expect(screen.queryByText("Gifts")).toBeNull();
    await fireEvent.click(screen.getByText("Show 1 unbudgeted"));
    expect(screen.getByText("Gifts")).toBeTruthy();
    const input = screen.getByLabelText("Rent planned for Jan 2027") as HTMLInputElement;
    expect(input.value).toBe("$1,500");
    input.value = "$1,600";
    await fireEvent.change(input);
    expect(calls).toContainEqual(["set_budget_months", { category: "Rent", months: ["2027-01"], cents: 160000 }]);
    // Left over: December actuals, January plans.
    expect(screen.getByText("Left over").closest("tr")!.textContent).toContain("$3,000");
    await fireEvent.click(screen.getByRole("button", { name: "Decade" }));
    expect(calls.at(-1)).toEqual(["budget_grid", { from: "2020", grain: "year", count: 10 }]);
  });
});

describe("starter categories", () => {
  const empty: BudgetGridData = { grain: "month", periods: ["2026-11", "2026-12", "2027-01"], current: 1, rows: [] };
  it("fills an empty grid at $0 and steps aside once anything happened", () => {
    const { grid: g, starter } = withStarter(empty);
    expect(g.rows.map((r) => r.category)).toEqual(STARTER.map((s) => s.category));
    expect(g.rows.every((r) => r.cells.length === 3 && r.cells.every((c) => c.plannedCents === 0))).toBe(true);
    expect(starter.size).toBe(STARTER.length);
    // A planned row of the person's own keeps its place; the starter row of the same name is not added.
    const own = { ...empty, rows: [{ category: "Groceries", group: "flexible" as const, dueDay: null, budgeted: true, cells: [cell(0, 0, ""), cell(0, 40000, "set"), cell(0, 40000, "set")] }] };
    const mixed = withStarter(own);
    expect(mixed.grid.rows.filter((r) => r.category === "Groceries")).toHaveLength(1);
    expect(mixed.starter.has("Groceries")).toBe(false);
    expect(withStarter(grid).starter.size).toBe(0);
    expect(withStarter(grid).grid).toBe(grid);
  });

  it("shows the skeleton with no data and saves typed amounts", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "budget_grid") return empty;
      return undefined;
    });
    render(BudgetGrid, { invoke, today: new Date(2026, 11, 16) });
    expect(await screen.findByTestId("budget-starter")).toBeTruthy();
    expect(screen.getByText("Housing")).toBeTruthy();
    expect(screen.getByText("Fixed expenses")).toBeTruthy();
    expect(screen.getByText("Left over").closest("tr")!.textContent).toContain("$0");
    const rent = screen.getByLabelText("Housing planned for Jan 2027") as HTMLInputElement;
    rent.value = "1800";
    await fireEvent.change(rent);
    await vi.waitFor(() => expect(calls).toContainEqual(["set_budget_months", { category: "Housing", months: ["2027-01"], cents: 180000 }]));
    expect(calls).toContainEqual(["set_budget_kind", { category: "Housing", kind: "fixed" }]);
    const pay = screen.getByLabelText("Salary planned for Jan 2027") as HTMLInputElement;
    pay.value = "6000";
    await fireEvent.change(pay);
    await vi.waitFor(() => expect(calls).toContainEqual(["set_planned_income", { category: "Salary", monthlyCents: 600000 }]));
  });
});

describe("parents in the grid", () => {
  const row = (category: string, actual: number, planned: number): GridRow => ({ category, group: "flexible", dueDay: null, budgeted: true, cells: [{ actualCents: actual, plannedCents: planned, source: "budget" }] as GridRow["cells"] });
  const parents = { Groceries: "Food", "Dining out": "Food" };

  it("puts subcategories under their parent, with a subtotal line when the parent has no row", () => {
    const items = nestGrid([row("Groceries", 1, 1), row("Pets", 1, 1), row("Dining out", 1, 1)], parents);
    expect(items.map((x) => (x.kind === "row" ? `${x.depth}:${x.row.category}` : `P:${x.name}:${x.head ? "own" : "sub"}`))).toEqual(["P:Food:sub", "1:Groceries", "1:Dining out", "0:Pets"]);
  });

  it("adds actuals once and lets a parent's plan cover its children", () => {
    const rows = [row("Food", 0, 50000), row("Groceries", 30000, 40000), row("Dining out", 10000, 15000), row("Pets", 500, 1000)];
    expect(sumOnce(rows, 0, -1, parents)).toBe(40500);
    expect(sumOnce(rows, 0, 1, parents)).toBe(51000);
    expect(sumOnce(rows.slice(1), 0, 1, parents)).toBe(56000);
  });
});

describe("budget grid with subcategories", () => {
  it("shows a parent subtotal above its subcategories", async () => {
    const cell = (a: number, p: number): GridCell => ({ actualCents: a, plannedCents: p, source: "budget" });
    const g: BudgetGridData = {
      grain: "month", periods: ["2026-11", "2026-12", "2027-01"], current: 1,
      rows: [
        { category: "Groceries", group: "flexible", dueDay: null, budgeted: true, cells: [cell(40000, 45000), cell(39400, 45000), cell(0, 45000)] },
        { category: "Dining out", group: "flexible", dueDay: null, budgeted: true, cells: [cell(9000, 10000), cell(11400, 10000), cell(0, 10000)] },
      ],
    };
    const invoke = vi.fn(async (cmd: string) => (cmd === "budget_grid" ? g : cmd === "category_parents" ? { Groceries: "Food", "Dining out": "Food" } : undefined));
    render(BudgetGrid, { invoke, today: new Date(2026, 11, 16) });
    const food = (await screen.findByText("Food")).closest("tr")!;
    expect(food.textContent).toContain("$490");
    expect(food.textContent).toContain("$550");
    expect(screen.getByText("Groceries").closest("tr")!.classList.contains("kid")).toBe(true);
  });
});
