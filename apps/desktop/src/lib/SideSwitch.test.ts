import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import Overview from "./Overview.svelte";
import ThisPeriod from "./ThisPeriod.svelte";
import CashFlow from "./CashFlow.svelte";
import { loadSideView, saveSideView } from "./sideView";

afterEach(cleanup);
beforeEach(() => {
  try { localStorage.clear(); } catch { /* ignore */ }
});

const period = { period: "2026-11", incomeCents: 500000, spendingCents: 120000, netCents: 380000, count: 4 };

describe("side view", () => {
  it("is remembered between visits and defaults to all", () => {
    expect(loadSideView()).toBe("all");
    saveSideView("business");
    expect(loadSideView()).toBe("business");
    saveSideView("all");
    expect(loadSideView()).toBe("all");
  });
});

describe("Overview side switch", () => {
  it("is hidden while the business switch is off", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "business_enabled" ? false : []));
    render(Overview, { invoke });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("business_enabled"));
    expect(screen.queryByRole("group", { name: "Side" })).toBeNull();
  });

  it("shows Personal, Business and All once on, and remembers the pick", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "business_enabled" ? true : []));
    render(Overview, { invoke });
    const group = await screen.findByRole("group", { name: "Side" });
    await fireEvent.click(within(group).getByText("Business"));
    expect(within(group).getByText("Business").getAttribute("aria-pressed")).toBe("true");
    expect(loadSideView()).toBe("business");
  });
});

describe("cash flow by side", () => {
  it("asks for one side's numbers", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "cash_flow" ? [period] : []));
    render(ThisPeriod, { grain: "month", side: "business", invoke, today: new Date("2026-11-20T00:00:00Z") });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("cash_flow", expect.objectContaining({ grain: "month", side: "business" })));
  });

  it("asks for everything without a side, as before", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "cash_flow" ? [period] : []));
    render(CashFlow, { grain: "month", invoke, today: new Date("2026-11-20T00:00:00Z") });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("cash_flow", expect.not.objectContaining({ side: expect.anything() })));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("categories", expect.not.objectContaining({ side: expect.anything() })));
  });

  it("asks for one side's categories too", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "cash_flow" ? [period] : []));
    render(CashFlow, { grain: "month", side: "personal", invoke, today: new Date("2026-11-20T00:00:00Z") });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("categories", expect.objectContaining({ side: "personal" })));
  });
});

import Budgets from "./Budgets.svelte";
import SafeToSpend from "./SafeToSpend.svelte";

describe("budgets and safe to spend by side", () => {
  const total = { category: "Total", budgetCents: 300000, spentCents: 100000, remainingCents: 200000, rolloverCents: 0, rolls: false };

  it("shows the business's own budgets", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "budget_status" ? [total] : cmd === "category_choices" ? [] : []));
    render(Budgets, { grain: "month", side: "business", invoke, today: new Date("2026-11-20T00:00:00Z") });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("budget_status", { day: "2026-11-20", grain: "month", side: "business" }));
    expect(await screen.findByText(/Business budgets this month/)).toBeTruthy();
  });

  it("asks for the household's budgets without a side, as before", async () => {
    const invoke = vi.fn(async (cmd: string) => (cmd === "budget_status" ? [total] : []));
    render(Budgets, { grain: "month", invoke, today: new Date("2026-11-20T00:00:00Z") });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("budget_status", { day: "2026-11-20", grain: "month" }));
  });

  it("leaves business bills out of safe to spend", async () => {
    const recurring = [
      { payee: "ADOBE", cadence: "monthly", typicalCents: -50000, timesSeen: 4, lastSeen: "2026-10-25", nextExpected: "2026-11-25", yearlyCents: -600000, side: "business" },
      { payee: "NETFLIX", cadence: "monthly", typicalCents: -1500, timesSeen: 4, lastSeen: "2026-10-25", nextExpected: "2026-11-25", yearlyCents: -18000, side: "personal" },
    ];
    const invoke = vi.fn(async (cmd: string) => (cmd === "budget_status" ? [total] : cmd === "recurring" ? recurring : []));
    render(SafeToSpend, { invoke, personal: true, today: new Date("2026-11-20T00:00:00Z") });
    await screen.findByTestId("safe-to-spend-today");
    expect(invoke).toHaveBeenCalledWith("budget_status", { day: "2026-11-20", grain: "month", side: "personal" });
    expect(screen.getByText(/Safe to spend today \(personal\)/)).toBeTruthy();
    expect(screen.getByTestId("safe-to-spend").textContent).toContain("$15");
    expect(screen.getByTestId("safe-to-spend").textContent).not.toContain("$500");
  });
});
