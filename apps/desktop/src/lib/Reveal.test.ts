import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import Reveal from "./Reveal.svelte";

afterEach(cleanup);
// Motion reduced: the big number lands at once instead of counting up.
beforeAll(() => {
  window.matchMedia = ((q: string) => ({ matches: q.includes("reduce"), media: q, addEventListener() {}, removeEventListener() {} })) as unknown as typeof window.matchMedia;
});

const period = (period: string, end: string, netWorthCents: number) => ({ period, end, assets: [netWorthCents, 0, 0, 0, 0, 0], debts: [0, 0, 0, 0], assetsCents: netWorthCents, debtsCents: 0, netWorthCents, changeCents: 0, incomeCents: 0, spendingCents: 0 });
const series = { grain: "month", assetClasses: ["Cash", "Taxable", "Retirement", "Roth", "Home", "Other"], debtClasses: ["Cards", "Mortgage", "Loans", "Other"], periods: [period("2024-03", "2024-03-31", 121000000), period("2026-11", "2026-11-30", 139240000)], accounts: [], firstDay: "2024-03-01", owners: [], business: false };
const rec = [{ payee: "Netflix", cadence: "monthly", typicalCents: -1549, timesSeen: 3, lastSeen: "", nextExpected: "", yearlyCents: -18588 }];

function app(extra: Record<string, unknown> = {}) {
  return vi.fn(async (cmd: string) => {
    if (cmd in extra) return extra[cmd];
    if (cmd === "net_worth_series") return series;
    if (cmd === "accounts") return [{ id: 1, kind: "checking" }, { id: 2, kind: "mortgage" }];
    if (cmd === "recurring") return rec;
    if (cmd === "plan_needs_setup") return true;
    throw new Error(`not in this test: ${cmd}`);
  });
}

describe("Reveal", () => {
  it("stage 1 shows net worth, what moved and the screens that opened", async () => {
    const onnavigate = vi.fn();
    render(Reveal, { stage: 1, invoke: app(), onclose: vi.fn(), onnavigate });
    const d = screen.getByRole("dialog");
    expect(await within(d).findByText("$1,392,400")).toBeTruthy();
    expect(within(d).getByText("Up $182,400 since March 2024")).toBeTruthy();
    expect(within(d).getByText("1 bills and subscriptions, $15 a month")).toBeTruthy();
    expect(within(d).getByText("A loan found")).toBeTruthy();
    await fireEvent.click(within(d).getByRole("button", { name: "Net worth" }));
    expect(onnavigate).toHaveBeenCalledWith("Net worth");
  });
  it("closes with X or Esc, and its button starts the next stage", async () => {
    const onclose = vi.fn();
    render(Reveal, { stage: 1, invoke: app(), onclose, onnavigate: vi.fn() });
    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    await fireEvent.keyDown(window, { key: "Escape" });
    await fireEvent.click(screen.getByRole("button", { name: "Start stage 2" }));
    expect(onclose).toHaveBeenCalledTimes(3);
  });
  it("stage 2 shows an average month of cash flow", async () => {
    const months = [{ period: "a", incomeCents: 1335000, spendingCents: -1050000, netCents: 285000, count: 40 }];
    render(Reveal, { stage: 2, invoke: app({ cash_flow: months }), onclose: vi.fn(), onnavigate: vi.fn() });
    expect(await screen.findByText("$13,350")).toBeTruthy();
    expect(screen.getByText("$2,850 a month not spent")).toBeTruthy();
    expect(screen.getByText("Bills and subscriptions")).toBeTruthy();
  });
  it("stage 3 shows net worth back and forward, or asks for the household when there's no plan", async () => {
    const onnavigate = vi.fn();
    render(Reveal, { stage: 3, invoke: app(), onclose: vi.fn(), onnavigate });
    expect(await screen.findByText("$1,392,400")).toBeTruthy();
    expect(screen.getByRole("img", { name: /Net worth from your first statement/ })).toBeTruthy();
    expect(screen.getByText(/Add your household/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Start planning" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Go to Overview" }));
    expect(onnavigate).toHaveBeenCalledWith("Overview");
  });
});
