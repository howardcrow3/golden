import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import TransactionSheet from "./TransactionSheet.svelte";
import type { AccountRow, TxnRow } from "./api";

afterEach(cleanup);

const accounts = [{ id: 4, name: "Checking", kind: "checking", balanceCents: 0, openingCents: 0 }] as AccountRow[];
const line = (over: Partial<TxnRow> = {}) =>
  ({ id: 5, day: "2026-12-15", payee: "Farmers market", memo: "", amountCents: -3800, category: "Groceries", account: "Checking", note: "", tags: [], splits: [], byHand: true, ...over }) as TxnRow;

function mock() {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "add_transaction") return 88;
    return undefined;
  });
  return { invoke, calls };
}
const settle = () => new Promise((r) => setTimeout(r, 700));

describe("TransactionSheet", () => {
  it("a new one stays a draft until it has a payee and an amount, then saves itself", async () => {
    const { invoke, calls } = mock();
    const onadded = vi.fn();
    render(TransactionSheet, { invoke, accounts, onclose: () => {}, onadded });
    expect(screen.getByTestId("txn-sheet-state").textContent).toContain("Draft");
    await fireEvent.input(screen.getByTestId("sheet-payee"), { target: { value: "Farmers market" } });
    await settle();
    expect(calls.some(([c]) => c === "add_transaction")).toBe(false);
    expect(screen.getByTestId("txn-sheet-state").textContent).toContain("Draft");
    await fireEvent.input(screen.getByTestId("sheet-amount"), { target: { value: "38" } });
    await waitFor(() => expect(onadded).toHaveBeenCalledWith(88), { timeout: 1500 });
    expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ accountId: 4, cents: -3800, payee: "Farmers market" });
    await waitFor(() => expect(screen.getByTestId("txn-sheet-state").textContent).toContain("Saved"));
    // Later edits change the same line instead of adding another.
    await fireEvent.input(screen.getByTestId("sheet-amount"), { target: { value: "40" } });
    await waitFor(() => expect(calls.find(([c]) => c === "update_manual_transaction")?.[1]).toMatchObject({ id: 88, cents: -4000 }), { timeout: 1500 });
    expect(calls.filter(([c]) => c === "add_transaction")).toHaveLength(1);
  });

  it("autosaves the note on a line from the bank, and keeps the bank's amount", async () => {
    const { invoke, calls } = mock();
    render(TransactionSheet, { invoke, accounts, row: line({ byHand: false }), onclose: () => {} });
    expect(screen.getByTestId("sheet-bank-values").textContent).toContain("$38.00");
    expect(screen.queryByTestId("sheet-amount")).toBeNull();
    await fireEvent.input(screen.getByTestId("sheet-note"), { target: { value: "Apples" } });
    await waitFor(() => expect(calls.find(([c]) => c === "set_note_tags")?.[1]).toMatchObject({ id: 5, note: "Apples" }), { timeout: 1500 });
    expect(calls.some(([c]) => c === "update_manual_transaction")).toBe(false);
  });

  it("saves what's waiting when closed, and has no Save button", async () => {
    const { invoke, calls } = mock();
    const onclose = vi.fn();
    render(TransactionSheet, { invoke, accounts, row: line(), onclose });
    expect(screen.queryByRole("button", { name: /^save/i })).toBeNull();
    await fireEvent.input(screen.getByTestId("sheet-payee"), { target: { value: "Farmers mkt" } });
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    await waitFor(() => expect(onclose).toHaveBeenCalled());
    expect(calls.find(([c]) => c === "update_manual_transaction")?.[1]).toMatchObject({ id: 5, payee: "Farmers mkt" });
  });

  it("shows a save problem in the sheet", async () => {
    const invoke = vi.fn(async (cmd: string) => {
      if (cmd === "update_manual_transaction") throw new Error("That date is in a closed month.");
    });
    render(TransactionSheet, { invoke, accounts, row: line(), onclose: () => {} });
    await fireEvent.input(screen.getByTestId("sheet-payee"), { target: { value: "X" } });
    expect((await screen.findByRole("alert", {}, { timeout: 1500 })).textContent).toContain("closed month");
  });

  it("deletes through the list so Undo is offered there", async () => {
    const ondelete = vi.fn();
    const onclose = vi.fn();
    render(TransactionSheet, { accounts, row: line(), onclose, ondelete });
    await fireEvent.click(screen.getByTestId("sheet-delete"));
    expect(ondelete).toHaveBeenCalledWith(expect.objectContaining({ id: 5 }));
    expect(onclose).toHaveBeenCalled();
  });
});
