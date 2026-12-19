import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import RecurringList from "./RecurringList.svelte";
import { pickCategory, pickedCategory, pickerField } from "./pickCategory.test-helper";

const rows = [
  { payee: "RENT PAYMENT", cadence: "monthly", typicalCents: -150000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: -1800000, category: "Housing" },
  { payee: "Paypal *Netflix.com 402-935-7733 Ca Authid:204472vcc", cadence: "monthly", typicalCents: -1549, timesSeen: 6, lastSeen: "2026-11-14", nextExpected: "2026-12-14", yearlyCents: -18588 },
  { payee: "Debit Keybank Na Loan Pmt", cadence: "monthly", typicalCents: -338138, timesSeen: 6, lastSeen: "2026-11-06", nextExpected: "2026-12-06", yearlyCents: -4057656 },
  { payee: "Debit JPMorgan Chase Ext Trnsfr", cadence: "monthly", typicalCents: -61606, timesSeen: 6, lastSeen: "2026-11-09", nextExpected: "2026-12-09", yearlyCents: -739272 },
  { payee: "ACME PAYROLL", cadence: "monthly", typicalCents: 500000, timesSeen: 6, lastSeen: "2026-11-01", nextExpected: "2026-12-01", yearlyCents: 6000000 },
];

describe("RecurringList", () => {
  afterEach(cleanup);

  it("lists what repeats with clean names and totals only bills", async () => {
    const seen: unknown[] = [];
    render(RecurringList, {
      invoke: async (c: string, a?: unknown) => (c === "recurring" ? (seen.push([c, a]), rows) : undefined),
      today: new Date("2026-11-16T12:00:00Z"),
    });
    await waitFor(() => expect(screen.getAllByRole("listitem").length).toBeGreaterThanOrEqual(5));
    expect(seen).toEqual([["recurring", { from: "2025-11-16", to: "2026-11-16" }]]);
    // Rent 18,000 + Netflix 185.88 + KeyBank 40,576.56: the transfer and the paycheck are not bills.
    expect(screen.getByTestId("recurring-total").textContent).toContain("58,762");
    expect(screen.getByText("Netflix")).toBeTruthy();
    expect(screen.queryByText(/Authid/)).toBeNull();
    expect(screen.getByText("Transfers between your accounts")).toBeTruthy();
    expect(screen.queryByText(/cancel/i)).toBeNull();
  });

  it("shows every item's category, guesses the rest, and files all its lines", async () => {
    const invoke = vi.fn(async (c: string) =>
      c === "recurring" ? rows : c === "recurring_lines" ? [{ id: 4 }, { id: 5 }] : c === "set_lines_category" ? 2 : c === "category_choices" ? ["Housing", "Mortgage", "Subscriptions"] : undefined,
    );
    render(RecurringList, { invoke, today: new Date("2026-11-16T12:00:00Z") });
    await waitFor(() => expect(screen.getAllByTestId("recurring-category")).toHaveLength(5));
    expect(pickedCategory("Category for Rent payment")).toBe("Housing");
    // Golden's guess shows as the chosen category, marked Suggested, not as "Mortgage?".
    expect(pickedCategory("Category for KeyBank loan")).toBe("Mortgage");
    expect(pickerField("Category for KeyBank loan").hasAttribute("data-suggested")).toBe(true);
    expect(pickerField("Category for KeyBank loan").textContent).toMatch(/Suggested/);
    expect(pickerField("Category for Rent payment").hasAttribute("data-suggested")).toBe(false);
    await pickCategory("Category for KeyBank loan", "Mortgage");
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("set_lines_category", { ids: [4, 5], category: "Mortgage" }));
    expect(invoke).toHaveBeenCalledWith("recurring_lines", { payee: "Debit Keybank Na Loan Pmt", moneyIn: false, from: "2025-11-16", to: "2026-11-16" });
    expect((await screen.findByRole("status")).textContent).toMatch(/KeyBank loan: 2 lines filed under Mortgage/);
  });

  it("is hidden when nothing repeats or in a plain browser", async () => {
    render(RecurringList, { invoke: async () => [] });
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByTestId("recurring")).toBeNull();
    cleanup();
    render(RecurringList, {});
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByTestId("recurring")).toBeNull();
  });
});
