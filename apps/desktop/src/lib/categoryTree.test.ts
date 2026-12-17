import { describe, expect, it } from "vitest";
import { applyDrop, barOf, byTop, dropAt, flatOrder, iconOf, keyMove, periodLabel, rollUp, shiftDay, topOf, treeOf, withChildren } from "./categoryTree";

const parents = { Groceries: "Food", "Dining out": "Food", Gas: "Transportation" };

describe("category roll-ups", () => {
  it("adds children into parents and counts each dollar once at the top", () => {
    const t = { Groceries: 100, "Dining out": 50, Food: 5, Gas: 30, Pets: 10 };
    expect(rollUp(t, parents).Food).toBe(155);
    expect(rollUp(t, parents).Groceries).toBe(100);
    const top = byTop(t, parents);
    expect(top).toEqual({ Food: 155, Transportation: 30, Pets: 10 });
    expect(Object.values(top).reduce((a, b) => a + b, 0)).toBe(195);
    expect(topOf("Gas", parents)).toBe("Transportation");
    expect(topOf("Pets", parents)).toBe("Pets");
  });

  it("finds a parent's children for filters and groups names", () => {
    expect(withChildren("Food", parents)).toEqual(["Food", "Dining out", "Groceries"]);
    expect(withChildren("Pets", parents)).toEqual(["Pets"]);
    expect(treeOf(["Groceries", "Pets", "Gas"], parents)).toEqual([
      { name: "Food", children: ["Groceries"] },
      { name: "Pets", children: [] },
      { name: "Transportation", children: ["Gas"] },
    ]);
  });

  it("fills bars and flags overspending", () => {
    expect(barOf({ cents: 50, budgetCents: 100 })).toEqual({ fill: 0.5, over: false });
    expect(barOf({ cents: 150, budgetCents: 100 })).toEqual({ fill: 1, over: true });
    expect(barOf({ cents: 150, budgetCents: null })).toBeNull();
  });

  it("steps periods and labels them", () => {
    expect(shiftDay("2026-12-17", "month", 1)).toBe("2027-01-01");
    expect(shiftDay("2026-03-31", "month", -1)).toBe("2026-02-01");
    expect(shiftDay("2026-12-17", "week", -1)).toBe("2026-12-10");
    expect(shiftDay("2026-12-17", "year", -1)).toBe("2025-12-01");
    expect(periodLabel("2026-12")).toBe("Dec 2026");
    expect(periodLabel("2026-Q4")).toBe("Q4 2026");
    expect(periodLabel("2026-W07")).toBe("Week 7, 2026");
    expect(iconOf("Groceries").icon).not.toBe("tag");
    expect(iconOf("Zzz").icon).toBe("tag");
    expect(iconOf("Zzz").hue).toBe(iconOf("Zzz").hue);
  });
});

describe("drag and drop", () => {
  const tree = () => [
    { name: "Food", children: ["Groceries", "Dining out"] },
    { name: "Fun", children: ["Travel", "Gifts"] },
    { name: "Health", children: [] },
    { name: "Pets", children: [] },
  ];

  it("moves a subcategory between parents, before a sibling", () => {
    const d = dropAt(tree(), "Dining out", "Travel", 0.2);
    expect(d).toEqual({ parent: "Fun", before: "Travel" });
    const t = applyDrop(tree(), "Dining out", d!);
    expect(t[0].children).toEqual(["Groceries"]);
    expect(t[1].children).toEqual(["Dining out", "Travel", "Gifts"]);
  });

  it("drops onto the middle of a plain category to make it a parent", () => {
    const d = dropAt(tree(), "Dining out", "Health", 0.5);
    expect(d).toEqual({ parent: "Health", before: null });
    const t = applyDrop(tree(), "Dining out", d!);
    expect(t.find((x) => x.name === "Health")!.children).toEqual(["Dining out"]);
  });

  it("moves a subcategory out to the top level above a parent", () => {
    const d = dropAt(tree(), "Gifts", "Food", 0.1);
    expect(d).toEqual({ parent: null, before: "Food" });
    expect(flatOrder(applyDrop(tree(), "Gifts", d!))).toEqual(["Gifts", "Food", "Groceries", "Dining out", "Fun", "Travel", "Health", "Pets"]);
  });

  it("keeps a parent with subcategories at the top level", () => {
    expect(dropAt(tree(), "Food", "Health", 0.5)).toEqual({ parent: null, before: "Health" });
    expect(applyDrop(tree(), "Food", { parent: "Health", before: null })).toEqual(tree());
    expect(dropAt(tree(), "Food", "Travel", 0.2)).toEqual({ parent: null, before: "Fun" });
    expect(dropAt(tree(), "Food", "Food", 0.5)).toBeNull();
  });

  it("moves with the keyboard: up, down, in and out", () => {
    expect(keyMove(tree(), "Dining out", "up")).toEqual({ parent: "Food", before: "Groceries" });
    expect(keyMove(tree(), "Groceries", "down")).toEqual({ parent: "Food", before: null });
    expect(keyMove(tree(), "Travel", "out")).toEqual({ parent: null, before: "Health" });
    expect(keyMove(tree(), "Pets", "in")).toEqual({ parent: "Health", before: null });
    expect(keyMove(tree(), "Food", "in")).toBeNull();
    expect(keyMove(tree(), "Food", "up")).toBeNull();
  });
});
