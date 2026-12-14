import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import ScannedBills from "./ScannedBills.svelte";

afterEach(cleanup);

const pay = { id: 9, day: "2026-11-30", payee: "PUGET SOUND ENERGY WEB PMT", cents: -14237 };
const bill = (over: object) => ({
  documentId: 1,
  name: "2026-11-14 Puget Sound Energy Electric bill 5678.jpg",
  kind: "Bill",
  biller: "Puget Sound Energy",
  service: "Electric",
  statementDate: "2026-11-14",
  dueDate: "2026-12-05",
  amountDueCents: 14237,
  minimumDueCents: null,
  last4: "5678",
  status: "due",
  paid: null,
  candidates: [],
  ...over,
});

function mock(bills: unknown[]) {
  const calls: [string, unknown][] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "match_bills") return { autoLinked: 0, bills };
    return undefined;
  });
  return { invoke, calls };
}

describe("ScannedBills", () => {
  it("shows nothing without bills", async () => {
    const { invoke } = mock([]);
    render(ScannedBills, { invoke });
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(screen.queryByLabelText("Bills")).toBeNull();
  });

  it("shows what is owed and by when", async () => {
    const { invoke } = mock([bill({})]);
    render(ScannedBills, { invoke });
    const row = await screen.findByTestId("bill-row");
    expect((row).textContent).toContain("Puget Sound Energy");
    expect((row).textContent).toContain("due 2026-12-05");
    expect((row).textContent).toContain("Due");
  });

  it("shows the payment a bill was matched to and lets you undo it", async () => {
    const { invoke, calls } = mock([bill({ status: "paid", paid: pay })]);
    render(ScannedBills, { invoke });
    expect((await screen.findByTestId("bill-row")).textContent).toContain("Paid by PUGET SOUND ENERGY WEB PMT on 2026-11-30");
    await fireEvent.click(screen.getByRole("button", { name: "Not this payment" }));
    await waitFor(() => expect(calls.some(([c]) => c === "unlink_bill")).toBe(true));
  });

  it("lets you pick the payment when more than one fits", async () => {
    const { invoke, calls } = mock([bill({ status: "suggested", candidates: [pay] })]);
    render(ScannedBills, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "This one" }));
    await waitFor(() => expect(calls.find(([c]) => c === "link_bill")?.[1]).toEqual({ documentId: 1, txnId: 9 }));
  });

  it("flags an overdue bill", async () => {
    const { invoke } = mock([bill({ status: "overdue" })]);
    render(ScannedBills, { invoke });
    expect((await screen.findByTestId("bill-row")).textContent).toContain("the due date has passed");
  });
});

describe("ScannedBills names", () => {
  it("fixes a company name and says later bills get it too", async () => {
    const calls: [string, unknown][] = [];
    const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
      calls.push([cmd, args]);
      if (cmd === "match_bills") return { autoLinked: 0, bills: [bill({ biller: "Cascade WTR Dist" })] };
      if (cmd === "rename_biller") return 2;
      return undefined;
    });
    render(ScannedBills, { invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Fix the name Cascade WTR Dist" }));
    await fireEvent.input(screen.getByLabelText("Company name"), { target: { value: "Cascade Water District" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save name" }));
    await waitFor(() => expect(calls.find(([c]) => c === "rename_biller")?.[1]).toEqual({ documentId: 1, name: "Cascade Water District" }));
    expect((await screen.findByRole("status")).textContent).toContain("Renamed 2 bills");
  });
});
