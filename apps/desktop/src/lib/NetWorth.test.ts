import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import NetWorth from "./NetWorth.svelte";
import { groupAccounts, spark } from "./NetWorthAccounts.svelte";

// jsdom has no ResizeObserver; the chart measures its width with one.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;
// Nor Web Animations, which Svelte's slide, fade and flip use: finish them at once.
Element.prototype.animate ??= function () {
  const a = { onfinish: null as null | (() => void), cancel() {}, finish() {}, play() {}, pause() {}, currentTime: 0, finished: Promise.resolve() };
  queueMicrotask(() => a.onfinish?.());
  return a as unknown as Animation;
};

const classes = {
  assetClasses: ["Cash", "Taxable investments", "Tax-deferred", "Tax-free", "Home and property", "Other assets"],
  debtClasses: ["Credit cards", "Mortgage", "Loans and other debts"],
};
function series(grain: string, owners = [{ id: "joint", label: "Joint" }], business = false) {
  return {
    grain,
    ...classes,
    periods: [
      { period: "2026-09", end: "2026-09-30", assets: [350000, 0, 0, 0, 0, 0], debts: [0, 0, 0], assetsCents: 350000, debtsCents: 0, netWorthCents: 350000, changeCents: 350000, incomeCents: 500000, spendingCents: 150000 },
      { period: "2026-10", end: "2026-10-31", assets: [700000, 0, 0, 0, 0, 0], debts: [20000, 0, 0], assetsCents: 700000, debtsCents: 20000, netWorthCents: 680000, changeCents: 330000, incomeCents: 500000, spendingCents: 170000 },
    ],
    accounts: [
      { id: 1, name: "Checking", kind: "checking", owed: false, class: 0, values: [350000, 700000] },
      { id: 2, name: "Visa", kind: "credit", owed: true, class: 0, values: [0, -20000] },
    ],
    firstDay: "2026-09-01",
    owners,
    business,
  };
}

function fake(calls: [string, unknown][], opts: { owners?: { id: string; label: string }[]; business?: boolean } = {}) {
  return async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    if (cmd === "net_worth_series") return series((args as { grain: string }).grain, opts.owners, opts.business);
    if (cmd === "household") return { people: [{ id: "a", name: "Ana", birthDate: "1976-01-01", retireAge: 65, ssAnnualCents: 0 }], streams: [], events: [{ label: "House", year: 2028, cents: 1 }] };
    if (cmd === "plan_needs_setup") return false;
    if (cmd === "run_plan")
      return {
        years: [
          { year: 2027, age: 51, balanceCents: 900000, p10Cents: 800000, p50Cents: 900000, p90Cents: 1000000, spendingCents: 100, taxesCents: 10, agiCents: 100 },
          { year: 2028, age: 52, balanceCents: 1000000, p50Cents: 1000000, spendingCents: 100, taxesCents: 10 },
        ],
        milestones: [{ key: "retire", label: "Work ends", year: 2027, age: 51 }],
      };
    return null;
  };
}

