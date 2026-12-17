import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";

// jsdom has no Web Animations, which the card list's slide and flip use: finish them at once.
Element.prototype.animate ??= function () {
  const a = { onfinish: null as null | (() => void), cancel() {}, finish() {}, play() {}, pause() {}, currentTime: 0, finished: Promise.resolve() };
  queueMicrotask(() => a.onfinish?.());
  return a as unknown as Animation;
};
const goalRows = () => [...document.querySelectorAll<HTMLElement>('[data-testid="goal-list"] .tb-card')];
const debtRows = () => [...document.querySelectorAll<HTMLElement>('[data-testid="pay-down"] .tb-card')];
const openCard = (name: string) => screen.getByRole("button", { name: new RegExp(`^${name},`) });
import { afterEach, describe, expect, it } from "vitest";
import Goals from "./Goals.svelte";
import { GOAL_IDEAS, goalFromIdea, goalMeta } from "./goalStatus";
import { suggestPicture } from "./goalArt";
import { highest, perYear, stackedAreas, thin, ticks } from "./payDownChart";
import type { GoalRow, PayDown } from "./api";

const row: GoalRow = {
  name: "Trip",
  kind: "save",
  image: "trip",
  targetCents: 500000,
  savedCents: 100000,
  byDate: "2027-06-01",
  monthsLeft: 7,
  monthlyNeededCents: 57143,
  percent: 20,
  percentRaw: 20,
  status: "ahead",
  monthsAhead: 3,
  projected: "2027-03",
  typicalMonthlyCents: 200000,
  spendingReduces: true,
};

const payDown: PayDown = {
  debts: [
    { accountId: 7, name: "Visa", group: "Credit card", balanceCents: 300000, aprBp: 2199, paymentCents: 9000, assumed: false, excluded: false, paidOff: "2029-11", goal: null, image: "", byDate: "" },
    { accountId: 8, name: "Car", group: "Auto loan", balanceCents: 900000, aprBp: 750, paymentCents: 20000, assumed: true, excluded: false, paidOff: "2030-08", goal: null, image: "", byDate: "", startCents: 1500000 },
  ],
  included: ["Visa", "Car"],
  principalCents: 1200000,
  mode: "planned",
  extraCents: 0,
  ways: [
    { mode: "planned", feasible: true, months: 44, debtFree: "2030-08", interestCents: 210000, totalCents: 1410000 },
    { mode: "avalanche", feasible: true, months: 40, debtFree: "2030-04", interestCents: 180000, totalCents: 1380000 },
    { mode: "snowball", feasible: true, months: 40, debtFree: "2030-04", interestCents: 181000, totalCents: 1381000 },
  ],
  timeline: [
    { month: "2026-12", balances: [300000, 900000], interestCents: 0, principalCents: 0 },
    { month: "2027-01", balances: [296000, 885000], interestCents: 11000, principalCents: 19000 },
    { month: "2028-01", balances: [0, 500000], interestCents: 3000, principalCents: 26000 },
  ],
};

function fake(calls: [string, unknown][], rows: unknown[] = [row], accounts: unknown[] = [], pd: PayDown = payDown) {
  return async (c: string, a?: unknown) => {
    calls.push([c, a]);
    return c === "goals" ? rows : c === "accounts" ? accounts : c === "pay_down" ? pd : null;
  };
}

