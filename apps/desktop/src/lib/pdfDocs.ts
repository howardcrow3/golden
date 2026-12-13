import type { CategoryRow, CloseReport, PdfDoc, QuickPlanResult, TaxEstimate, TaxRequest } from "./api";
import { formatCents, formatPercent } from "./money";

const money = (c: number) => formatCents(c, { whole: true });
const NOT_ADVICE = "Golden's figures are educational estimates, not financial, tax or legal advice.";

/** The retirement plan, the same content as the HTML report. */
export function planPdf(r: QuickPlanResult, when: string): PdfDoc {
  return {
    title: "Golden retirement plan",
    subtitle: `Prepared ${when}`,
    blocks: [
      { type: "big", text: `${formatPercent(r.successRate, 0)} chance the money lasts to ${r.horizonAge}` },
      { type: "paragraph", text: `Middle outcome ${money(r.p50Cents)} at the end; a rough decade ${money(r.p10Cents)}, a good decade ${money(r.p90Cents)}.` },
      ...(r.depletedYear ? [{ type: "paragraph" as const, text: `On the average path the money runs out in ${r.depletedYear}.` }] : []),
      { type: "heading", text: "Year by year" },
      { type: "table", columns: ["Year", "Age", "Balance", "Spending", "Taxes"], rows: r.years.map((y) => [String(y.year), String(y.age), money(y.balanceCents), money(y.spendingCents), money(y.taxesCents)]) },
      { type: "note", text: `Assumes ${formatPercent(r.realReturn)} real return, ${formatPercent(r.volatility)} volatility, Social Security at ${r.ssClaimAge}. Amounts are in today's dollars. ${NOT_ADVICE}` },
    ],
  };
}

/** A month's income, spending, open checks and spending by category. */
export function monthPdf(r: CloseReport, cats: CategoryRow[], when: string): PdfDoc {
  const rate = r.incomeCents > 0 ? `, ${Math.round((r.netCents / r.incomeCents) * 100)}% of income kept` : "";
  return {
    title: `Month summary, ${r.month}`,
    subtitle: `${r.closed ? "Closed" : "Open"} month · prepared ${when}`,
    blocks: [
      { type: "table", columns: ["", "Amount"], rows: [["Income", money(r.incomeCents)], ["Spending", money(r.spendingCents)], ["Net", money(r.netCents) + rate]] },
      { type: "paragraph", text: r.summary },
      ...(cats.length ? [{ type: "heading" as const, text: "Spending by category" }, { type: "table" as const, columns: ["Category", "Spent"], rows: cats.map((c) => [c.category, money(c.cents)]) }] : []),
      ...(r.issues.length ? [{ type: "heading" as const, text: "Still to check" }, ...r.issues.map((i) => ({ type: "paragraph" as const, text: `• ${i.text}` }))] : []),
      { type: "note", text: `${r.count} transactions. Transfers between your own accounts are left out. ${NOT_ADVICE}` },
    ],
  };
}

const FILING: Record<TaxRequest["filing"], string> = {
  single: "Single",
  married_joint: "Married filing jointly",
  married_separate: "Married filing separately",
  head_of_household: "Head of household",
};

/** The tax estimate for the wages and filing status entered. */
export function taxPdf(req: TaxRequest, t: TaxEstimate, when: string): PdfDoc {
  return {
    title: "Tax estimate",
    subtitle: `${FILING[req.filing]}, ${req.state.toUpperCase()}, wages ${money(req.wagesCents)} · prepared ${when}`,
    blocks: [
      { type: "big", text: `${money(t.totalCents)}, ${formatPercent(t.effectiveRate)} of wages` },
      {
        type: "table",
        columns: ["Tax", "Amount"],
        rows: [
          ["Federal income tax", money(t.federalCents)],
          [`State income tax${t.stateIsEstimate ? " (estimate)" : ""}`, money(t.stateCents)],
          ["Social Security and Medicare", money(t.ficaCents)],
          ["Total", money(t.totalCents)],
        ],
      },
      { type: "paragraph", text: `Your federal tax bracket is ${formatPercent(t.marginalRate, 0)}.` },
      { type: "note", text: `2026 rules. ${NOT_ADVICE}` },
    ],
  };
}
