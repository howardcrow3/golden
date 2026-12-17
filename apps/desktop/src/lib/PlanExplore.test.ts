import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import PlanExplore from "./PlanExplore.svelte";

const yp = (year: number, age: number) => ({
  year, age, balanceCents: 100_000_000 + (year - 2026) * 1_000_000, spendingCents: 6_000_000, taxesCents: 1_000_000,
  p10Cents: 50_000_000, p50Cents: 100_000_000, p90Cents: 200_000_000, agiCents: 8_000_000, incomeTaxCents: 800_000,
  marginalRate: 0.22, earnedCents: 9_000_000, socialSecurityCents: 0, withdrawalsCents: 0, rmdCents: 0, medicareCents: 0,
});
const plan = {
  successRate: 0.9, depletedYear: null, p10Cents: 0, p50Cents: 0, p90Cents: 0, realReturn: 0.04, volatility: 0.12, horizonAge: 95, ssClaimAge: 67,
  years: [yp(2026, 60), yp(2027, 61), yp(2028, 62)], milestones: [{ key: "retire", label: "You retire", year: 2027, age: 61 }],
};
const fake = (saved: boolean) => async (cmd: string) => (cmd === "run_plan" ? plan : cmd === "household_is_saved" ? saved : null);

describe("PlanExplore", () => {
  beforeEach(() => localStorage.clear());
  afterEach(cleanup);

  it("charts the plan from the example household and says the numbers are assumptions", async () => {
    let went = "";
    render(PlanExplore, { invoke: fake(false), onnavigate: (p: string) => (went = p) });
    await waitFor(() => screen.getByTestId("chart-builder"));
    expect(screen.getByTestId("explore-example").textContent).toContain("assumption");
    expect(screen.getByTestId("cb-legend").textContent).toContain("middle outcome");
    await fireEvent.click(screen.getByText("Enter your own details"));
    expect(went).toBe("Retirement");
  });

  it("builds, tables and saves a chart of chosen figures", async () => {
    render(PlanExplore, { invoke: fake(true) });
    await waitFor(() => screen.getByTestId("chart-builder"));
    expect(screen.queryByTestId("explore-example")).toBeNull();
    await fireEvent.click(screen.getByText("Spending and taxes"));
    await fireEvent.click(screen.getByLabelText("Medicare premiums"));
    await fireEvent.click(screen.getByText("Table"));
    const table = screen.getByTestId("cb-table").textContent!;
    expect(table).toContain("Medicare premiums");
    expect(table).toContain("$60,000");
    // Picking a rate starts a new chart, since rates cannot share a money axis.
    await fireEvent.click(screen.getByLabelText(/Tax rate on the next dollar/));
    expect(screen.getByTestId("cb-legend").textContent).toBe("Tax rate on the next dollar");
    await fireEvent.input(screen.getByLabelText("Chart name"), { target: { value: "My rate" } });
    await fireEvent.click(screen.getByText("Save chart"));
    expect(screen.getByRole("status").textContent).toContain("Saved");
    expect(JSON.parse(localStorage.getItem("golden.planCharts")!)[0]).toEqual({ name: "My rate", keys: ["marginal"], type: "bars" });
    await fireEvent.click(screen.getByLabelText("Delete chart My rate"));
    expect(JSON.parse(localStorage.getItem("golden.planCharts")!)).toEqual([]);
  });

  it("steps through the years and shows the milestones of each", async () => {
    render(PlanExplore, { invoke: fake(true), tab: "year" });
    await waitFor(() => screen.getByTestId("year-explorer"));
    expect(screen.getByTestId("ye-year").textContent).toContain("2026");
    await fireEvent.click(screen.getByLabelText("Next year"));
    expect(screen.getByTestId("ye-year").textContent).toContain("2027 · age 61");
    expect(screen.getByTestId("ye-marks").textContent).toContain("You retire");
    expect(screen.getByTestId("ye-balance").textContent).toBe("$1,010,000");
  });

  it("shows an error when the plan cannot be worked out", async () => {
    render(PlanExplore, { invoke: async () => { throw new Error("No plan"); } });
    await waitFor(() => screen.getByRole("alert"));
    expect(screen.getByRole("alert").textContent).toContain("No plan");
  });
});

describe("PlanExplore life map", () => {
  beforeEach(() => localStorage.clear());
  afterEach(cleanup);
  const household = { people: [{ name: "Sam", birthDate: "1966-01-01", retireAge: 61, ssAnnualCents: 0 }, { name: "Alex", birthDate: "", retireAge: 65, ssAnnualCents: 0 }] };
  const inv = async (cmd: string) => (cmd === "run_plan" ? plan : cmd === "household_is_saved" ? true : cmd === "household" ? household : null);

  it("maps a life by chapter with the plan's milestones, and edits chapters", async () => {
    render(PlanExplore, { invoke: inv, tab: "life" });
    await waitFor(() => screen.getByTestId("life-map"));
    await waitFor(() => expect(screen.getByTestId("lm-legend").textContent).toContain("Retirement (61–95"));
    expect(screen.getByTestId("lm-milestones").textContent).toContain("You retire");
    expect(screen.queryByTestId("lm-assumed")).toBeNull();
    await fireEvent.click(screen.getByText("Edit chapters"));
    await fireEvent.click(screen.getByText("Add a chapter"));
    await fireEvent.input(screen.getByLabelText("Chapter 4 name"), { target: { value: "Sailing" } });
    await fireEvent.input(screen.getByLabelText("Chapter 4 starts at age"), { target: { value: "70" } });
    // Applies and saves as typed; no Save button.
    await waitFor(() => expect(screen.getByTestId("lm-legend").textContent).toContain("Sailing (70–95, 26 yrs)"));
    expect(screen.queryByText("Save chapters")).toBeNull();
    await fireEvent.click(screen.getByText("Done"));
    expect(screen.queryByTestId("lm-editor")).toBeNull();
    expect(JSON.parse(localStorage.getItem("golden.lifeChapters")!)).toHaveLength(4);
  });

  it("assumes an age for someone with no birth date", async () => {
    render(PlanExplore, { invoke: inv, tab: "life" });
    await waitFor(() => screen.getByLabelText("Whose life"));
    await fireEvent.change(screen.getByLabelText("Whose life"), { target: { value: "1" } });
    expect(screen.getByTestId("lm-assumed").textContent).toContain("Alex is 40");
  });
});

