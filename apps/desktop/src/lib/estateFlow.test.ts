import { describe, expect, it } from "vitest";
import { estateColumns, insights, layoutColumns, shortMoney } from "./estateFlow";
import { sampleEstate } from "./estateFixture";
import { setHideAmounts } from "./money";

describe("estate flow", () => {
  it("builds four columns that each add up", () => {
    const r = sampleEstate().report;
    const { columns, links } = estateColumns(r);
    expect(columns.map((c) => c.length)).toEqual([1, 4, 7, 2]);
    expect(columns[1].map((n) => n.key)).toEqual(["deferred", "taxable", "real", "cash"]);
    const sum = (c: { cents: number }[]) => c.reduce((s, n) => s + n.cents, 0);
    expect(sum(columns[1])).toBe(r.grossCents);
    expect(sum(columns[2])).toBe(r.grossCents);
    expect(sum(columns[3])).toBe(columns[2].find((n) => n.key === "heirs")!.cents);
    expect(links.filter((l) => l.from === "gross")).toHaveLength(4);
  });

  it("lays out nodes inside the area with ribbons that start and end on their nodes", () => {
    const { columns, links } = estateColumns(sampleEstate().report);
    const l = layoutColumns(columns, links, 800, 400);
    expect(l.ribbons).toHaveLength(links.length);
    for (const n of l.nodes) {
      expect(n.y).toBeGreaterThanOrEqual(0);
      expect(n.y + n.h).toBeLessThanOrEqual(400.5);
    }
    // Labels never sit closer than the label gap within a column.
    for (const col of [0, 1, 2, 3]) {
      const ys = l.nodes.filter((n) => n.col === col).map((n) => n.labelY);
      ys.slice(1).forEach((y, i) => expect(y - ys[i]).toBeGreaterThanOrEqual(33.9));
    }
    expect(l.ribbons.every((r) => r.path.startsWith("M"))).toBe(true);
  });

  it("writes short amounts and hides them on request", () => {
    expect(shortMoney(432_000_000)).toBe("$4.32M");
    expect(shortMoney(56_430_000)).toBe("$564K");
    expect(shortMoney(694_000)).toBe("$6,940");
    expect(shortMoney(10_000_000_000)).toBe("$100M");
    setHideAmounts(true);
    expect(shortMoney(432_000_000)).toBe("$•••••");
    setHideAmounts(false);
  });

  it("explains the estate in plain words", () => {
    const r = sampleEstate().report;
    const cards = insights(r, shortMoney, (x) => `${Math.round(x * 100)}%`);
    const keys = cards.map((c) => c.key);
    expect(keys.slice(0, 3)).toEqual(["intended", "charity", "saved"]);
    expect(cards[0].text).toBe("Your heirs receive 84% of their intended portion.");
    expect(cards[1].text).toContain("$863K to charity");
    expect(keys).toContain("noEstateTax");
    expect(keys).toContain("secure");
    expect(keys).not.toContain("roth");
    expect(insights({ ...r, grossCents: 0 }, shortMoney, String)).toEqual([]);
  });
});
