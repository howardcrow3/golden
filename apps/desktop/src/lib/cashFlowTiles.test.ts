import { describe, expect, it } from "vitest";
import { byTitle, cashFlowTiles, periodLabel, shares } from "./cashFlowTiles";

const row = (period: string, inc: number, out: number, count = 3) => ({ period, incomeCents: inc, spendingCents: out, netCents: inc - out, count });

describe("cashFlowTiles", () => {
  it("adds up the periods with activity and names the worst short one", () => {
    const t = cashFlowTiles([row("2026-06", 0, 0, 0), row("2026-07", 500000, 690000), row("2026-08", 800000, 300000)], "month");
    expect(t.map((x) => x.key)).toEqual(["in", "out", "kept", "black"]);
    expect(t[0].value).toBe("$13,000");
    expect(t[0].note).toBe("over 2 months");
    expect(t[1].note).toBe("76% of what came in");
    expect(t[2]).toMatchObject({ inverse: true, value: "$3,100", label: "You kept", note: "24% of what came in" });
    expect(t[3]).toMatchObject({ value: "1 of 2", label: "Months in the black", note: "Jul '26 ran $1,900 short", noteTone: "warn" });
  });
  it("has exactly one dark tile", () => {
    expect(cashFlowTiles([row("2026-08", 100, 50)], "week").filter((x) => x.inverse)).toHaveLength(1);
  });
  it("says so when more went out than came in", () => {
    const t = cashFlowTiles([row("2026-08", 100000, 150000)], "month");
    expect(t[2].label).toBe("You spent more than came in");
    expect(t[3].note).toBe("Aug '26 ran $500 short");
  });
  it("is empty with no activity", () => {
    expect(cashFlowTiles([row("2026-08", 0, 0, 0)], "month")).toEqual([]);
  });
});

describe("byTitle and shares", () => {
  it("titles the chart by grain", () => expect(byTitle("quarter")).toBe("Quarter by quarter"));
  it("gives whole-percent shares, ignoring refunds", () => {
    const s = shares([{ category: "A", cents: 300 }, { category: "B", cents: 100 }, { category: "C", cents: -50 }]);
    expect([s.get("A"), s.get("B"), s.get("C")]).toEqual([75, 25, 0]);
  });
});

describe("periodLabel", () => {
  it("shortens months and leaves other grains alone", () => {
    expect(periodLabel("2026-01", "month")).toBe("Jan '26");
    expect(periodLabel("2026-Q1", "quarter")).toBe("2026-Q1");
  });
});
