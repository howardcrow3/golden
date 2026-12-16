import { describe, expect, it } from "vitest";
import type { YearPoint } from "./api";
import { chartCsv, layout, loadCharts, removeChart, sameKind, saveCharts, SERIES, shortMoney, STARTER_CHARTS, upsertChart, yearDetail } from "./planCharts";
import { setHideAmounts } from "./money";

const yp = (year: number, age: number, balance: number, extra: Partial<YearPoint> = {}): YearPoint => ({
  year, age, balanceCents: balance, spendingCents: 6_000_000, taxesCents: 1_000_000,
  p10Cents: balance / 2, p50Cents: balance, p90Cents: balance * 2,
  agiCents: 8_000_000, incomeTaxCents: 800_000, marginalRate: 0.22,
  earnedCents: 9_000_000, socialSecurityCents: 0, withdrawalsCents: 0, rmdCents: 0, medicareCents: 0, ...extra,
});
const years = [yp(2026, 60, 100_000_000), yp(2027, 61, 110_000_000, { withdrawalsCents: 4_000_000 }), yp(2028, 62, 120_000_000)];

function memStore() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
}

describe("planCharts", () => {
  it("lists every figure once, with the starter charts using known figures", () => {
    const keys = SERIES.map((s) => s.key);
    expect(new Set(keys).size).toBe(keys.length);
    for (const c of STARTER_CHARTS) expect(sameKind(c.keys)).toEqual(c.keys);
  });

  it("keeps money and rates apart", () => {
    expect(sameKind(["balance", "marginal", "spending"])).toEqual(["balance", "spending"]);
    expect(sameKind(["effective", "balance"])).toEqual(["effective"]);
  });

  it("lays out lines across the full width and scales to the largest value", () => {
    const g = layout(years, ["balance"], "line", 400, 200);
    expect(g.max).toBe(120_000_000);
    const pts = g.lines[0].points.split(" ").map((p) => p.split(",").map(Number));
    expect(pts[0][0]).toBe(56);
    expect(pts[2][1]).toBeLessThan(pts[0][1]);
  });

  it("stacks bars so the top reaches the year's total", () => {
    const g = layout(years, ["earned", "withdrawals"], "stacked", 400, 200);
    expect(g.max).toBe(13_000_000);
    const y2027 = g.bars.filter((b) => b.year === 2027);
    expect(y2027).toHaveLength(2);
    expect(Math.min(...y2027.map((b) => b.y))).toBeCloseTo(10, 5);
  });

  it("saves, replaces and removes charts by name", () => {
    const s = memStore();
    let list = upsertChart([], { name: " Mine ", keys: ["balance"], type: "line" });
    list = upsertChart(list, { name: "mine", keys: ["taxes"], type: "bars" });
    expect(list).toEqual([{ name: "mine", keys: ["taxes"], type: "bars" }]);
    expect(upsertChart(list, { name: "", keys: ["taxes"], type: "bars" })).toBe(list);
    saveCharts(list, s);
    expect(loadCharts(s)).toEqual(list);
    expect(removeChart(list, "mine")).toEqual([]);
  });

  it("ignores a damaged or unknown saved chart", () => {
    const s = memStore();
    s.setItem("golden.planCharts", "not json");
    expect(loadCharts(s)).toEqual([]);
    s.setItem("golden.planCharts", JSON.stringify([{ name: "x", keys: ["nope"], type: "line" }]));
    expect(loadCharts(s)).toEqual([]);
  });

  it("describes one year with its withdrawal rate and what is left over", () => {
    const d = yearDetail(years, 1)!;
    expect(d.year).toBe(2027);
    expect(d.startBalanceCents).toBe(100_000_000);
    expect(d.withdrawalRate).toBeCloseTo(0.04);
    expect(d.incomeTotal).toBe(13_000_000);
    expect(d.leftOverCents).toBe(13_000_000 - 6_000_000 - 1_000_000);
    expect(d.effectiveRate).toBeCloseTo(0.1);
    expect(yearDetail(years, 0)!.withdrawalRate).toBeNull();
    expect(yearDetail(years, 9)).toBeNull();
  });

  it("copies the chart as CSV in dollars and percent", () => {
    const csv = chartCsv(years.slice(0, 2), ["balance", "marginal"]).split("\n");
    expect(csv[0]).toBe("Year,Age,Savings and investments ($),Tax rate on the next dollar (%)");
    expect(csv[1]).toBe("2026,60,1000000.00,22.00");
    expect(csv).toHaveLength(3);
  });

  it("writes short axis labels and hides them when amounts are hidden", () => {
    expect(shortMoney(123_456_789)).toBe("$1.2M");
    expect(shortMoney(35_000_000)).toBe("$350k");
    expect(shortMoney(-90_000)).toBe("-$900");
    setHideAmounts(true);
    expect(shortMoney(35_000_000)).toBe("$•••");
    setHideAmounts(false);
  });
});
