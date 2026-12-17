import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import MortgageForm from "./MortgageForm.svelte";
import { blankFields, fieldsFrom, monthName, parseFields } from "./mortgageFields";
import { emptyMortgage, type MortgageSummary } from "./api";

type Call = { c: string; a: Record<string, unknown> };

const summary = (over: Partial<MortgageSummary> = {}): MortgageSummary => ({
  balanceCents: 28083300,
  aprBp: 650,
  paymentCents: 189621,
  monthsLeft: 300,
  workedOut: ["balance", "payment"],
  paymentsMade: 60,
  escrowCents: 55000,
  pmiCents: 0,
  extraCents: 0,
  totalPaymentCents: 244621,
  payoffMonth: "2051-12",
  interestLeftCents: 30000000,
  monthsSaved: 0,
  interestSavedCents: 0,
  pmiEnds: null,
  scheduledBalanceCents: 28083300,
  homeValueCents: 42000000,
  equityCents: 13916700,
  ltvBp: 6686,
  nextReset: null,
  paymentAfterResetCents: null,
  worstPaymentCents: null,
  yearInterestCents: 1800000,
  yearDeductibleCents: 1800000,
  notes: [],
  complete: true,
  ...over,
});

function setup(props: Record<string, unknown> = {}, answers: Record<string, unknown> = {}) {
  const calls: Call[] = [];
  const invoke = async (c: string, a?: unknown) => {
    calls.push({ c, a: (a ?? {}) as Record<string, unknown> });
    if (c in answers) {
      const v = answers[c];
      if (v instanceof Error) throw v;
      return typeof v === "function" ? (v as (a: unknown) => unknown)(a) : v;
    }
    return null;
  };
  const onadded = vi.fn();
  render(MortgageForm, { invoke, onadded, ...props });
  return { calls, onadded };
}
const type = (id: string, v: string) => fireEvent.input(screen.getByTestId(id), { target: { value: v } });

describe("mortgageFields", () => {
  it("parses a fixed-rate mortgage, yearly tax and insurance to monthly", () => {
    const f = blankFields();
    f.original = "300,000";
    f.firstPayment = "2022-01";
    f.rate = "6.5";
    f.taxYear = "4,800";
    f.insuranceYear = "1,800";
    f.home = "new";
    f.homeValue = "420000";
    const p = parseFields(f);
    expect(p.errors).toEqual([]);
    expect(p.details.originalCents).toBe(30000000);
    expect(p.details.termMonths).toBe(360);
    expect(p.details.aprBp).toBe(650);
    expect(p.details.propertyTaxCents).toBe(40000);
    expect(p.details.insuranceCents).toBe(15000);
    expect(p.details.arm).toBeNull();
    expect(p.newHomeCents).toBe(42000000);
    expect(p.owedCents).toBeNull();
  });

  it("lists bad fields instead of guessing", () => {
    const f = blankFields();
    f.rate = "abc";
    f.owed = "-5";
    f.termYears = "other";
    f.termMonths = "999";
    const fields = parseFields(f).errors.map((e) => e.field);
    expect(fields).toEqual(expect.arrayContaining(["rate", "owed", "termMonths"]));
  });

  it("builds an adjustable rate from the advanced fields", () => {
    const f = blankFields();
    f.rate = "5.5";
    f.adjustable = true;
    f.fixedYears = "7";
    f.adjustEvery = "6";
    f.expectedRate = "7";
    f.lifetimeCap = "10.5";
    const arm = parseFields(f).details.arm!;
    expect(arm).toEqual({ fixedMonths: 84, adjustEveryMonths: 6, expectedBp: 700, firstCapBp: 200, periodicCapBp: 100, lifetimeCapBp: 1050 });
  });

  it("round-trips saved details", () => {
    const d = { ...emptyMortgage(), originalCents: 30000000, firstPayment: "2022-01", termMonths: 180, aprBp: 575, propertyTaxCents: 40000, homeAccountId: 4, extraCents: 10000 };
    const f = fieldsFrom(d, 25000000, "Mortgage");
    expect(f.termYears).toBe("15");
    expect(f.owed).toBe("250000");
    expect(f.taxYear).toBe("4800");
    expect(f.home).toBe("4");
    const back = parseFields(f).details;
    expect(back).toEqual(d);
  });

  it("names months", () => {
    expect(monthName("2051-12")).toMatch(/2051/);
    expect(monthName(null)).toBe("");
  });
});

