// All accounts: how its rows read and in what order.
import type { ReviewAccount } from "./api";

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