describe("NetWorth", () => {
  afterEach(() => {
    cleanup();
    localStorage.clear();
  });

  it("shows today's net worth, the chart, the panel and the accounts", async () => {
    const calls: [string, unknown][] = [];
    render(NetWorth, { invoke: fake(calls) });
    await waitFor(() => expect(screen.getByTestId("nw-chart")).toBeTruthy());
    expect(calls[0]).toEqual(["net_worth_series", { grain: "month", periods: 24, owner: null, side: null }]);
    expect(screen.getByText("October 2026")).toBeTruthy();
    expect(screen.getByText("Investable assets")).toBeTruthy();
    expect(document.querySelector('[data-group="a0"]')).toBeTruthy();
    expect(document.querySelector('[data-group="d0"]')).toBeTruthy();
    expect(screen.getAllByText("Checking").length).toBeGreaterThan(0);
  });

  it("opens on today's figure, starts at the first statement, and goes back to today when the pointer leaves", async () => {
    const empty = (period: string, end: string) => ({ period, end, assets: [0, 0, 0, 0, 0, 0], debts: [0, 0, 0], assetsCents: 0, debtsCents: 0, netWorthCents: 0, changeCents: 0, incomeCents: 0, spendingCents: 0 });
    const base = fake([]);
    const invoke = async (cmd: string, args?: unknown) => {
      if (cmd !== "net_worth_series") return base(cmd, args);
      const s = series("month");
      return { ...s, periods: [empty("2026-07", "2026-07-31"), empty("2026-08", "2026-08-31"), ...s.periods] };
    };
    render(NetWorth, { invoke });
    await waitFor(() => expect(screen.getByTestId("nw-figure").textContent).toBe("$6,800"));
    expect(screen.queryByText(/since July 2026/)).toBeNull();
    expect(screen.getAllByText(/since September 2026/).length).toBeGreaterThan(0);
    const head = () => document.querySelector(".panel h3")?.textContent;
    const chart = screen.getByTestId("nw-chart");
    await fireEvent.keyDown(chart, { key: "Home" });
    await waitFor(() => expect(head()).toBe("September 2026"));
    await fireEvent.pointerLeave(chart);
    await waitFor(() => expect(head()).toBe("October 2026"));
    expect(screen.getByTestId("nw-figure").textContent).toBe("$6,800");
  });

  it("scrubs with the slider and the arrow keys", async () => {
    render(NetWorth, { invoke: fake([]) });
    await waitFor(() => expect(screen.getByText("October 2026")).toBeTruthy());
    await fireEvent.keyDown(screen.getByTestId("nw-chart"), { key: "ArrowLeft" });
    await waitFor(() => expect(screen.getByText("September 2026")).toBeTruthy());
    const slider = screen.getByLabelText("Choose a period") as HTMLInputElement;
    await fireEvent.input(slider, { target: { value: "1" } });
    await waitFor(() => expect(screen.getByText("October 2026")).toBeTruthy());
  });

  it("changes grain and goes back to the first statement", async () => {
    const calls: [string, unknown][] = [];
    render(NetWorth, { invoke: fake(calls) });
    await waitFor(() => expect(screen.getByTestId("nw-chart")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Quarter" }));
    await waitFor(() => expect(calls.some(([c, a]) => c === "net_worth_series" && (a as { grain: string }).grain === "quarter")).toBe(true));
    await fireEvent.click(screen.getByRole("button", { name: "All" }));
    await waitFor(() => expect(calls.some(([, a]) => (a as { periods?: number })?.periods === 0)).toBe(true));
  });

  it("adds the plan's years and markers in the lifetime view", async () => {
    const calls: [string, unknown][] = [];
    render(NetWorth, { invoke: fake(calls) });
    await waitFor(() => expect(screen.getByTestId("nw-chart")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Lifetime with plan" }));
    await waitFor(() => expect(screen.getByTestId("nw-marker-retire")).toBeTruthy());
    expect(calls.some(([c, a]) => c === "net_worth_series" && (a as { grain: string; periods: number }).grain === "year")).toBe(true);
    expect(calls.some(([c]) => c === "run_plan")).toBe(true);
    await fireEvent.keyDown(screen.getByTestId("nw-chart"), { key: "End" });
    await waitFor(() => expect(screen.getByText("2028, age 52")).toBeTruthy());
    expect(screen.getByText("Taxes")).toBeTruthy();
  });

  it("offers owner and side filters when the data has them", async () => {
    const calls: [string, unknown][] = [];
    const owners = [{ id: "a", label: "Ana" }, { id: "b", label: "Ben" }, { id: "joint", label: "Joint" }];
    render(NetWorth, { invoke: fake(calls, { owners, business: true }) });
    await waitFor(() => expect(screen.getByLabelText("Whose")).toBeTruthy());
    await fireEvent.change(screen.getByLabelText("Whose"), { target: { value: "a" } });
    await waitFor(() => expect(calls.some(([, a]) => (a as { owner?: string })?.owner === "a")).toBe(true));
    await fireEvent.click(screen.getByRole("button", { name: "Business" }));
    await waitFor(() => expect(calls.some(([, a]) => (a as { side?: string })?.side === "business")).toBe(true));
  });

  it("collapses a group and remembers it", async () => {
    render(NetWorth, { invoke: fake([]) });
    await waitFor(() => expect(document.querySelector('[data-group="a0"]')).toBeTruthy());
    const head = document.querySelector('[data-group="a0"] button.tb-cards-toggle') as HTMLButtonElement;
    expect(head.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.click(head);
    expect(head.getAttribute("aria-expanded")).toBe("false");
    expect(JSON.parse(localStorage.getItem("golden.netWorthGroups")!).closed).toEqual(["a0"]);
  });

  it("shows a way in when there is nothing yet", async () => {
    const empty = async (cmd: string) => (cmd === "net_worth_series" ? { ...series("month"), periods: [], accounts: [] } : null);
    render(NetWorth, { invoke: empty, onnavigate: () => {} });
    await waitFor(() => expect(screen.getByText(/Import a statement or add an account/)).toBeTruthy());
  });
});

describe("account groups", () => {
  it("groups by kind, totals and changes, in a remembered order", () => {
    const accounts = series("month").accounts;
    const colors = { assets: ["a", "b", "c", "d", "e", "f"], debts: ["x", "y", "z"] };
    const g = groupAccounts(accounts, classes.assetClasses, classes.debtClasses, colors);
    expect(g.map((x) => [x.key, x.name, x.totalCents, x.changeCents])).toEqual([
      ["a0", "Cash", 700000, 350000],
      ["d0", "Credit cards", 20000, 20000],
    ]);
    expect(groupAccounts(accounts, classes.assetClasses, classes.debtClasses, colors, ["d0"])[0].key).toBe("d0");
  });
  it("draws a sparkline", () => {
    expect(spark([1])).toBe("");
    expect(spark([0, 10], 96, 26)).toBe("M0.0,24.0L96.0,2.0");
  });
});
