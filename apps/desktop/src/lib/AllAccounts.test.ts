import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import AllAccounts from "./AllAccounts.svelte";
import { takeAccountFilter } from "./txnPrefilter";
import { NAVIGATE_EVENT } from "./goTo";

const review = (extra = {}) => ({
  accounts: [
    { id: 1, name: "Fidelity Roth IRA 1094", kind: "retirement", kindLabel: "Roth IRA", institution: "Fidelity", last4: "1094", owner: "Sam", balanceCents: 4125000, asOf: "2026-11-30", source: { documentId: 7, name: "2026 November 30 Fidelity Roth IRA 1094.pdf", day: "2026-11-30", valueCents: 4125000 }, statements: 11, needs: null },
    { id: 2, name: "Wells Fargo 2103", kind: "checking", kindLabel: null, institution: "Wells Fargo", last4: "2103", owner: "Joint", balanceCents: 500000, asOf: "2026-11-20", source: null, statements: 0, needs: "Made from transfers on your Fidelity statement. Add a Wells Fargo statement or its balance." },
  ],
  unread: [{ documentId: 9, name: "2026 November 30 Fidelity statement page 9.pdf", added: "2026-12-18", reason: "It doesn't read as a statement." }],
  assetsCents: 4625000,
  debtsCents: 0,
  missingAccounts: 0,
  ...extra,
});

describe("AllAccounts", () => {
  afterEach(cleanup);

  it("lists every account, the ones needing a look first, and statements that brought in nothing", async () => {
    const calls: string[] = [];
    const invoke = async (cmd: string) => {
      calls.push(cmd);
      if (cmd === "accounts_review") return review();
      if (cmd === "reread_statements") return { statements: 3, accountsCreated: 1, valuesSet: 3, linesAdded: 4 };
      return null;
    };
    render(AllAccounts, { invoke });
    await waitFor(() => expect(screen.getByTestId("all-accounts")).toBeTruthy());
    const names = [...document.querySelectorAll("tbody tr .name")].map((b) => b.textContent);
    expect(names).toEqual(["Wells Fargo 2103", "Fidelity Roth IRA 1094"]);
    expect(screen.getByText("Roth IRA")).toBeTruthy();
    expect(screen.getByText(/Add a Wells Fargo statement/)).toBeTruthy();
    expect(screen.getByText("2026 November 30 Fidelity Roth IRA 1094.pdf")).toBeTruthy();
    expect(screen.getByTestId("unread").textContent).toContain("page 9");

    await fireEvent.click(screen.getByText("Read statements again"));
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("Read 3 statements again: 1 account added"));
    expect(calls).toContain("reread_statements");
  });

  it("opens Transactions on one account's lines", async () => {
    let went = "";
    const on = (e: Event) => (went = (e as CustomEvent).detail);
    window.addEventListener(NAVIGATE_EVENT, on);
    render(AllAccounts, { invoke: async () => review() });
    await waitFor(() => expect(screen.getByText("Fidelity Roth IRA 1094")).toBeTruthy());
    await fireEvent.click(screen.getByText("Fidelity Roth IRA 1094"));
    window.removeEventListener(NAVIGATE_EVENT, on);
    expect(went).toBe("Transactions");
    expect(takeAccountFilter()).toBe("a:Fidelity Roth IRA 1094");
    expect(takeAccountFilter()).toBe("");
  });
});

describe("paymentsLine", () => {
  it("says how much and how often a debt known only from payments is paid", async () => {
    const { paymentsLine } = await import("./allAccounts");
    expect(paymentsLine({ typicalCents: 1500000, cadence: "monthly", count: 4, lastDay: "2026-11-01" })).toBe(
      "Paid $15,000 monthly (4 seen, last 2026-11-01). Balance unknown.",
    );
    expect(paymentsLine({ typicalCents: 90000, cadence: "seen once", count: 1, lastDay: "2026-11-18" })).toBe(
      "Paid $900 once, on 2026-11-18. Balance unknown.",
    );
    expect(paymentsLine(null)).toBeNull();
  });
});
