import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import BusinessTax from "./BusinessTax.svelte";

afterEach(cleanup);
beforeEach(() => localStorage.clear());

const tax = (profit: number, total: number) => ({
  profitCents: profit,
  seTaxCents: Math.round(total * 0.6),
  federalCents: total - Math.round(total * 0.6),
  stateCents: 0,
  totalCents: total,
  perQuarterCents: Math.ceil(total / 4),
  nextFederalCents: Math.ceil(total / 4) - 50_000,
  nextStateCents: 50_000,
  leftCents: total,
  householdFederalCents: total,
  requiredFederalCents: total,
  safeHarborUsed: false,
  under1000: false,
});

function fake(withPlan = true) {
  const calls: [string, Record<string, unknown> | undefined][] = [];
  let prior: { totalTaxCents: number; agiCents: number } | null = null;
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (cmd === "schedule_c")
      return {
        year: args?.year,
        grossReceiptsCents: 1_500_000,
        income: [{ category: "Business income", cents: 1_500_000 }],
        lines: [
          { line: "8", label: "Advertising", cents: 30_000, deductibleCents: 30_000, categories: [{ category: "Advertising", cents: 30_000 }] },
          { line: "24b", label: "Deductible meals", cents: 12_000, deductibleCents: 6_000, categories: [{ category: "Business meals", cents: 12_000 }] },
        ],
        expensesCents: 36_000,
        netProfitCents: 1_464_000,
      };
    if (cmd === "set_prior_year_tax") { prior = (args?.prior as typeof prior) ?? null; return null; }
    if (cmd === "estimated_payments" || cmd === "found_estimated_payments") return [];
    if (cmd === "schedule_c_lines") return [{ line: "8", label: "Advertising" }, { line: "22", label: "Supplies" }, { line: "24b", label: "Deductible meals" }];
    if (cmd === "quarterly_estimate")
      return {
        year: 2026,
        daysCounted: 182,
        profitSoFarCents: 1_464_000,
        fromTransactions: tax(2_935_000, 800_000),
        fromPlan: withPlan ? tax(4_000_000, 1_200_000) : null,
        wagesCents: 15_650_000,
        nextDue: "2026-09-15",
        nextPayment: 3,
        paidFederalCents: 0,
        paidStateCents: 0,
        withheldFederalCents: prior ? 1_000_000 : null,
        priorYear: prior,
        safeHarborRate: prior ? 110 : null,
        stateIsEstimate: false,
      };
    return null;
  };
  return { invoke, calls };
}

describe("Business taxes", () => {
  it("shows Schedule C lines with meals at half and the net profit", async () => {
    const { invoke } = fake();
    render(BusinessTax, { invoke, year: 2026 });
    expect((await screen.findAllByTestId("schedule-c-line")).length).toBe(2);
    expect(screen.getByText(/half of \$120/)).toBeTruthy();
    expect(screen.getByTestId("net-profit").textContent).toBe("$14,640");
  });

  it("shows the next payment from the business lines, and switches to the plan's number", async () => {
    const { invoke } = fake();
    render(BusinessTax, { invoke, year: 2026 });
    const next = await screen.findByTestId("next-payment");
    expect(next.textContent).toMatch(/Payment 3 of 4/);
    expect(next.textContent).toMatch(/\$2,000/);
    await fireEvent.click(screen.getByLabelText(/From your plan/));
    expect(screen.getByTestId("next-payment").textContent).toMatch(/\$3,000/);
    expect(screen.getByTestId("estimate-total").textContent).toBe("$12,000");
    expect(localStorage.getItem("golden.taxBasis")).toBe("plan");
  });

  it("offers only the business lines when the plan has no business income", async () => {
    const { invoke } = fake(false);
    localStorage.setItem("golden.taxBasis", "plan");
    render(BusinessTax, { invoke, year: 2026 });
    expect((await screen.findByTestId("next-payment")).textContent).toMatch(/\$2,000/);
    expect(screen.queryByLabelText(/From your plan/)).toBeNull();
  });

  it("moves a category to another line and reloads", async () => {
    const { invoke, calls } = fake();
    render(BusinessTax, { invoke, year: 2026 });
    const pick = (await screen.findByLabelText("Schedule C line for Advertising")) as HTMLSelectElement;
    expect(pick.value).toBe("8");
    await fireEvent.change(pick, { target: { value: "22" } });
    await waitFor(() => expect(calls).toContainEqual(["set_schedule_c_line", { category: "Advertising", line: "22" }]));
    await waitFor(() => expect(calls.filter(([c]) => c === "schedule_c").length).toBe(2));
  });

  it("saves last year's return for the safe harbor and can forget it", async () => {
    const { invoke, calls } = fake();
    render(BusinessTax, { invoke, year: 2026 });
    expect((await screen.findByTestId("federal-basis")).textContent).toMatch(/Read a paystub/);
    await fireEvent.input(screen.getByLabelText("Last year's total tax"), { target: { value: "18,500" } });
    await fireEvent.input(screen.getByLabelText("Last year's AGI"), { target: { value: "160000" } });
    expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
    await waitFor(() => expect(calls).toContainEqual(["set_prior_year_tax", { prior: { totalTaxCents: 1_850_000, agiCents: 16_000_000 } }]), { timeout: 2000 });
    await waitFor(() => expect(screen.getByTestId("federal-basis").textContent).toMatch(/90% of this year's/));
    await fireEvent.click(screen.getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(calls).toContainEqual(["set_prior_year_tax", { prior: null }]));
  });

  it("shows an error it is given", async () => {
    const invoke = async () => {
      throw new Error("Choose a filing status.");
    };
    render(BusinessTax, { invoke, year: 2026 });
    expect((await screen.findByRole("alert")).textContent).toMatch(/filing status/);
  });
});
