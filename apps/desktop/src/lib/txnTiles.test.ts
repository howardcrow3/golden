import { describe, expect, it, vi } from "vitest";
import { dayHeading, dayTotal, rangeText, txnTiles } from "./txnTiles";
import type { TxnRow } from "./api";

const r = (id: number, cents: number, category: string | null, extra: Partial<TxnRow> = {}): TxnRow =>
  ({ id, day: "2026-12-01", payee: "X", memo: "", amountCents: cents, category, account: "A", note: "", tags: [], splits: [], ...extra });

describe("txnTiles", () => {
  it("adds up what's shown, leaving hidden lines out", () => {
    const review = vi.fn();
    const t = txnTiles([r(1, 412500, "Salary"), r(2, -8634, "Groceries"), r(3, -1290, null), r(4, -50000, "Transfer", { hidden: true }), r(5, -3899, "Groceries")], 1, review);
    expect(t.map((x) => x.key)).toEqual(["in", "out", "todo", "top"]);
    expect(t[0]).toMatchObject({ value: "$4,125", note: "1 line" });
    expect(t[1]).toMatchObject({ value: "$138", note: "3 lines" });
    expect(t[2]).toMatchObject({ value: "1", label: "Needs a category", action: "Review" });
    t[2].onclick!();
    expect(review).toHaveBeenCalled();
    expect(t[3]).toMatchObject({ value: "$125", label: "Most went to Groceries", note: "91% of money out" });
    expect(t.some((x) => x.inverse)).toBe(false);
  });
  it("says everything is filed and offers no review", () => {
    const t = txnTiles([r(1, -500, "Gas")], 0, () => {});
    expect(t[2]).toMatchObject({ value: "0", note: "Everything is filed" });
    expect(t[2].onclick).toBeUndefined();
  });
  it("is empty with nothing at all", () => expect(txnTiles([], 0)).toEqual([]));
});

describe("rangeText", () => {
  it("names the dates and the count", () => expect(rangeText("2025-12-17", "2026-12-17", 1)).toBe("Dec 17, 2025 to Dec 17, 2026 · 1 transaction"));
});

describe("day headers", () => {
  it("names today, yesterday and older days", () => {
    expect(dayHeading("2026-12-16", "2026-12-16")).toBe("Today · Wed, Dec 16");
    expect(dayHeading("2026-12-15", "2026-12-16")).toBe("Yesterday · Tue, Dec 15");
    expect(dayHeading("2026-12-13", "2026-12-16")).toBe("Sun, Dec 13");
    expect(dayHeading("2025-12-13", "2026-12-16")).toBe("Sat, Dec 13, 2025");
  });
  it("totals a day without hidden lines", () => {
    expect(dayTotal([r(1, 412500, "Salary"), r(2, -8634, "Groceries"), r(3, -50000, "Transfer", { hidden: true })])).toBe("+$4,038.66");
    expect(dayTotal([r(1, -645, null)])).toBe("-$6.45");
  });
});