describe("Goals", () => {
  afterEach(cleanup);

  it("shows each goal with its picture, status, date and progress", async () => {
    render(Goals, { invoke: fake([]) });
    await waitFor(() => expect(goalRows().length).toBe(1));
    const t = goalRows()[0].textContent!;
    expect(t).toContain("Trip");
    expect(t).toContain("Ahead");
    expect(t).toContain("Jun 2027 (3 months ahead)");
    expect(t).toContain("20% of $5,000");
    expect(goalRows()[0].querySelector('[data-art="trip"]')).not.toBeNull();
    expect(within(goalRows()[0]).getByRole("progressbar").getAttribute("aria-valuenow")).toBe("20");
    expect(screen.getByTestId("goals-saved").textContent).toBe("$1,000");
    expect(screen.queryByTestId("goals-empty")).toBeNull();
  });

  it("shows an empty state with no figures before any goal is set", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls, []) });
    const empty = await screen.findByTestId("goals-empty");
    // Nothing that could read as the person's own money: no tiles, no list, no dollar amounts.
    expect(screen.queryByTestId("goals-saved")).toBeNull();
    expect(screen.queryByTestId("goal-list")).toBeNull();
    expect(screen.getByTestId("goals").textContent).not.toMatch(/\$\d|\d+ of \d+|\d+%/);
    expect(empty.textContent).toContain("No goals yet");
    expect(screen.queryByText("Example")).toBeNull();
  });

  it("starts a goal from an idea with only its name and picture", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls, []) });
    await screen.findByTestId("goals-empty");
    await fireEvent.click(screen.getAllByTestId("goal-idea")[0]);
    const dlg = await screen.findByTestId("goal-dialog");
    expect(dlg.textContent).toContain("New goal");
    expect((screen.getByLabelText("Goal name") as HTMLInputElement).value).toBe("Emergency fund");
    expect((screen.getByLabelText("Goal target") as HTMLInputElement).value).toBe("");
    expect((screen.getByLabelText("Planned each month") as HTMLInputElement).value).toBe("");
    // Nothing is saved until the person enters an amount.
    await fireEvent.click(screen.getByTestId("goal-save"));
    expect(calls.some(([c]) => c === "set_goal")).toBe(false);
    await fireEvent.input(screen.getByLabelText("Goal target"), { target: { value: "8000" } });
    await fireEvent.click(screen.getByTestId("goal-save"));
    await waitFor(() => expect(calls.some(([c]) => c === "set_goal")).toBe(true));
    const g = (calls.find(([c]) => c === "set_goal")![1] as { goal: Record<string, unknown> }).goal;
    expect(g).toMatchObject({ name: "Emergency fund", kind: "save", targetCents: 800000, savedCents: 0, image: "umbrella" });
  });

  it("adds a goal in cents with an optional month and year", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls, [row]) });
    await waitFor(() => screen.getByTestId("goal-add"));
    await fireEvent.click(screen.getByTestId("goal-add"));
    await fireEvent.input(screen.getByLabelText("Goal name"), { target: { value: " Car " } });
    await fireEvent.input(screen.getByLabelText("Goal target"), { target: { value: "12,000" } });
    await fireEvent.change(screen.getByLabelText("Target month"), { target: { value: "1" } });
    await fireEvent.change(screen.getByLabelText("Target year"), { target: { value: "2030" } });
    await fireEvent.input(screen.getByLabelText("Planned each month"), { target: { value: "300" } });
    await fireEvent.click(screen.getByTestId("goal-save"));
    await waitFor(() => expect(calls.some(([c]) => c === "set_goal")).toBe(true));
    expect((calls.find(([c]) => c === "set_goal")![1] as { goal: unknown }).goal).toEqual({
      name: "Car",
      kind: "save",
      targetCents: 1200000,
      savedCents: 0,
      byDate: "2030-01-01",
      image: "car",
      monthlyCents: 30000,
      spendingReduces: true,
    });
  });

  it("counts a goal from accounts and can keep spending from lowering it", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls, [row], [{ id: 4, name: "Savings", kind: "savings", balanceCents: 600000 }]) });
    await waitFor(() => screen.getByTestId("goal-add"));
    await fireEvent.click(screen.getByTestId("goal-add"));
    await fireEvent.input(screen.getByLabelText("Goal name"), { target: { value: "Roof" } });
    await fireEvent.input(screen.getByLabelText("Goal target"), { target: { value: "3000" } });
    await fireEvent.click(screen.getByLabelText("Count Savings"));
    await fireEvent.input(screen.getByLabelText("Amount from Savings"), { target: { value: "1000" } });
    expect(screen.queryByLabelText("Goal saved so far")).toBeNull();
    await fireEvent.click(screen.getByRole("switch"));
    await fireEvent.click(screen.getByTestId("goal-save"));
    await waitFor(() => expect(calls.some(([c]) => c === "set_goal")).toBe(true));
    expect((calls.find(([c]) => c === "set_goal")![1] as { goal: unknown }).goal).toMatchObject({
      name: "Roof",
      savedCents: 0,
      links: [{ accountId: 4, cents: 100000 }],
      spendingReduces: false,
    });
  });

  it("explains bad input without calling the app", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls, [row]) });
    await waitFor(() => screen.getByTestId("goal-add"));
    await fireEvent.click(screen.getByTestId("goal-add"));
    await fireEvent.click(screen.getByTestId("goal-save"));
    expect(screen.getByRole("alert").textContent).toContain("name");
    await fireEvent.input(screen.getByLabelText("Goal name"), { target: { value: "X" } });
    await fireEvent.input(screen.getByLabelText("Goal target"), { target: { value: "100" } });
    await fireEvent.change(screen.getByLabelText("Target month"), { target: { value: "3" } });
    await fireEvent.click(screen.getByTestId("goal-save"));
    expect(screen.getByRole("alert").textContent).toContain("month and a year");
    expect(calls.some(([c]) => c === "set_goal")).toBe(false);
  });

  it("removes a goal from its settings after asking", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls) });
    await waitFor(() => openCard("Trip"));
    await fireEvent.click(openCard("Trip"));
    await fireEvent.click(await screen.findByTestId("goal-remove"));
    await fireEvent.click(screen.getByTestId("goal-remove-yes"));
    await waitFor(() => expect(calls.some(([c]) => c === "remove_goal")).toBe(true));
    expect(calls.find(([c]) => c === "remove_goal")![1]).toEqual({ name: "Trip" });
  });

  it("lists every debt on Pay down with totals, ways to pay and assumed figures marked", async () => {
    const calls: [string, unknown][] = [];
    render(Goals, { invoke: fake(calls) });
    await waitFor(() => screen.getByTestId("tab-pay"));
    await fireEvent.click(screen.getByTestId("tab-pay"));
    await waitFor(() => expect(screen.getByTestId("pay-down")).toBeTruthy());
    expect(screen.getByTestId("pd-principal").textContent).toBe("$12,000");
    expect(screen.getByTestId("pd-free").textContent).toBe("August 2030");
    expect(debtRows().length).toBe(2);
    const car = debtRows().find((d) => d.textContent!.includes("Car"))!;
    expect(car.textContent).toContain("40% paid");
    expect(debtRows()[0].textContent).toContain("1st");
    expect(within(car).getByText("assumed")).toBeTruthy();
    expect(screen.getByTestId("pd-chart").querySelectorAll("path").length).toBe(4);
    expect(screen.getByTestId("pd-ways").textContent).toContain("saves $300 in interest");
    await fireEvent.click(screen.getByTestId("way-avalanche"));
    await waitFor(() => expect(calls.some(([c]) => c === "set_pay_down_settings")).toBe(true));
    expect(calls.find(([c]) => c === "set_pay_down_settings")![1]).toEqual({ settings: { mode: "avalanche", extraCents: 0, excluded: [] } });
    await fireEvent.click(openCard("Car"));
    expect((screen.getByLabelText("Rate for Car") as HTMLInputElement).value).toBe("7.5");
    await fireEvent.click(screen.getByText("Leave out"));
    await waitFor(() => expect(calls.filter(([c]) => c === "set_pay_down_settings").length).toBe(2));
    expect((calls.filter(([c]) => c === "set_pay_down_settings")[1][1] as { settings: { excluded: number[] } }).settings.excluded).toEqual([8]);
  });

  it("opens a mortgage's full details from its card", async () => {
    const calls: [string, unknown][] = [];
    const home = { accountId: 9, name: "Home loan", group: "Mortgage", balanceCents: 28000000, aprBp: 650, paymentCents: 189621, assumed: false, excluded: false, paidOff: "2051-12", goal: null, image: "", byDate: "", startCents: 30000000 };
    render(Goals, { invoke: fake(calls, [row], [], { ...payDown, debts: [...payDown.debts, home] }), tab: "pay_down" });
    await waitFor(() => expect(debtRows().length).toBe(3));
    await fireEvent.click(openCard("Home loan"));
    await fireEvent.click(screen.getByTestId("mortgage-details"));
    expect(screen.getByTestId("mortgage-dialog").textContent).toContain("save as you type");
    await waitFor(() => expect(calls.some(([c, a]) => c === "mortgage_details" && (a as { accountId: number }).accountId === 9)).toBe(true));
    // Cards that aren't mortgages don't offer it.
    await fireEvent.click(openCard("Car"));
    expect(screen.queryAllByTestId("mortgage-details").length).toBeLessThanOrEqual(1);
  });

  it("shows an empty state, not example debts, when there are none", async () => {
    const calls: [string, unknown][] = [];
    const none = { ...payDown, debts: [], included: [], principalCents: 0, timeline: [] };
    render(Goals, { invoke: fake(calls, [row], [], none), tab: "pay_down" });
    const empty = await screen.findByTestId("paydown-empty");
    expect(empty.textContent).toContain("No debts to pay down");
    expect(screen.queryByTestId("pay-down")).toBeNull();
    expect(screen.getByTestId("goals").textContent).not.toMatch(/\$\d/);
    const went: string[] = [];
    const on = (e: Event) => went.push(String((e as CustomEvent).detail));
    window.addEventListener("golden:navigate", on);
    await fireEvent.click(screen.getByTestId("paydown-empty-loans"));
    window.removeEventListener("golden:navigate", on);
    expect(went).toEqual(["Loans"]);
  });

  it("is hidden in a plain browser", async () => {
    render(Goals, {});
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByTestId("goals")).toBeNull();
  });

  it("says which alternate plan it is editing and tags goals changed in it", async () => {
    const changed = { ...row, id: "aaaaaaaaaaaa" };
    const invoke = async (c: string) =>
      c === "goals" ? [changed] : c === "viewed_plan" ? { id: 3, name: "Retire at 60" } : c === "item_states" ? { aaaaaaaaaaaa: "changed" } : c === "accounts" ? [] : null;
    render(Goals, { invoke });
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("Retire at 60"));
    await waitFor(() => expect(goalRows()[0].textContent).toContain("Changed in this plan"));
  });
});

