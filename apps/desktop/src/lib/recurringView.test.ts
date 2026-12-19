import { describe, expect, it } from "vitest";
import { recurringGroups, recurringTiles, shortDate } from "./recurringView";

const rows = [
  { payee: "RENT PAYMENT", cadence: "monthly", typicalCents: -150000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: -1800000 },
  { payee: "Paypal *Netflix.com 402-935-7733 Ca Authid:204472vcc", cadence: "monthly", typicalCents: -1549, timesSeen: 6, lastSeen: "2026-11-14", nextExpected: "2026-11-24", yearlyCents: -18588 },
  { payee: "Debit JPMorgan Chase Ext Trnsfr", cadence: "monthly", typicalCents: -61606, timesSeen: 6, lastSeen: "2026-11-09", nextExpected: "2026-12-09", yearlyCents: -739272 },
  { payee: "ACME PAYROLL", cadence: "monthly", typicalCents: 500000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: 6000000 },
];

describe("recurringTiles", () => {
  it("leads with what's due soon as the one dark tile, and keeps transfers out of bills", () => {
    const t = recurringTiles(rows, "2026-11-16");
    expect(t.map((x) => x.key)).toEqual(["soon", "out", "in", "moves"]);
    expect(t.filter((x) => x.inverse)).toHaveLength(1);
    expect(t[0]).toMatchObject({ value: "$1,515", note: "2 payments, next Netflix on Nov 24" });
    expect(t[1]).toMatchObject({ value: "$18,186", note: "2 regular payments, about $1,515 a month" });
    expect(t[2].value).toBe("$60,000");
    expect(t[3]).toMatchObject({ value: "$7,393", label: "Transfers a year" });
    expect(JSON.stringify(t)).not.toMatch(/cancel/i);
  });
  it("is empty with nothing repeating", () => expect(recurringTiles([], "2026-11-16")).toEqual([]));
});

describe("recurringGroups", () => {
  it("puts bills first with clean names, then transfers, then income", () => {
    const g = recurringGroups(rows);
    expect(g.map((x) => x.title)).toEqual(["Bills and subscriptions", "Transfers between your accounts", "Paychecks and income"]);
    expect(g[0].items.map((i) => i.title)).toEqual(["Netflix", "Rent payment"]);
    expect(g[0].items[0]).toMatchObject({ details: ["Monthly", "next Nov 24"], amount: "-$15.49", amountNote: "$186 a year" });
    expect(g[0].items[0].chip).toBeUndefined();
    expect(g[1].items[0].title).not.toMatch(/Debit/);
    expect(g[2].items[0].amountTone).toBe("ok");
  });
  it("writes short dates", () => expect(shortDate("2026-12-01")).toBe("Dec 1"));
});
