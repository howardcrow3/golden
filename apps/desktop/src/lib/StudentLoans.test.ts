import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import StudentLoans from "./StudentLoans.svelte";

afterEach(cleanup);

const person = { id: "a1", name: "Alex", birthDate: "1990-01-01", retireAge: 65, ssAnnualCents: 0 };
const base = { people: [person], streams: [], filing: "single", state: "TX", spendingCents: 6_000_000, cashCents: 0, taxableCents: 0, traditionalCents: 0, rothCents: 0, picks: {} };
const view = {
  id: "l1",
  name: "Navient",
  plan: "standard",
  taxEstimateCents: 0,
  schedule: { years: [], paidOffYear: 2035, forgivenYear: null, forgivenBy: null, forgivenCents: 0, taxableForgivenCents: 0, totalPaidCents: 5_700_000, totalInterestCents: 1_500_000, firstMonthlyCents: 47_800 },
  compare: [
    { plan: "standard", firstMonthlyCents: 47_800, totalPaidCents: 5_700_000, paidOffYear: 2035, forgivenYear: null, forgivenBy: null, forgivenCents: 0, taxableForgivenCents: 0, costCents: 5_700_000 },
    { plan: "rap", firstMonthlyCents: 30_000, totalPaidCents: 5_000_000, paidOffYear: null, forgivenYear: 2056, forgivenBy: "idr", forgivenCents: 1_000_000, taxableForgivenCents: 1_000_000, costCents: 5_270_000 },
  ],
};

function mock(household: Record<string, unknown>) {
  let h = household;
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === "household") return h;
    if (cmd === "save_household") { const next = args!.household as { studentLoans?: Record<string, unknown>[] }; h = { ...next, studentLoans: next.studentLoans?.map((l) => ({ id: "l1", ...l })) }; return null; }
    if (cmd === "student_loan_candidates") return (h.studentLoans as unknown[] | undefined)?.length ? [] : [{ name: "Navient", balanceCents: 4_200_000, rateBp: 550, paymentCents: null, monthsLeft: null }];
    if (cmd === "student_loans_view") return (h.studentLoans as unknown[] | undefined)?.length ? [view] : [];
    return null;
  });
  return { invoke, calls, get: () => h };
}

describe("StudentLoans", () => {
  it("offers a loan from the balance sheet and adds it with defaults in one click", async () => {
    const m = mock(base);
    render(StudentLoans, { invoke: m.invoke });
    await fireEvent.click(await screen.findByRole("button", { name: "Add to plan" }));
    await screen.findByTestId("loan-result");
    expect(m.get().studentLoans).toEqual([{ id: "l1", name: "Navient", person: 0, balanceCents: 4_200_000, rateBp: 550, plan: "standard", account: "Navient" }]);
    expect(screen.getByTestId("loan-result").textContent).toContain("Paid off in 2035");
  });

  it("compares plans and switches to another", async () => {
    const m = mock({ ...base, studentLoans: [{ id: "l1", name: "Navient", person: 0, balanceCents: 4_200_000, plan: "standard" }] });
    render(StudentLoans, { invoke: m.invoke });
    await screen.findByTestId("loan-result");
    expect(screen.getByText("lowest cost")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /Use Repayment Assistance Plan/ }));
    await vi.waitFor(() => expect((m.get().studentLoans as { plan: string }[])[0].plan).toBe("rap"));
  });

  it("adds a loan by hand and explains a missing balance", async () => {
    const m = mock({ ...base, studentLoans: [] });
    render(StudentLoans, { invoke: m.invoke });
    await screen.findByText(/on your balance sheet/);
    await fireEvent.click(screen.getByRole("button", { name: "Add a student loan" }));
    // No Save button: it tries on its own and says what is missing.
    expect(screen.queryByRole("button", { name: "Save loans" })).toBeNull();
    expect((await screen.findByRole("alert", {}, { timeout: 3000 })).textContent).toContain("enter what you owe");
    await fireEvent.input(screen.getByLabelText("Loan 1 balance"), { target: { value: "25,000" } });
    await fireEvent.click(screen.getByLabelText("Loan 1 PSLF"));
    await fireEvent.input(screen.getByLabelText("Loan 1 PSLF payments made"), { target: { value: "40" } });
    await vi.waitFor(() => expect(m.get().studentLoans).toEqual([{ id: "l1", name: "Student loans", person: 0, balanceCents: 2_500_000, plan: "standard", pslf: true, pslfDone: 40 }]), { timeout: 4000 });
  });
});
