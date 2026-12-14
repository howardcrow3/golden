import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import AddTransaction from "./AddTransaction.svelte";

afterEach(cleanup);

function mock(accounts = [{ id: 4, name: "Checking", kind: "checking", balanceCents: 0, openingCents: 0 }]) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "accounts") return accounts;
    if (cmd === "add_transaction") return 77;
    return undefined;
  });
  return { invoke, calls };
}

async function fill(payee: string, amount: string) {
  await fireEvent.input(screen.getByLabelText("Payee of the new transaction"), { target: { value: payee } });
  await fireEvent.input(screen.getByLabelText("Amount of the new transaction"), { target: { value: amount } });
}

describe("AddTransaction", () => {
  it("adds money spent as a negative amount in the chosen account", async () => {
    const { invoke, calls } = mock();
    const onadded = vi.fn();
    render(AddTransaction, { invoke, onadded, categories: ["Dining"] });
    await waitFor(() => expect(calls.some(([c]) => c === "accounts")).toBe(true));
    await fill("Farmers market", "$1,234.5");
    await fireEvent.input(screen.getByLabelText("Category of the new transaction"), { target: { value: "Groceries" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await waitFor(() => expect(onadded).toHaveBeenCalled());
    expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ accountId: 4, cents: -123450, payee: "Farmers market", category: "Groceries" });
    expect(screen.getByRole("status").textContent).toContain("counted once");
  });

  it("adds money received as positive", async () => {
    const { invoke, calls } = mock();
    render(AddTransaction, { invoke });
    await waitFor(() => expect(calls.some(([c]) => c === "accounts")).toBe(true));
    await fill("Garage sale", "40");
    await fireEvent.change(screen.getByLabelText("Money out or in"), { target: { value: "in" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await waitFor(() => expect(calls.find(([c]) => c === "add_transaction")?.[1]).toMatchObject({ cents: 4000, category: null }));
  });

  it("refuses an amount that isn't one", async () => {
    const { invoke, calls } = mock();
    render(AddTransaction, { invoke });
    await waitFor(() => expect(calls.some(([c]) => c === "accounts")).toBe(true));
    await fill("X", "twelve");
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect((await screen.findByRole("alert")).textContent).toContain("Enter an amount");
    expect(calls.some(([c]) => c === "add_transaction")).toBe(false);
  });

  it("asks for an account first when there is none", async () => {
    const { invoke } = mock([]);
    render(AddTransaction, { invoke });
    await fill("X", "5");
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect((await screen.findByRole("alert")).textContent).toContain("Add an account first");
  });
});
