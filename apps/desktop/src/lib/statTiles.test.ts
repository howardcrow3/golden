import { describe, expect, it } from "vitest";
import { statTiles } from "./statTiles";
import type { NetWorthSeries, PlanSummary, SpendingPace } from "./api";

const period = (nw: number, inc = 0, sp = 0) => ({ period: "", end: "2026-12-16", assets: [], debts: [], assetsCents: nw, debtsCents: 0, netWorthCents: nw, changeCents: 0, incomeCents: inc, spendingCents: sp });
const series = (ps: ReturnType<typeof period>[]) => ({ grain: "month", assetClasses: [], debtClasses: [], periods: ps, accounts: [], firstDay: null, owners: [], business: false }) as unknown as NetWorthSeries;
const pace = (t: number, l: number) => ({ thisMonth: "", lastMonth: "", thisDays: [], lastDays: [], thisTotal: t, lastSameDay: l, lastTotal: 0 }) as SpendingPace;
const plan: PlanSummary = { sentence: "", tone: "good", successRate: 0.912, horizonAge: 95, monthlySpendingCents: 0, retireAge: 62, example: false };

describe("statTiles", () => {
  it("shows net worth with its change, cash, spending and the plan", () => {
    const t = statTiles(series([period(100_000_00), period(150_000_00, 14_200_00, 10_780_00)]), pace(900_00, 1_200_00), plan);
    expect(t.map((x) => x.key)).toEqual(["net-worth", "cash", "spent", "plan"]);
    expect(t[0].value).toBe("$150,000");
    expect(t[0].note).toBe("↑ $50,000 this year");
    expect(t[0].noteTone).toBe("ok");
    expect(t[1].value).toBe("+$3,420");
    expect(t[2].note).toBe("$300 less than last month by now");
    expect(t[2].noteTone).toBe("ok");
    expect(t[3]).toMatchObject({ value: "91%", label: "Retire at 62", inverse: true, note: "chance the money lasts to 95" });
    expect(t.filter((x) => x.inverse)).toHaveLength(1);
  });

  it("marks a falling net worth and overspending", () => {
    const t = statTiles(series([period(200_00), period(100_00, 0, 50_00)]), pace(500_00, 100_00), null);
    expect(t[0].noteTone).toBe("danger");
    expect(t[1].value).toBe("−$50");
    expect(t[2].noteTone).toBe("warn");
    expect(t.some((x) => x.key === "plan")).toBe(false);
  });

  it("still shows tiles with nothing imported, and asks for the plan instead of inventing odds", () => {
    const t = statTiles(null, null, { ...plan, example: true, retireAge: null });
    expect(t.map((x) => x.value)).toEqual(["$0", "$0", "$0", "Set up"]);
    expect(t[0].note).toBe("Add an account to start");
    expect(t[3].label).toBe("Your plan");
    expect(t[3].note).toBe("Enter your savings and income to see your odds");
    expect(t.some((x) => x.value.endsWith("%"))).toBe(false);
  });
});
