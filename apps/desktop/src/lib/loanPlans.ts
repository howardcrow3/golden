import type { LoanCandidate, LoanPlanOption, StudentLoanRow } from "./api";
import { formatCents, parseDollars } from "./money";

/** The 2026-27 Direct Loan rate for undergraduates, used when no rate is given. */
export const DEFAULT_RATE_BP = 652;

/** Repayment plans as of December 2026, with what each one means in a sentence. */
export const PLANS: { key: string; label: string; blurb: string; idr: boolean }[] = [
  { key: "standard", label: "Standard (10 years)", blurb: "Same payment every month for 10 years. Counts for PSLF. For loans made before July 2026.", idr: false },
  { key: "tiered_standard", label: "Tiered Standard (10 to 25 years)", blurb: "For loans made from July 2026: fixed payments over 10, 15, 20 or 25 years depending on what you owe. Does not count for PSLF.", idr: false },
  { key: "graduated", label: "Graduated (10 years)", blurb: "Starts lower and rises every two years; paid off in 10 years.", idr: false },
  { key: "extended", label: "Extended (25 years)", blurb: "Smaller fixed payments over 25 years; more interest overall.", idr: false },
  { key: "rap", label: "Repayment Assistance Plan (RAP)", blurb: "1% to 10% of your AGI, at least $10 a month, less $50 a month per dependent. Unpaid interest is waived. What is left after 30 years is forgiven (taxable).", idr: true },
  { key: "ibr", label: "Income-Based (IBR), loans from July 2014", blurb: "10% of income above 150% of the poverty line, never more than the 10-year payment. Forgiven after 20 years (taxable).", idr: true },
  { key: "ibr_old", label: "Income-Based (IBR), older loans", blurb: "15% of income above 150% of the poverty line. Forgiven after 25 years (taxable).", idr: true },
  { key: "paye", label: "Pay As You Earn (PAYE)", blurb: "10% of income above 150% of the poverty line. Closes July 1, 2028, when Golden moves the loan to RAP, keeping your payments made.", idr: true },
  { key: "icr", label: "Income-Contingent (ICR)", blurb: "20% of income above the poverty line. Closes July 1, 2028, when Golden moves the loan to RAP.", idr: true },
  { key: "private", label: "Private loan or set payment", blurb: "The payment you enter, or paid off evenly over the months left.", idr: false },
];

export function planLabel(key: string): string {
  return PLANS.find((p) => p.key === key)?.label ?? key;
}

export function isIncomeDriven(key: string): boolean {
  return PLANS.find((p) => p.key === key)?.idr ?? false;
}

/** A new loan, from a balance-sheet debt when given, with labelled defaults for everything else. */
export function newLoan(c?: LoanCandidate): StudentLoanRow {
  return {
    name: c?.name ?? "Student loans",
    person: 0,
    balanceCents: c?.balanceCents ?? 0,
    ...(c?.rateBp != null ? { rateBp: c.rateBp } : {}),
    plan: "standard",
    ...(c?.paymentCents ? { paymentCents: c.paymentCents } : {}),
    ...(c?.monthsLeft ? { monthsLeft: c.monthsLeft } : {}),
    ...(c ? { account: c.name } : {}),
  };
}

/** The plan in the comparison that costs least overall (payments plus tax on forgiveness). */
export function cheapest(options: LoanPlanOption[]): string | null {
  const ok = options.filter((o) => o.paidOffYear != null || o.forgivenYear != null);
  if (ok.length === 0) return null;
  return ok.reduce((a, b) => (b.costCents < a.costCents ? b : a)).plan;
}

/** When the loan ends, in words. */
export function endsText(o: { paidOffYear: number | null; forgivenYear: number | null; forgivenBy: string | null; forgivenCents: number }): string {
  if (o.forgivenYear != null) {
    const how = o.forgivenBy === "pslf" ? "PSLF, tax-free" : "taxable";
    return `${formatCents(o.forgivenCents, { whole: true })} forgiven in ${o.forgivenYear} (${how})`;
  }
  if (o.paidOffYear != null) return `Paid off in ${o.paidOffYear}`;
  return "Still owing after 40 years";
}

/** Dollars typed into a loan field as cents; empty gives undefined. */
export function centsOrUndefined(text: string, label: string): number | undefined {
  const t = text.trim();
  if (!t) return undefined;
  const c = parseDollars(t);
  if (c === null || c < 0) throw new Error(`${label}: enter a dollar amount, or leave it empty.`);
  return c;
}

/** A percentage rate typed as text, as hundredths of a percent; empty gives undefined. */
export function rateOrUndefined(text: string): number | undefined {
  const t = text.trim().replace(/%$/, "");
  if (!t) return undefined;
  const n = Number(t);
  if (!Number.isFinite(n) || n < 0 || n > 30) throw new Error("Rate: enter a percentage from 0 to 30, like 6.5.");
  return Math.round(n * 100);
}

/** A whole number typed as text; empty gives undefined. */
export function intOrUndefined(text: string, label: string, min: number, max: number): number | undefined {
  const t = text.trim();
  if (!t) return undefined;
  const n = Number(t);
  if (!Number.isInteger(n) || n < min || n > max) throw new Error(`${label}: enter a whole number from ${min} to ${max}, or leave it empty.`);
  return n;
}
