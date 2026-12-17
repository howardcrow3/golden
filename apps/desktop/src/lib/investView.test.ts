import { describe, expect, it } from "vitest";
import { averageFee, codeOf, holdingGroups, investTiles, mixRows } from "./investView";
import type { Checkup, Holding } from "./api";

const h = (name: string, dollars: number, cls: Holding["class"], bp = 0, extra: Partial<Holding> = {}): Holding => ({ name, valueCents: dollars * 100, class: cls, expenseBp: bp, singleStock: false, ...extra });
const holdings = [h("Total Stock Market", 6000, "stock", 3, { ticker: "vti", shares: 20 }), h("Apple", 1000, "stock", 0, { singleStock: true }), h("Bond Index", 2000, "bond", 5), h("Settlement fund", 1000, "cash", 10)];
const checkup: Checkup = {
  totalCents: 1_000_000, mix: [{ class: "stock", share: 0.7, target: 0.6 }, { class: "bond", share: 0.2, target: 0.35 }, { class: "cash", share: 0.1, target: 0.05 }, { class: "other", share: 0, target: 0 }],
  stockGap: 0.1, weightedFee: 0.0003, yearlyFeeCents: 300, feeCost20yCents: 9000, flags: [],
};

describe("investView", () => {
  it("weights the fee by value", () => expect(averageFee(holdings)).toBeCloseTo((6000 * 0.0003 + 2000 * 0.0005 + 1000 * 0.001) / 10000));
  it("gives the mix with targets, dropping empty classes", () => {
    expect(mixRows(holdings, checkup)).toEqual([
      { class: "stock", share: 0.7, target: 0.6 }, { class: "bond", share: 0.2, target: 0.35 }, { class: "cash", share: 0.1, target: 0.05 },
    ]);
  });
  it("makes four tiles with Invested as the one dark tile", () => {
    const returns = { years: [{ year: 2025, startCents: 1, endCents: 2, addedCents: 1_400_000, gainCents: 5_830_000, returnRate: 0.105, sp500Rate: null }], yoursTotal: null, sp500Total: null, dataThrough: 2025 };
    const t = investTiles(holdings, returns, checkup, "moderate");
    expect(t.filter((x) => x.inverse).map((x) => x.key)).toEqual(["total"]);
    expect(t[0]).toMatchObject({ value: "$10,000", note: "across 4 holdings" });
    expect(t[1]).toMatchObject({ value: "+10.5%", label: "Return in 2025", note: "+$58,300 after $14,000 added" });
    expect(t[2]).toMatchObject({ value: "0.04%", note: "$4 a year" });
    expect(t[3]).toMatchObject({ value: "70%", note: "10 pts over your moderate target", noteTone: "warn" });
  });
  it("asks for a return when none is entered", () => {
    expect(investTiles(holdings, null, null, "moderate")[1]).toMatchObject({ value: "Not yet" });
  });
  it("groups holdings by type, biggest first, and flags a large single company", () => {
    const g = holdingGroups(holdings);
    expect(g.map((x) => x.title)).toEqual(["Stocks", "Bonds", "Cash"]);
    expect(g[0].items.map((i) => i.code)).toEqual(["VTI", "A"]);
    expect(g[0].items[0].details).toEqual(["20 shares", "0.03% fee"]);
    expect(g[0].items[1].chip).toEqual({ label: "Large", tone: "warn" });
    expect(g[0]).toMatchObject({ total: "$7,000", note: "70% of the total" });
  });
  it("codes cash and names", () => {
    expect(codeOf(h("Settlement fund", 1, "cash"))).toBe("Cash");
    expect(codeOf(h("Freedom Index 2040", 1, "stock"))).toBe("FI");
  });
});
