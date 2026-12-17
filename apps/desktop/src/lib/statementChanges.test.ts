import { describe, expect, it } from "vitest";
import { accountDetail, accountHeading, longDate, personLine, summary } from "./statementChanges";
import type { AccountChange, StatementChanges } from "./api";

const acct = (o: Partial<AccountChange> = {}): AccountChange => ({
  accountId: 1, name: "Fidelity Brokerage 0645", kind: "Brokerage", last4: "0645", created: true, owner: "Alex Sample",
  valueCents: 5_123_456, valueDay: "2026-01-31", holdings: 3, read: 6, added: 4, duplicates: 2, problem: null, ...o,
});

describe("statement changes in words", () => {
  it("says what happened to an account", () => {
    expect(accountHeading(acct())).toBe("New account: Fidelity Brokerage 0645 (Alex Sample)");
    expect(accountHeading(acct({ created: false, owner: null }))).toBe("Updated: Fidelity Brokerage 0645");
    expect(accountDetail(acct())).toBe(
      "value $51,234.56 on January 31, 2026 · 3 holdings · 6 transactions read: 4 new, 2 already in Golden, not counted again",
    );
    expect(accountDetail(acct({ valueCents: null, holdings: 0, read: 0 }))).toBe("value kept from a newer statement · no transactions this period");
  });

  it("names people who aren't in Family yet", () => {
    expect(personLine({ name: "Jordan Sample", role: "beneficiary", accounts: ["Fidelity Brokerage 0645", "Fidelity Roth IRA 2388"] })).toBe(
      "Jordan Sample is named as beneficiary on Fidelity Brokerage 0645 and Fidelity Roth IRA 2388 and isn't in Family yet.",
    );
  });

  it("sums up the whole statement", () => {
    const c: StatementChanges = { id: "x", institution: "Fidelity", periodEnd: "2026-01-31", people: [], accounts: [acct(), acct({ created: false, added: 1, duplicates: 0 })] };
    expect(summary(c)).toBe("2 accounts: 1 new, 1 updated · 5 new transactions, 2 already in Golden");
  });

  it("writes dates out", () => {
    expect(longDate("2026-01-31")).toBe("January 31, 2026");
    expect(longDate(null)).toBe("");
  });
});