describe("MortgageForm", () => {
  afterEach(cleanup);

  it("previews as you type and adds the mortgage with a new home", async () => {
    const { calls, onadded } = setup({}, { mortgage_homes: [], preview_mortgage: summary(), add_mortgage: 9 });
    await type("m-name", "Lakeside Bank");
    await type("m-original", "300000");
    await fireEvent.input(screen.getByTestId("m-first"), { target: { value: "2022-01" } });
    await type("m-rate", "6.5");
    await fireEvent.change(screen.getByTestId("m-home"), { target: { value: "new" } });
    await type("m-home-value", "420000");
    await waitFor(() => expect(screen.getByTestId("m-total").textContent).toContain("2,446.21"));
    expect(screen.getByTestId("m-equity").textContent).toContain("139,167");
    // Blank fields the summary worked out say so instead of showing a made-up number.
    expect((screen.getByTestId("m-payment") as HTMLInputElement).placeholder).toBe("Worked out");
    await fireEvent.click(screen.getByTestId("m-add"));
    await waitFor(() => expect(onadded).toHaveBeenCalled());
    const sent = calls.find((x) => x.c === "add_mortgage")!.a.mortgage as Record<string, unknown>;
    expect(sent.name).toBe("Lakeside Bank");
    expect(sent.newHomeCents).toBe(42000000);
    expect((sent.details as Record<string, unknown>).originalCents).toBe(30000000);
  });

  it("keeps advanced fields behind the toggle", async () => {
    setup({}, { mortgage_homes: [] });
    expect(screen.queryByTestId("m-advanced-fields")).toBeNull();
    await fireEvent.click(screen.getByTestId("m-advanced"));
    expect(screen.getByTestId("m-advanced-fields")).toBeTruthy();
    expect(screen.getByTestId("m-pmi")).toBeTruthy();
  });

  it("saves edits on its own, with no Save button", async () => {
    const d = { ...emptyMortgage(), aprBp: 650, paymentCents: 189621, monthsLeft: 300, pmiCents: 9000 };
    const { calls } = setup({ accountId: 5, owedCents: 28000000, name: "Mortgage" }, { mortgage_homes: [], mortgage_details: d, set_mortgage: summary({ pmiCents: 9000 }) });
    await waitFor(() => expect((screen.getByTestId("m-rate") as HTMLInputElement).value).toBe("6.5"));
    // Saved details with PMI open the advanced part.
    expect(screen.getByTestId("m-advanced-fields")).toBeTruthy();
    expect(screen.queryByTestId("m-add")).toBeNull();
    await type("m-extra", "100");
    await waitFor(() => expect(screen.getByTestId("m-saved").textContent).toBe("Saved"), { timeout: 2000 });
    const last = calls.filter((x) => x.c === "set_mortgage").at(-1)!.a;
    expect(last.accountId).toBe(5);
    expect((last.details as Record<string, unknown>).extraCents).toBe(10000);
  });

  it("fills the form from an uploaded statement", async () => {
    const details = { ...emptyMortgage(), aprBp: 650, paymentCents: 189621, monthsLeft: 300, propertyTaxCents: 40000, insuranceCents: 15000, pmiCents: 12500 };
    const { calls } = setup({}, {
      mortgage_homes: [[3, "Home", 42000000]],
      preview_mortgage: summary(),
      read_mortgage_statement: { name: "Lakeside Bank mortgage", owedCents: 28083325, details, found: ["balance", "rate", "PMI"], notes: ["Split it if you know the insurance part."] },
    });
    const file = new File([new Uint8Array([37, 80, 68, 70])], "statement.pdf", { type: "application/pdf" });
    Object.defineProperty(file, "arrayBuffer", { value: async () => new Uint8Array([37, 80, 68, 70]).buffer });
    await fireEvent.change(screen.getByTestId("m-file"), { target: { files: [file] } });
    await waitFor(() => expect(screen.getByTestId("m-filled").textContent).toContain("balance, rate, PMI"));
    expect((screen.getByTestId("m-name") as HTMLInputElement).value).toBe("Lakeside Bank mortgage");
    expect((screen.getByTestId("m-owed") as HTMLInputElement).value).toBe("280833.25");
    expect((screen.getByTestId("m-tax") as HTMLInputElement).value).toBe("4800");
    // PMI was read, so the advanced part opens; the home picked before stays.
    expect((screen.getByTestId("m-pmi") as HTMLInputElement).value).toBe("125");
    expect((screen.getByTestId("m-home") as HTMLSelectElement).value).toBe("3");
    expect(screen.getByTestId("m-fill-note").textContent).toContain("insurance part");
    expect(calls.find((x) => x.c === "read_mortgage_statement")!.a.bytes).toEqual([37, 80, 68, 70]);
  });

  it("shows notes from the summary", async () => {
    setup({}, { mortgage_homes: [], preview_mortgage: summary({ notes: ["Check the rate, start and term."] }) });
    await type("m-rate", "6.5");
    await waitFor(() => expect(screen.getByTestId("m-note").textContent).toContain("Check the rate"));
  });
});
