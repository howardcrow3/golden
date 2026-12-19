// All accounts: how its rows read and in what order.
import type { PaymentsSeen, ReviewAccount } from "./api";
import { formatCents } from "./money";

const KINDS: Record<string, string> = {
  checking: "Checking",
  savings: "Savings",
  credit: "Credit card",
  investment: "Investment",
  retirement: "Retirement",
  loan: "Loan",
  property: "Property",
  other: "Other",
};

/** The statement's own name for the account ("Roth IRA"), else Golden's kind. */
export function kindName(a: Pick<ReviewAccount, "kind" | "kindLabel">): string {
  return a.kindLabel ?? KINDS[a.kind] ?? a.kind;
}

/** Accounts that need a look first, then by institution and name. */
export function needsFirst(rows: ReviewAccount[]): ReviewAccount[] {
  return [...rows].sort(
    (a, b) =>
      Number(!a.needs) - Number(!b.needs) ||
      (a.institution ?? "").localeCompare(b.institution ?? "") ||
      a.name.localeCompare(b.name),
  );
}

/** A debt known only from payments, in words: "Paid $2,100 monthly (4 seen, last 2026-11-05). Balance unknown." */
export function paymentsLine(p: PaymentsSeen | null | undefined): string | null {
  if (!p) return null;
  const amount = formatCents(p.typicalCents, { whole: p.typicalCents % 100 === 0 });
  const how = p.cadence === "seen once" ? `once, on ${p.lastDay}` : `${p.cadence} (${p.count} seen, last ${p.lastDay})`;
  return `Paid ${amount} ${how}. Balance unknown.`;
}
