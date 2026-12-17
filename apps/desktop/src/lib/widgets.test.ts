import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import SpendingWidget from "./SpendingWidget.svelte";
import BudgetWidget from "./BudgetWidget.svelte";
import GoalsWidget from "./GoalsWidget.svelte";
import InvestmentsWidget from "./InvestmentsWidget.svelte";
import RecurringWidget from "./RecurringWidget.svelte";
import NetWorthWidget from "./NetWorthWidget.svelte";
import { setHideAmounts } from "./money";
import { rangeChange, rangeRequest } from "./netWorthRange";

afterEach(() => {
  cleanup();
  setHideAmounts(false);
});

const today = new Date("2026-11-06T12:00:00Z");
const mock = (answers: Record<string, unknown>) => vi.fn(async (cmd: string) => {
  if (cmd in answers) return answers[cmd];
  throw new Error(cmd);
});

const pace = { thisMonth: "2026-11-01", lastMonth: "2026-10-01", thisDays: [0, 4000, 4000, 4000, 5000, 5000], lastDays: Array.from({ length: 31 }, (_, i) => (i < 2 ? 0 : 150000)), thisTotal: 5000, lastSameDay: 150000, lastTotal: 150000 };

describe("Spending widget", () => {
  it("shows this month's total and how it compares with last month", async () => {
    const go = vi.fn();
    render(SpendingWidget, { invoke: mock({ spending_pace: pace }), today, onnavigate: go });
    expect(await screen.findByText("$50 this month")).toBeTruthy();
    expect(screen.getByText("$1,450 less than this time last month")).toBeTruthy();
    expect(screen.getByRole("img", { name: "Spending in November and October" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Open Cash flow" }));
    expect(go).toHaveBeenCalledWith("Cash flow");
  });
  it("can show this month alone", async () => {
    render(SpendingWidget, { invoke: mock({ spending_pace: pace }), today, compare: "none" });
    expect(await screen.findByRole("img", { name: "Spending in November" })).toBeTruthy();
    expect(screen.queryByText(/than this time last month/)).toBeNull();
  });
  it("hides every amount when Hide amounts is on", async () => {
    setHideAmounts(true);
    render(SpendingWidget, { invoke: mock({ spending_pace: pace }), today });
    expect(await screen.findByText("$••••• this month")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/\$\d/);
  });
  it("says so when there is no spending", async () => {
    render(SpendingWidget, { invoke: mock({ spending_pace: { ...pace, thisDays: [0], lastDays: [0], thisTotal: 0, lastTotal: 0, lastSameDay: 0 } }), today });
    expect(await screen.findByText(/No spending yet this month/)).toBeTruthy();
  });
});

describe("Budget widget", () => {
  it("shows income, expenses and goals for the month", async () => {
    render(BudgetWidget, {
      today,
      invoke: mock({
        categories: [{ category: "Paycheck", cents: 500000 }],
        recurring: [],
        budget_status: [{ category: "Groceries", budgetCents: 60000, spentCents: 20000, remainingCents: 40000 }, { category: "Total", budgetCents: 300000, spentCents: 120000, remainingCents: 180000 }],
        goals: [{ name: "Trip", targetCents: 300000, savedCents: 0, byDate: "2027-06-01", monthsLeft: 7, monthlyNeededCents: 42900, percent: 0, status: "on_track", typicalMonthlyCents: null }],
      }),
    });
    expect(await screen.findByText("$1,200 spent")).toBeTruthy();
    expect(screen.getByText("$1,800 left")).toBeTruthy();
    expect(screen.getByText("$5,000 earned")).toBeTruthy();
    expect(screen.getByText("$429 a month to stay on track")).toBeTruthy();
  });
  it("shows overspending in red words", async () => {
    render(BudgetWidget, { today, invoke: mock({ categories: [], recurring: [], budget_status: [{ category: "Total", budgetCents: 100000, spentCents: 130000, remainingCents: -30000 }], goals: [] }) });
    expect(await screen.findByText("$300 over")).toBeTruthy();
  });
  it("asks for a budget when there is none", async () => {
    render(BudgetWidget, { today, invoke: mock({ categories: [], recurring: [], budget_status: [], goals: [] }) });
    expect(await screen.findByText(/Set a monthly budget/)).toBeTruthy();
  });
});

describe("Goals widget", () => {
  it("lists goals soonest first with their status", async () => {
    render(GoalsWidget, {
      invoke: mock({
        goals: [
          { name: "House", targetCents: 6000000, savedCents: 1500000, byDate: "2029-01-01", monthsLeft: 26, monthlyNeededCents: 1, percent: 25, status: "behind", typicalMonthlyCents: null },
          { name: "Emergency fund", targetCents: 1000000, savedCents: 1000000, byDate: "", monthsLeft: 0, monthlyNeededCents: 0, percent: 100, status: "done", typicalMonthlyCents: null },
          { name: "Trip", targetCents: 300000, savedCents: 100000, byDate: "2027-06-01", monthsLeft: 7, monthlyNeededCents: 1, percent: 33, status: "on_track", typicalMonthlyCents: null },
        ],
      }),
    });
    await screen.findByText("Trip");
    const names = [...document.querySelectorAll(".name")].map((e) => e.textContent);
    expect(names).toEqual(["Trip", "House", "Emergency fund"]);
    expect(screen.getByText("At risk")).toBeTruthy();
    expect(screen.getByText("$26,000 of $73,000")).toBeTruthy();
  });
});

describe("Investments widget", () => {
  const series = {
    grain: "month",
    assetClasses: ["Cash", "Taxable investments", "Tax-deferred", "Tax-free", "Home and property", "Other assets"],
    debtClasses: [],
    periods: [
      { period: "2026-10", end: "2026-10-31", assets: [100, 1000000, 2000000, 0, 0, 0], debts: [], assetsCents: 0, debtsCents: 0, netWorthCents: 0, changeCents: 0, incomeCents: 0, spendingCents: 0 },
      { period: "2026-11", end: "2026-11-06", assets: [100, 1100000, 1950000, 0, 0, 0], debts: [], assetsCents: 0, debtsCents: 0, netWorthCents: 0, changeCents: 0, incomeCents: 0, spendingCents: 0 },
    ],
    accounts: [
      { id: 1, name: "Brokerage", kind: "brokerage", owed: false, class: 1, values: [1000000, 1100000] },
      { id: 2, name: "401k", kind: "retirement", owed: false, class: 2, values: [2000000, 1950000] },
      { id: 3, name: "Checking", kind: "checking", owed: false, class: 0, values: [100, 100] },
    ],
    firstDay: "2026-01-01", owners: [], business: false,
  };
  it("adds up invested accounts and lists the biggest movers", async () => {
    render(InvestmentsWidget, { invoke: mock({ net_worth_series: series, holdings: [] }) });
    expect(await screen.findByText("$30,500")).toBeTruthy();
    expect(screen.getByText("Up $500 (1.7%) this month")).toBeTruthy();
    const names = [...document.querySelectorAll(".name")].map((e) => e.textContent);
    expect(names).toEqual(["Brokerage", "401k"]);
    expect(screen.getByText("↑ 10.0%")).toBeTruthy();
    expect(screen.getByText("↓ 2.5%")).toBeTruthy();
  });
  it("falls back to saved holdings", async () => {
    render(InvestmentsWidget, { invoke: mock({ net_worth_series: { ...series, accounts: [], periods: [] }, holdings: [{ name: "VTI", valueCents: 300000, class: "us_stock", expenseBp: 3, singleStock: false }, { name: "BND", valueCents: 100000, class: "bond", expenseBp: 3, singleStock: false }] }) });
    expect(await screen.findByText("Largest holdings")).toBeTruthy();
    expect(screen.getByText("75%")).toBeTruthy();
  });
});

describe("Recurring widget", () => {
  it("lists what is coming up next", async () => {
    render(RecurringWidget, {
      today,
      invoke: mock({ recurring: [{ payee: "Netflix", cadence: "monthly", typicalCents: -1599, timesSeen: 6, lastSeen: "2026-10-20", nextExpected: "2026-11-20", yearlyCents: -19188 }] }),
    });
    expect(await screen.findByText("Netflix")).toBeTruthy();
    expect(screen.getByText("$16")).toBeTruthy();
  });
});

describe("Net worth widget", () => {
  it("maps ranges to a series request and works out the change", () => {
    expect(rangeRequest("1m")).toEqual({ grain: "week", periods: 5 });
    expect(rangeRequest("all")).toEqual({ grain: "month", periods: 0 });
    expect(rangeRequest("x")).toEqual({ grain: "month", periods: 12 });
    expect(rangeChange(null)).toBeNull();
    const p = (nw: number, ch: number) => ({ period: "", end: "2026-11-01", assets: [], debts: [], assetsCents: 0, debtsCents: 0, netWorthCents: nw, changeCents: ch, incomeCents: 0, spendingCents: 0 });
    const c = rangeChange({ grain: "month", assetClasses: [], debtClasses: [], periods: [p(110, 10), p(120, 10)], accounts: [], firstDay: null, owners: [], business: false })!;
    expect(c).toEqual({ now: 120, change: 20, pct: 0.2 });
  });
  it("shows net worth and the change over the range", async () => {
    const p = (end: string, nw: number, ch: number) => ({ period: end.slice(0, 7), end, assets: [], debts: [], assetsCents: 0, debtsCents: 0, netWorthCents: nw, changeCents: ch, incomeCents: 0, spendingCents: 0 });
    const series = { grain: "month", assetClasses: [], debtClasses: [], periods: [p("2026-09-30", 10000000, 0), p("2026-10-31", 10500000, 500000), p("2026-11-06", 9900000, -600000)], accounts: [], firstDay: null, owners: [], business: false };
    render(NetWorthWidget, { invoke: mock({ net_worth_series: series }), range: "1y" });
    expect(await screen.findByText("$99,000")).toBeTruthy();
    expect(screen.getByText("Down $1,000 (1.0%) over the last 1 year")).toBeTruthy();
    await waitFor(() => expect(screen.getByRole("img", { name: "Net worth over time" })).toBeTruthy());
  });
});
