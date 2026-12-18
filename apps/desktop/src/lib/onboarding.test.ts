import { describe, expect, it } from "vitest";
import { NAV, type NavItem } from "./navTree";
import { cashFlowReveal, isLocked, isNew, justOpened, markSeen, loadSeen, monthName, monthlyOut, netWorthReveal, opensAfter, revealPaths, shortMoney } from "./onboarding";

const items: NavItem[] = NAV.flatMap((e) => (e.kind === "page" ? [e.item] : e.items));
const item = (label: string) => items.find((i) => i.label === label)!;

describe("stage locks", () => {
  it("keeps import open from the start and opens screens stage by stage", () => {
    for (const l of ["Set up Golden", "Documents", "Banks"]) expect(isLocked(item(l), 1)).toBe(false);
    for (const l of ["Overview", "Net worth", "Transactions"]) {
      expect(isLocked(item(l), 1)).toBe(true);
      expect(isLocked(item(l), 2)).toBe(false);
    }
    expect(isLocked(item("Budget"), 2)).toBe(true);
    expect(isLocked(item("Budget"), 3)).toBe(false);
    expect(isLocked(item("Retirement"), 3)).toBe(true);
    expect(isLocked(item("Retirement"), 4)).toBe(false);
  });
  it("opens each stage's own work when that stage starts", () => {
    // Stage 2 tidies on Recurring and Transactions; stage 3 adds the home on Loans.
    expect(opensAfter("Recurring")).toBe(1);
    expect(opensAfter("Loans")).toBeLessThan(3);
  });
  it("opens nothing for good once setup is done", () => {
    expect(items.filter((i) => isLocked(i, 4))).toEqual([]);
  });
  it("marks what the last stage opened as new until it is visited", () => {
    const opened = justOpened(items, 2).map((i) => i.label);
    expect(opened).toContain("Net worth");
    expect(opened).not.toContain("Budget");
    expect(isNew(item("Net worth"), 2, [])).toBe(true);
    expect(isNew(item("Net worth"), 2, ["Net worth"])).toBe(false);
    expect(isNew(item("Net worth"), 1, [])).toBe(false);
    localStorage.clear();
    expect(markSeen(loadSeen(), "Budget")).toEqual(["Budget"]);
    expect(loadSeen()).toEqual(["Budget"]);
  });
});

describe("reveal figures", () => {
  it("adds up net worth and its change", () => {
    expect(netWorthReveal([])).toBeNull();
    expect(netWorthReveal([{ month: "2024-03", netWorthCents: 100 }, { month: "2026-11", netWorthCents: 350 }])).toEqual({ nowCents: 350, changeCents: 250, since: "2024-03" });
  });
  it("totals money going out on a schedule as a month", () => {
    const r = (typicalCents: number, yearlyCents: number) => ({ payee: "x", cadence: "monthly", typicalCents, timesSeen: 3, lastSeen: "", nextExpected: "", yearlyCents });
    expect(monthlyOut([r(-1549, -18588), r(300000, 3600000), r(-10000, -120000)])).toEqual({ count: 2, monthlyCents: 11549 });
    // A card payment or a move to savings isn't a bill.
    expect(monthlyOut([r(-1549, -18588), { ...r(-50000, -600000), category: "Transfer" }])).toEqual({ count: 1, monthlyCents: 1549 });
  });
  it("averages full months of cash flow and skips empty ones", () => {
    const row = (incomeCents: number, spendingCents: number, count: number) => ({ period: "p", incomeCents, spendingCents, netCents: incomeCents + spendingCents, count });
    expect(cashFlowReveal([row(0, 0, 0)])).toBeNull();
    const cf = cashFlowReveal([row(1000000, -800000, 40), row(1000000, -600000, 30), row(0, 0, 0)])!;
    expect(cf).toMatchObject({ months: 2, inCents: 1000000, outCents: 700000, leftCents: 300000 });
    expect(cf.savedShare).toBeCloseTo(0.3);
  });
  it("names months and shortens money", () => {
    expect(monthName("2024-03")).toBe("March 2024");
    expect(shortMoney(370000000)).toBe("$3.7M");
    expect(shortMoney(61240000)).toBe("$612K");
    expect(shortMoney(-5000)).toBe("-$50");
  });
  it("lays history and projection side by side so they meet at today", () => {
    const p = (cents: number, projected = false, lowCents?: number, highCents?: number) => ({ x: 0, cents, projected, lowCents, highCents, label: "" });
    const out = revealPaths([p(100), p(200)], [p(300, true, 250, 350), p(400, true, 300, 500)], 400, 100);
    expect(out.split).toBe(100);
    expect(out.past.startsWith("M0,")).toBe(true);
    expect(out.today).toEqual([100, out.y(200)]);
    // The projection starts from today's point.
    expect(out.future.startsWith(`M100,${out.y(200)}`)).toBe(true);
    expect(out.at(1)).toEqual([400, out.y(400)]);
    expect(out.band.endsWith("Z")).toBe(true);
    // History alone fills the width.
    expect(revealPaths([p(1), p(2)], [], 400, 100).split).toBe(400);
  });
});
