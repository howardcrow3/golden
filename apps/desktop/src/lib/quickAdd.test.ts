import { describe, expect, it, beforeEach } from "vitest";
import { amountText, canAdd, lastAccount, parseAmount, payeeSuggestions, rememberAccount } from "./quickAdd";
import type { TxnRow } from "./api";

const row = (id: number, payee: string, cents: number, category: string | null = null, merchant?: string): TxnRow =>
  ({ id, day: "2026-12-01", payee, memo: "", amountCents: cents, category, account: "Cash", note: "", tags: [], splits: [], merchant }) as TxnRow;

describe("payeeSuggestions", () => {
  const rows = [
    row(1, "Farmers market", -3800, "Groceries"),
    row(2, "Farmers market", -3500, "Groceries"),
    row(3, "Farmers market", -4100, "Dining out"),
    row(4, "Farm Boy Deli", -1200, "Dining out"),
    row(5, "Payroll", 421000, "Salary"),
    row(6, "SQ *ORGANIC FARM", -900, null, "Organic Farm Stand"),
  ];
  it("suggests nothing before anything is typed", () => {
    expect(payeeSuggestions(rows, "  ")).toEqual([]);
  });
  it("puts names that start with the text first, most frequent first, with the usual category and amount", () => {
    const s = payeeSuggestions(rows, "farm");
    expect(s.map((x) => x.payee)).toEqual(["Farmers market", "Farm Boy Deli", "Organic Farm Stand"]);
    expect(s[0]).toEqual({ payee: "Farmers market", category: "Groceries", typicalCents: -3800, count: 3 });
  });
  it("uses the merchant name over the bank's text and keeps money in positive", () => {
    expect(payeeSuggestions(rows, "organic")[0].payee).toBe("Organic Farm Stand");
    expect(payeeSuggestions(rows, "pay")[0].typicalCents).toBe(421000);
  });
  it("limits the list", () => {
    expect(payeeSuggestions(rows, "a", 2)).toHaveLength(2);
  });
});

describe("parseAmount", () => {
  it("reads plain numbers as money out and + as money in", () => {
    expect(parseAmount("38")).toBe(-3800);
    expect(parseAmount("$1,234.5")).toBe(-123450);
    expect(parseAmount("+38")).toBe(3800);
    expect(parseAmount("-12.05")).toBe(-1205);
    expect(parseAmount(".5")).toBe(-50);
  });
  it("refuses what isn't an amount", () => {
    for (const t of ["", "abc", "0", "1.234", "12-3"]) expect(parseAmount(t)).toBeNull();
  });
  it("shows the amount back with its sign", () => {
    expect(amountText(-3800)).toBe("-38.00");
    expect(amountText(3800)).toBe("+38.00");
  });
});

describe("canAdd and the remembered account", () => {
  beforeEach(() => localStorage.clear());
  it("needs a payee, an amount and an account", () => {
    expect(canAdd({ payee: "Shell", amount: "52.40", account: 1 })).toBe(true);
    expect(canAdd({ payee: " ", amount: "52.40", account: 1 })).toBe(false);
    expect(canAdd({ payee: "Shell", amount: "x", account: 1 })).toBe(false);
    expect(canAdd({ payee: "Shell", amount: "5", account: null })).toBe(false);
  });
  it("defaults to the last account used, while it still exists", () => {
    expect(lastAccount([4, 7])).toBe(4);
    rememberAccount(7);
    expect(lastAccount([4, 7])).toBe(7);
    expect(lastAccount([4])).toBe(4);
    expect(lastAccount([])).toBeNull();
  });
});
