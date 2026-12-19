import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import TxnBlankRow from "./TxnBlankRow.svelte";
import type { AccountRow, TxnRow } from "./api";

afterEach(cleanup);
beforeEach(() => localStorage.clear());

const ids = ["day", "payee", "account", "amountCents", "category", "note", "split"];
const accounts = [
  { id: 4, name: "Checking", kind: "checking", balanceCents: 0, openingCents: 0 },
  { id: 9, name: "Cash", kind: "other", balanceCents: 0, openingCents: 0 },
] as AccountRow[];
const rows = [
  { id: 1, day: "2026-12-01", payee: "Farmers market", memo: "", amountCents: -3800, category: "Groceries", account: "Cash", note: "", tags: [], splits: [] },
  { id: 2, day: "2026-12-08", payee: "Farmers market", memo: "", amountCents: -3800, category: "Groceries", account: "Cash", note: "", tags: [], splits: [] },
] as TxnRow[];

function mock() {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "add_transaction") return 77;
    return undefined;
  });
  return { invoke, calls };
}

describe("TxnBlankRow", () => {
  it("renders one cell per column so it lines up with the list", () => {
    const { container } = render(TxnBlankRow, { ids, accounts });
    expect(container.querySelectorAll("td")).toHaveLength(ids.length);
  });

  it("adds money spent with Enter, then clears for the next one", async () => {
    const { invoke, calls } = mock();
    const onadded = vi.fn();
    render(TxnBlankRow, { ids, invoke, accounts, onadded });
    await fireEvent.input(screen.getByTestId("blank-payee"), { target: { value: "Shell" } });
    await fireEvent.input(screen.getByTestId("blank-amount"), { target: { value: "52.40" } });
    await fireEvent.keyDown(screen.getByTestId("blank-amount"), { key: "Enter" });
    await waitFor(() => expect(onadded).toHaveBeenCalledWith(77, "Shell"));
    expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ accountId: 4, cents: -5240, payee: "Shell", category: null });
    expect((screen.getByTestId("blank-payee") as HTMLInputElement).value).toBe("");
    expect(localStorage.getItem("golden.lastAccount")).toBe("4");
  });

  it("suggests a payee you've used and fills its usual category and amount", async () => {
    const { invoke, calls } = mock();
    render(TxnBlankRow, { ids, invoke, accounts, rows });
    const payee = screen.getByTestId("blank-payee");
    await fireEvent.input(payee, { target: { value: "farm" } });
    expect(screen.getByRole("listbox").textContent).toContain("Groceries · usually $38.00");
    await fireEvent.keyDown(payee, { key: "Enter" });
    await waitFor(() => expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ payee: "Farmers market", cents: -3800, category: "Groceries" }));
  });

  it("reads + as money in, and says what's missing instead of adding", async () => {
    const { invoke, calls } = mock();
    render(TxnBlankRow, { ids, invoke, accounts });
    await fireEvent.input(screen.getByTestId("blank-payee"), { target: { value: "Garage sale" } });
    await fireEvent.input(screen.getByTestId("blank-amount"), { target: { value: "twelve" } });
    await fireEvent.keyDown(screen.getByTestId("blank-amount"), { key: "Enter" });
    expect((await screen.findByTestId("blank-error")).textContent).toContain("Type an amount");
    expect(calls.some(([c]) => c === "add_transaction")).toBe(false);
    await fireEvent.input(screen.getByTestId("blank-amount"), { target: { value: "+40" } });
    await fireEvent.keyDown(screen.getByTestId("blank-amount"), { key: "Enter" });
    await waitFor(() => expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ cents: 4000 }));
  });

  it("Esc clears the row", async () => {
    render(TxnBlankRow, { ids, accounts });
    const payee = screen.getByTestId("blank-payee") as HTMLInputElement;
    await fireEvent.input(payee, { target: { value: "Oops" } });
    await fireEvent.keyDown(payee, { key: "Escape" });
    expect(payee.value).toBe("");
  });

  it("asks for an account first when there is none", async () => {
    const { invoke, calls } = mock();
    render(TxnBlankRow, { ids, invoke, accounts: [] });
    await fireEvent.input(screen.getByTestId("blank-payee"), { target: { value: "X" } });
    await fireEvent.input(screen.getByTestId("blank-amount"), { target: { value: "5" } });
    await fireEvent.keyDown(screen.getByTestId("blank-amount"), { key: "Enter" });
    expect((await screen.findByTestId("blank-error")).textContent).toContain("Import");
    expect(calls.filter(([c]) => c === "add_transaction").length).toBe(0);
  });
});
