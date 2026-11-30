import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import EstPayments from "./EstPayments.svelte";

afterEach(cleanup);

function fake() {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  let paid: Record<string, unknown>[] = [];
  let found = [{ txnId: 9, day: "2026-04-15", payee: "IRS USATAXPYMT", cents: 150_000, kind: "federal" }];
  let id = 0;
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "estimated_payments") return paid;
    if (cmd === "found_estimated_payments") return found;
    if (cmd === "add_estimated_payment") {
      const p = { id: ++id, year: args?.year, day: args?.day, cents: args?.cents, kind: args?.kind, txnId: args?.txnId ?? undefined };
      paid = [...paid, p];
      found = found.filter((f) => f.txnId !== args?.txnId);
      return p;
    }
    if (cmd === "remove_estimated_payment") { paid = paid.filter((p) => p.id !== args?.id); return null; }
    return null;
  };
  return { invoke, calls };
}

describe("Estimated payments", () => {
  it("counts a payment found in the statements once", async () => {
    const { invoke, calls } = fake();
    let changed = 0;
    render(EstPayments, { invoke, year: 2026, onchange: () => changed++ });
    await fireEvent.click(await screen.findByRole("button", { name: "Count IRS USATAXPYMT on 2026-04-15" }));
    await waitFor(() => expect(screen.getAllByTestId("est-payment").length).toBe(1));
    expect(calls).toContainEqual(["add_estimated_payment", { year: 2026, day: "2026-04-15", cents: 150_000, kind: "federal", txnId: 9 }]);
    expect(screen.queryAllByTestId("found-payment").length).toBe(0);
    expect(changed).toBe(1);
  });

  it("adds a typed state payment and removes it", async () => {
    const { invoke, calls } = fake();
    render(EstPayments, { invoke, year: 2026 });
    await fireEvent.input(await screen.findByLabelText("Payment date"), { target: { value: "2026-06-15" } });
    await fireEvent.input(screen.getByLabelText("Amount paid"), { target: { value: "200.00" } });
    await fireEvent.change(screen.getByLabelText("Paid to"), { target: { value: "state" } });
    await fireEvent.click(screen.getByRole("button", { name: "Add payment" }));
    await waitFor(() => expect(calls).toContainEqual(["add_estimated_payment", { year: 2026, day: "2026-06-15", cents: 20_000, kind: "state", txnId: null }]));
    await fireEvent.click(await screen.findByRole("button", { name: "Remove State payment on 2026-06-15" }));
    await waitFor(() => expect(screen.queryAllByTestId("est-payment").length).toBe(0));
  });

  it("refuses a payment with no amount", async () => {
    const { invoke, calls } = fake();
    render(EstPayments, { invoke, year: 2026 });
    await fireEvent.click(await screen.findByRole("button", { name: "Add payment" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/Enter the date/);
    expect(calls.some(([c]) => c === "add_estimated_payment")).toBe(false);
  });
});
