import { describe, expect, it } from "vitest";
import { budgetGroups, budgetTiles, overall } from "./budgetView";

const row = (category: string, budgetCents: number, spentCents: number) => ({ category, budgetCents, spentCents, remainingCents: budgetCents - spentCents });

describe("budgetTiles", () => {
  it("spreads what's left over the days left in the month, as the one dark tile", () => {
    // Dec 17: 15 days left counting today. $1,500 left is $100 a day.
    const t = budgetTiles([row("Total", 300000, 150000), row("Dining", 60000, 86000), row("Gas", 48000, 18200)], {}, "month", "2026-12-17", 1420000);
    expect(t.map((x) => x.key)).toEqual(["left", "budgeted", "spent", "over"]);
    expect(t[0]).toMatchObject({ inverse: true, value: "$100 a day", label: "Left to spend", note: "for the 15 days left in December" });
    expect(t.filter((x) => x.inverse)).toHaveLength(1);
    expect(t[1].note).toBe("$14,200 income expected");
    expect(t[2].note).toBe("50% with 55% of the month gone");
    expect(t[3]).toMatchObject({ value: "1", label: "Category over budget", note: "Dining", noteTone: "danger" });
  });
  it("adds categories once each when there is no overall budget", () => {
    const parents = { Groceries: "Food" };
    expect(overall([row("Food", 50000, 20000), row("Groceries", 30000, 15000), row("Gas", 10000, 5000)], parents)).toEqual({ budgetCents: 60000, spentCents: 25000, remainingCents: 35000 });
  });
  it("shows what's left for the year in the year view", () => {
    const t = budgetTiles([row("Total", 1200000, 1300000)], {}, "year", "2026-12-17", null);
    expect(t[0]).toMatchObject({ value: "$1,000", label: "Over budget this year" });
  });
  it("has no tiles without a budget", () => {
    expect(budgetTiles([], {}, "month", "2026-12-17", null)).toEqual([]);
  });
});

describe("budgetGroups", () => {
  it("makes a group per parent with subcategories, then the rest", () => {
    const g = budgetGroups([row("Total", 1, 1), row("Food", 50000, 60000), row("Groceries", 30000, 15000), row("Dining out", 20000, 45000), row("Gas", 10000, 5000)], { Groceries: "Food", "Dining out": "Food" }, "month");
    expect(g.map((x) => x.title)).toEqual(["Food", "Other categories"]);
    expect(g[0]).toMatchObject({ total: "$600 of $500", note: "$100 over", noteTone: "danger" });
    expect(g[0].items.map((i) => i.title)).toEqual(["Groceries", "Dining out"]);
    expect(g[0].items[1]).toMatchObject({ chip: { label: "Over", tone: "danger" }, amountNote: "$250 over" });
    expect(g[1].items.map((i) => i.title)).toEqual(["Gas"]);
  });
  it("calls the only group Categories", () => {
    expect(budgetGroups([row("Gas", 100, 50)], {}, "month")[0].title).toBe("Categories");
  });
});