describe("PlanExplore tax rates", () => {
  afterEach(cleanup);
  const byRate = (year: number, agi: number) => ({
    year, agiCents: agi, taxableCents: agi - 3_220_000, taxCents: 600_000, effectiveRate: 600_000 / agi,
    slices: [{ rate: 0, cents: 3_220_000 }, { rate: 0.1, cents: 2_400_000 }, { rate: 0.12, cents: agi - 5_620_000 }, { rate: 0.22, cents: 0 }],
  });

  it("draws income by bracket for each year, using the plan's filing status", async () => {
    const calls: unknown[] = [];
    const household = { people: [{ name: "Sam", birthDate: "1966-01-01", retireAge: 61, ssAnnualCents: 0 }], filing: "single" };
    const invoke = async (cmd: string, raw?: Record<string, unknown>) => {
      const args = raw as { filing: string; years: { year: number; agiCents: number }[] } | undefined;
      if (cmd === "tax_by_rate") { calls.push(args); return args!.years.map((y) => byRate(y.year, y.agiCents)); }
      return cmd === "run_plan" ? plan : cmd === "household_is_saved" ? true : cmd === "household" ? household : null;
    };
    render(PlanExplore, { invoke, tab: "tax" });
    await waitFor(() => screen.getByTestId("tr-total"));
    expect(calls[0]).toEqual({ filing: "single", years: [{ year: 2026, agiCents: 8_000_000 }, { year: 2027, agiCents: 8_000_000 }, { year: 2028, agiCents: 8_000_000 }] });
    expect(screen.getByTestId("tr-total").textContent).toBe("$18,000");
    expect(screen.getByTestId("tr-top").textContent).toBe("12%");
    // Lifetime: $240,000 of income, $18,000 of tax, 3 years each reaching 10% and 12%.
    expect(screen.getByTestId("tr-avg").textContent).toBe("7.5%");
    const life = screen.getByTestId("tr-lifetime").textContent ?? "";
    expect(life).toContain("$72,000");
    expect(life).toContain("3 of 3");
    expect(life).not.toContain("22%");
    expect(screen.queryByTestId("tr-assumed")).toBeNull();
    // The 22% row has no income in any year, so it is left out.
    expect(screen.queryByLabelText(/taxed at 22%/)).toBeNull();
    await fireEvent.click(screen.getByLabelText("2027: $24,000 taxed at 10%"));
    expect(screen.getByTestId("tr-year").textContent).toContain("Not taxed: $32,200");
    await fireEvent.change(screen.getByLabelText("Filing status"), { target: { value: "head_of_household" } });
    await waitFor(() => expect(calls).toHaveLength(2));
    expect((calls[1] as { filing: string }).filing).toBe("head_of_household");
  });
});

describe("PlanExplore tax strategies", () => {
  afterEach(cleanup);
  const row = (o: string, c: string, legacy: number, tax: number, chance: number, current = false) => ({ withdrawalOrder: o, conversion: c, legacyCents: legacy, lifetimeTaxCents: tax, successRate: chance, current });
  const search = { tried: 4, rows: [
    row("standard", "No conversions", 100_000_000, 30_000_000, 0.9, true),
    row("standard", "Fill the 12% bracket", 120_000_000, 25_000_000, 0.88),
    row("roth_first", "No conversions", 90_000_000, 35_000_000, 0.93),
    row("roth_first", "Fill the 12% bracket", 110_000_000, 28_000_000, 0.91),
  ] };
  const invoke = async (cmd: string) => (cmd === "run_plan" ? plan : cmd === "household_is_saved" ? true : cmd === "tax_plan_search" ? search : null);

  it("lays every strategy out as a grid and names the best on each measure", async () => {
    render(PlanExplore, { invoke, tab: "strategies" });
    await waitFor(() => screen.getByTestId("ts-best"));
    expect(screen.getByTestId("ts-best").textContent).toContain("Fill the 12% bracket");
    expect(screen.getByTestId("ts-best").textContent).toContain("$200,000 more left after tax");
    await fireEvent.click(screen.getByText("Lifetime tax"));
    expect(screen.getByTestId("ts-best").textContent).toContain("$50,000 less tax");
    await fireEvent.click(screen.getByText("Chance the money lasts"));
    expect(screen.getByTestId("ts-best").textContent).toContain("Roth first");
    expect(screen.getByTestId("ts-best").textContent).toContain("93% against your 90%");
    await fireEvent.click(screen.getByLabelText("Roth first, No conversions: 93%"));
    expect(screen.getByTestId("ts-picked").textContent).toContain("lifetime tax $350,000");
  });
});
