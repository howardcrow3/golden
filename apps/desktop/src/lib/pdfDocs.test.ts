import { describe, expect, it } from "vitest";
import { monthPdf, taxPdf } from "./pdfDocs";

describe("PDF documents", () => {
  it("summarises a month with savings rate, categories and open checks", () => {
    const d = monthPdf(
      { month: "2026-11", closed: false, finished: true, incomeCents: 500_000, spendingCents: 400_000, netCents: 100_000, count: 42, issues: [{ kind: "uncategorized", text: "3 lines need a category." }], summary: "You spent less than last month." } as never,
      [{ category: "Groceries", cents: 61_000 }],
      "December 1, 2026",
    );
    expect(d.title).toBe("Month summary, 2026-11");
    const first = d.blocks[0] as { rows: string[][] };
    expect(first.rows[2]).toEqual(["Net", "$1,000, 20% of income kept"]);
    expect(JSON.stringify(d.blocks)).toContain("Groceries");
    expect(JSON.stringify(d.blocks)).toContain("• 3 lines need a category.");
  });
  it("lays out a tax estimate with the filing status in words", () => {
    const d = taxPdf(
      { wagesCents: 15_000_000, filing: "married_joint", state: "tx" },
      { federalCents: 1_600_000, stateCents: 0, ficaCents: 1_147_500, totalCents: 2_747_500, effectiveRate: 0.183, marginalRate: 0.22, stateIsEstimate: false },
      "today",
    );
    expect(d.subtitle).toContain("Married filing jointly, TX, wages $150,000");
    expect(JSON.stringify(d.blocks)).toContain("bracket is 22%");
  });
});