describe("goal helpers", () => {
  it("words the date, pace and no-date cases", () => {
    expect(goalMeta({ ...row, monthsAhead: -2 })).toBe("Jun 2027 (2 months behind)");
    expect(goalMeta({ ...row, monthsAhead: 0 })).toBe("Jun 2027");
    expect(goalMeta({ ...row, byDate: "", status: "no_date", projected: "2028-04" })).toBe("No target date · on pace for Apr 2028");
    expect(goalMeta({ ...row, status: "unknown", monthsAhead: null })).toContain("import a few months");
  });

  it("offers ideas with no amounts or dates", () => {
    for (const idea of GOAL_IDEAS) {
      const g = goalFromIdea(idea);
      expect(g).toMatchObject({ targetCents: 0, savedCents: 0, byDate: "", percent: 0 });
      expect(g.monthlyCents ?? 0).toBe(0);
    }
  });

  it("suggests pictures from names and debt kinds", () => {
    expect(suggestPicture("Emergency fund")).toBe("umbrella");
    expect(suggestPicture("Hawaii vacation")).toBe("trip");
    expect(suggestPicture("Something")).toBe("jar");
    expect(suggestPicture("Chase", true, "Credit card")).toBe("card");
    expect(suggestPicture("Home", true, "Mortgage")).toBe("key");
  });

  it("stacks balances and sums years", () => {
    const pts = payDown.timeline;
    expect(highest(pts)).toBe(1200000);
    const s = stackedAreas(pts, 100, 50, 1200000);
    expect(s.paths.length).toBe(2);
    expect(s.paths[0].startsWith("M0.0,37.5")).toBe(true);
    expect(perYear(pts)).toEqual([
      { year: "2027", principal: 19000, interest: 11000 },
      { year: "2028", principal: 26000, interest: 3000 },
    ]);
    expect(ticks(1200000)).toEqual([0, 300000, 600000, 900000, 1200000]);
    const many = Array.from({ length: 361 }, (_, i) => ({ month: String(i), balances: [i], interestCents: 0, principalCents: 0 }));
    const t = thin(many);
    expect(t.length).toBeLessThanOrEqual(121);
    expect(t[t.length - 1].month).toBe("360");
  });
});
