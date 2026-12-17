// Plain words for what an investment statement changed, for the Documents screen.
import type { AccountChange, PersonSuggestion, StatementChanges } from "./api";
import { formatCents } from "./money";

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** "2026-01-31" -> "January 31, 2026". */
export function longDate(day: string | null | undefined): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day ?? "");
  if (!m) return day ?? "";
  return `${MONTHS[Number(m[2]) - 1]} ${Number(m[3])}, ${m[1]}`;
}

function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** "New account" or "Updated", the account, and its owner. */
export function accountHeading(c: AccountChange): string {
  return `${c.created ? "New account" : "Updated"}: ${c.name}${c.owner ? ` (${c.owner})` : ""}`;
}

/** What happened to the account's value, holdings and transactions. */
export function accountDetail(c: AccountChange): string {
  const parts: string[] = [];
  if (c.valueCents != null) parts.push(`value ${formatCents(c.valueCents)} on ${longDate(c.valueDay)}`);
  else parts.push("value kept from a newer statement");
  if (c.holdings) parts.push(plural(c.holdings, "holding"));
  if (c.read) {
    const bits = [`${c.added} new`];
    if (c.duplicates) bits.push(`${c.duplicates} already in Golden, not counted again`);
    parts.push(`${plural(c.read, "transaction")} read: ${bits.join(", ")}`);
  } else {
    parts.push("no transactions this period");
  }
  if (c.problem) parts.push(c.problem);
  return parts.join(" · ");
}

/** "Jordan Sample is named as beneficiary on Fidelity Brokerage 0645." */
export function personLine(p: PersonSuggestion): string {
  return `${p.name} is named as ${p.role} on ${p.accounts.join(" and ")} and isn't in Family yet.`;
}

/** One line for the whole statement: "3 accounts: 2 new, 1 updated · 9 new transactions, 0 already in Golden". */
export function summary(c: StatementChanges): string {
  const made = c.accounts.filter((a) => a.created).length;
  const updated = c.accounts.length - made;
  const added = c.accounts.reduce((n, a) => n + a.added, 0);
  const dup = c.accounts.reduce((n, a) => n + a.duplicates, 0);
  const acct = [made ? `${made} new` : "", updated ? `${updated} updated` : ""].filter(Boolean).join(", ");
  return `${plural(c.accounts.length, "account")}: ${acct} · ${plural(added, "new transaction")}${dup ? `, ${dup} already in Golden` : ""}`;
}
