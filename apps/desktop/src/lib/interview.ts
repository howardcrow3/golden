import type { Prefill } from "./api";
import { formatCents } from "./money";
import { newPerson, newStream, type Form } from "./household";

export const STEPS = ["People", "Where you live", "What you have", "What comes in", "What goes out", "When to stop"] as const;
export type Step = (typeof STEPS)[number];

const dollars = (c: number) => formatCents(c, { whole: true }).replace("$", "");

/** A wages stream that runs until the person retires, as the plan's pay for them. */
function isPay(s: Form["streams"][number]): boolean {
  return (s.kind === "" || s.kind === "wages") && s.start === "" && s.end === "";
}

/** Index of person `i`'s pay stream, or -1. */
export function findPay(f: Form, i: number): number {
  return f.streams.findIndex((s) => s.person === i && isPay(s));
}

/** Index of person `i`'s pay stream, adding one when they have none. */
export function payIndex(f: Form, i: number): number {
  const at = findPay(f, i);
  if (at >= 0) return at;
  f.streams.push({ ...newStream(false, new Date().getFullYear()), label: "Pay", person: i });
  return f.streams.length - 1;
}

/**
 * Where the interview starts. Your own saved household is kept as it is. The example's made-up
 * people, pay and spending are cleared, and balances and spending come from your accounts and
 * statements when Golden has them, so most answers are a confirmation.
 */
export function startForm(current: Form, example: boolean, prefill: Prefill | null): Form {
  const f: Form = JSON.parse(JSON.stringify(current));
  if (example) {
    f.people = [newPerson()];
    f.streams = [];
    f.spending = "";
    f.cash = f.taxable = f.traditional = f.roth = "0";
    f.events = [];
    f.children = [];
    f.home = null;
  }
  if (prefill && (example || isZero(f))) {
    const any = prefill.cashCents + prefill.taxableCents + prefill.traditionalCents + prefill.rothCents > 0;
    if (any) {
      f.cash = dollars(prefill.cashCents);
      f.taxable = dollars(prefill.taxableCents);
      f.traditional = dollars(prefill.traditionalCents);
      f.roth = dollars(prefill.rothCents);
    }
  }
  if (prefill?.spendingCents && (example || f.spending.trim() === "" || f.spending.trim() === "0")) {
    f.spending = dollars(prefill.spendingCents);
  }
  return f;
}

function isZero(f: Form): boolean {
  return [f.cash, f.taxable, f.traditional, f.roth].every((v) => v.replace(/[,\s$]/g, "") === "0" || v.trim() === "");
}

/** What is still needed before the plan can run, in words; empty when it can. */
export function missing(f: Form): string[] {
  const out: string[] = [];
  f.people.forEach((p, i) => {
    const who = p.name.trim() || (i === 0 ? "you" : "your partner");
    if (!/^\d{4}-\d{2}-\d{2}$/.test(p.birthDate.trim())) out.push(`a birth date for ${who}`);
  });
  if (!/^[A-Za-z]{2}$/.test(f.state.trim())) out.push("your state");
  if (f.spending.trim() === "") out.push("what you spend a year");
  return out;
}
