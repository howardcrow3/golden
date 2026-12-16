import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { arcs, categoryFlow, periodBounds, periodLabel, slices, threeColumn } from "./reportsData";
import Reports from "./Reports.svelte";

afterEach(cleanup);

describe("report shapes", () => {
  it("keeps the biggest categories and folds the rest", () => {
    const rows = Array.from({ length: 12 }, (_, i) => ({ category: `C${i}`, cents: (i + 1) * 100 }));
    const s = slices(rows, 5);
    expect(s.map((x) => x.category)).toEqual(["C11", "C10", "C9", "C8", "Everything else"]);
    expect(s[4].cents).toBe((1 + 2 + 3 + 4 + 5 + 6 + 7 + 8) * 100);
    expect(s.reduce((n, x) => n + x.share, 0)).toBeCloseTo(1);
    expect(slices([{ category: "A", cents: 0 }])).toEqual([]);
  });
  it("draws one arc per slice, and a ring for one", () => {
    const s = slices([{ category: "A", cents: 300 }, { category: "B", cents: 100 }]);
    expect(arcs(s, 50, 50, 40, 20)).toHaveLength(2);
    expect(arcs(slices([{ category: "A", cents: 1 }]), 50, 50, 40, 20)[0].path).toContain("A40,40");
  });
  it("finds period bounds and labels", () => {
    expect(periodBounds("2026-12-16", "month")).toEqual({ from: "2026-12-01", to: "2026-12-31", day: "2026-12-01" });
    expect(periodBounds("2026-12-16", "month", -1).from).toBe("2026-11-01");
    expect(periodBounds("2026-02-10", "quarter")).toMatchObject({ from: "2026-01-01", to: "2026-03-31" });
    expect(periodBounds("2026-12-16", "year", -1)).toMatchObject({ from: "2025-01-01", to: "2025-12-31" });
    expect(periodBounds("2026-12-16", "week")).toMatchObject({ from: "2026-12-14", to: "2026-12-20" });
    expect(periodLabel("2026-10-01", "2026-12-31", "quarter")).toBe("Q4 2026");
    expect(periodLabel("2026-12-01", "2026-12-31", "month")).toBe("Dec 2026");
  });
  it("balances the flow with saved or drawn", () => {
    const f = categoryFlow([{ category: "Pay", cents: 1000 }], [{ category: "Rent", cents: 600 }]);
    expect(f.saved).toBe(400);
    expect(f.sinks.map((s) => s.key)).toEqual(["out:Rent", "saved"]);
    const g = categoryFlow([{ category: "Pay", cents: 500 }], [{ category: "Rent", cents: 600 }]);
    expect(g.drawn).toBe(100);
    expect(g.sources.map((s) => s.key)).toEqual(["in:Pay", "drawn"]);
  });
});

describe("Reports screen", () => {
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === "categories") return args?.income ? [{ category: "Paycheck", cents: 420000 }] : [{ category: "Mortgage", cents: 138500 }, { category: "Groceries", cents: 41000 }];
    if (cmd === "transactions")
      return [
        { id: 1, day: "2026-12-02", payee: "Bank Mortgage", memo: "", amountCents: -138500, category: "Mortgage", account: "Checking", note: "", tags: [], splits: [] },
        { id: 2, day: "2026-12-05", payee: "Market", memo: "", amountCents: -41000, category: "Groceries", account: "Card", note: "", tags: [], splits: [] },
        { id: 3, day: "2026-12-01", payee: "Employer", memo: "", amountCents: 420000, category: "Paycheck", account: "Checking", note: "", tags: [], splits: [] },
      ];
    if (cmd === "business_enabled") return false;
    return undefined;
  });
  it("shows tiles, a donut and the transactions of a picked category", async () => {
    render(Reports, { invoke, today: new Date("2026-12-16T12:00:00Z") });
    expect(await screen.findByText("Dec 2026")).toBeTruthy();
    await screen.findByText("$4,200");
    expect(screen.getByTestId("report-tiles").textContent).toContain("$1,795");
    await fireEvent.click(screen.getByRole("button", { name: /^Groceries/ }));
    expect(screen.getByText("Groceries transactions")).toBeTruthy();
    expect(screen.getByTestId("report-summary").textContent).toContain("1");
    expect(screen.queryByText("Bank Mortgage")).toBeNull();
  });
  it("tells the parent which tab was picked and draws the map", async () => {
    const ontab = vi.fn();
    render(Reports, { invoke, tab: "map", ontab, today: new Date("2026-12-16T12:00:00Z") });
    expect(await screen.findByTestId("flow-map")).toBeTruthy();
    expect(screen.getByTestId("flow-map").textContent).toContain("Saved");
    await fireEvent.click(screen.getByRole("button", { name: "Income" }));
    expect(ontab).toHaveBeenCalledWith("income");
  });
});

describe("three-column map", () => {
  it("pours every source into the middle and out again without overlap", () => {
    const f = categoryFlow([{ category: "Pay", cents: 800 }, { category: "Side", cents: 200 }], [{ category: "Rent", cents: 500 }, { category: "Food", cents: 10 }, { category: "Fun", cents: 10 }]);
    const m = threeColumn(f, 400, 200);
    expect(m.ribbons.filter((r) => r.to === "mid")).toHaveLength(2);
    expect(m.ribbons.filter((r) => r.from === "mid").map((r) => r.to)).toEqual(["out:Rent", "out:Food", "out:Fun", "saved"]);
    const ys = m.right.map((b) => b.labelY);
    for (let i = 1; i < ys.length; i++) expect(ys[i] - ys[i - 1]).toBeGreaterThanOrEqual(16);
  });
});
