import { describe, expect, it } from "vitest";
import { recurringGroups, recurringTiles, shortDate } from "./recurringView";

const rows = [
  { payee: "RENT PAYMENT", cadence: "monthly", typicalCents: -150000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: -1800000 },
  { payee: "NETFLIX", cadence: "monthly", typicalCents: -1549, timesSeen: 6, lastSeen: "2026-11-14", nextExpected: "2026-11-24", yearlyCents: -18588 },
  { payee: "ACME PAYROLL", cadence: "monthly", typicalCents: 500000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: 6000000 },
];

describe("recurringTiles", () => {
  it("leads with what's due soon as the one dark tile", () => {
    const t = recurringTiles(rows, ["NETFLIX"], "2026-11-16");
    expect(t.map((x) => x.key)).toEqual(["soon", "out", "in", "cancel"]);
    expect(t.filter((x) => x.inverse)).toHaveLength(1);
    expect(t[0]).toMatchObject({ value: "$1,515", note: "2 payments, next NETFLIX on Nov 24" });
    expect(t[1]).toMatchObject({ value: "$18,186", note: "2 regular payments, about $1,515 a month" });
    expect(t[2].value).toBe("$60,000");
    expect(t[3]).toMatchObject({ value: "$186", note: "1 marked to cancel, a year" });
  });
  it("is empty with nothing repeating", () => expect(recurringTiles([], [], "2026-11-16")).toEqual([]));
});

describe("recurringGroups", () => {
  it("puts bills first, soonest first, and flags ones to cancel", () => {
    const g = recurringGroups(rows, ["NETFLIX"]);
    expect(g.map((x) => x.title)).toEqual(["Bills and subscriptions", "Paychecks and income"]);
    expect(g[0].items.map((i) => i.title)).toEqual(["NETFLIX", "RENT PAYMENT"]);
    expect(g[0].items[0]).toMatchObject({ chip: { label: "To cancel" }, details: ["Monthly", "next Nov 24"], amount: "-$15.49", amountNote: "$186 a year" });
    expect(g[1].items[0].amountTone).toBe("ok");
  });
  it("writes short dates", () => expect(shortDate("2026-12-01")).toBe("Dec 1"));
});
